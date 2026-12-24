# PDF reading in its own process (2026-12-21)

Status: recommended by the main session; **the user has not chosen yet** between this and a quick beta without it. So it is
built as an addition that can be left out: the in-process reader (`PdfiumTextSource`) stays as it is, both readers sit
behind the same ports (`PdfTextSource`, `PdfFigureSource`), and each composition root picks one. Leaving the worker out
is a one-line change in each root (§8).

## 1. Why
A PDF made to do harm can use far more memory or time *inside one PDFium call* than its size suggests, and a call that never
returns can't be stopped. No limit of ours runs during such a call. The cure is to run PDFium where the operating system can cap memory and time and
kill it, and where its death is not the app's death.

## 2. What moves
Everything that touches PDFium: reading text runs, page labels, graphics and the outline (`read_runs`), and drawing
figures (`render_figures`, which also loads the PDF and may save an untagged copy). Image encoding moves with drawing
(it runs on the drawn pixels, inside the same call). Cleaning, sentences and storage stay in the app.

## 3. The boundary
The domain does not change. A new adapter, `IsolatedPdfReader` (`lectrice-infra`, module `pdf_process`), implements both
ports by sending the job to a worker and reading the answer.

**In:** one job per worker process: `ReadText { limits }`, `RenderFigures { regions, budget_ms }` or (2026-12-23)
`RenderPage { page_index, max_side }`, then the PDF bytes, copied from the file into the pipe in pieces for a page.
**Out:** `Content` (the `PdfContent`: pages, text runs, graphics, outline, title) for a read; for drawing, one `Image`
(index, format, width, height, encoded bytes) per figure as soon as it is encoded, then `Done`; for a page one `Image`
and `Done`; or one `Error` (error name and a short detail) for any job.

**Format** (`protocol.rs`): frames of `[version u8][kind u8][length u32 LE][payload]`. Version 3: `RenderPage`, and the read job
carries the limits on texts (either of them alone was called 2 before a release). The reader of a frame checks the version and the
kind first and refuses a length above the cap for that kind before it allocates anything:

| Frame | Direction | Payload | Cap |
|---|---|---|---|
| Job | app → worker | postcard | 16 MiB (the regions of a book) |
| Pdf | app → worker | raw bytes | 512 MiB (the upload limit is 200 MB) |
| Content | worker → app | postcard | 256 MiB (the most text and drawings a worker may read take about half of that) |
| Image | worker → app | 13-byte head + encoded bytes | 64 MiB (a 5-megapixel PNG is under 16 MB); for a page 16 MiB |
| Done | worker → app | empty | 0 |
| Error | worker → app | postcard | 64 KiB |

postcard (already in the tree for the phone link) keeps the content small and fast; the domain types already derive
serde. No shared memory: pipes only (stdin/stdout of a child on desktop, two Android pipes on the phone).

**The app trusts nothing the worker says**: a frame over its cap, an unknown kind or version, bytes that don't decode,
an image index outside the regions or sent twice, an image larger than the limits or whose file header gives another size
than its head, more pages or texts than allowed, and text or drawings on a page that isn't there all end the job as "could not be
read safely".
The app names stored pictures itself (the SHA-256 of the bytes it got), so a worker never chooses a file name.

## 4. The worker
One job per process; a fresh process for every job, so PDFium's caches and fonts never carry from one file to the next
and a worker that fails leaves nothing behind. The app runs one job at a time (a lock in the adapter), which matches the
existing rule that PDFs take turns.

- **Desktop and the web server (Linux, Windows):** a small helper program, `lectrice-pdf-worker`, built from the core
  crate of that name (its whole `main` is one call). Started with `--pdfium <library> --memory-mb <n> --cpu-seconds <n>
  --parent-pid <n>` and an empty environment (Windows: only `SystemRoot` and `windir`); stdin carries the job, stdout the
  answer, stderr is dropped, and on Linux every other handle it inherited is closed first. On Windows it is started with
  `CREATE_NO_WINDOW`.
- **Android:** a service in its own process (`android:process=":pdf"`, not exported). The app binds it, makes two pipes,
  hands the worker's ends over in a message, and gives its own ends to the Rust adapter. The service calls
  `run_pdf_worker` in the same native library, which runs the same Rust code as the desktop helper. After every job the
  app unbinds and kills that process; the service also ends its own process when it is unbound (the app is done or gone)
  and refuses a second job. Before a job every process of that name is ended, so none that an earlier start of the app
  left behind is used again. The app's ends of the pipes give up as soon as the worker is stopped, whether or not its
  process could be ended. `isolatedProcess` would remove its file access too, but it has not been tried on a
  phone; it is the next step after a phone test, not part of this change.

The job runs on a thread of its own that has no exception handler above it (`job_thread.rs`). PDFium's `operator new`
throws a C++ exception when it gets no memory. Under Rust's `main` or `std::thread`, which catch everything, that
exception would unwind through the Rust frames, whose clean-up calls PDFium again while pdfium-render's lock is still
held, and the worker would wait for itself for ever. With no handler the C++ runtime ends the process at the throw. So
nothing under it may catch: no `catch_unwind` and no `std::thread::scope` around PDFium. (Setting a C++ new-handler is not
possible: PDFium's library keeps its own runtime and doesn't export it. `panic = "abort"` would need a build profile of its
own on the desktop and can't be used on the phone, where the worker shares its library with uniffi.)

## 5. Limits the system enforces
| | Linux desktop / server | Windows | Android |
|---|---|---|---|
| Memory | `RLIMIT_DATA` = writable memory at start + budget (below), `RLIMIT_AS` = address space at start + budget + 1 GiB | Job Object `JOB_OBJECT_LIMIT_PROCESS_MEMORY` (same budget) | as on Linux, budget 1.5 GiB, in the service process |
| CPU | `RLIMIT_CPU` (read limit × 2) | Job Object per-process user time | `RLIMIT_CPU` |
| Wall clock | the app kills the worker at the deadline | same | same (`Process.killProcess`) |
| App gone | `PR_SET_PDEATHSIG` = `SIGKILL`, and a check that the parent is still there | a thread waits for the app's process and ends the worker | the service is unbound and ends its process |
| Crash reports | `RLIMIT_CORE` = 0 and not dumpable | the Job Object ends it without a dialog | the same, and `SIGABRT` keeps its default action, so no tombstone is written |
| Output | frame caps above, checked before allocating | same | same |

The worker sets its own limits before it reads a byte of the job; nothing untrusted has run yet, so this is as strong as
setting them from outside, and needs no `unsafe` in the app (the worker crate has the only `unsafe` code: the Windows
calls, the job's thread, the closing of inherited handles and the abort signal, each with its reason). Process limits are used rather than a cgroup because they need no systemd delegation and work the same on
Android; they are counted from what the worker has at start. `RLIMIT_DATA` is the one that counts: it covers all
memory the process can write to, also where an allocator reserved the address space at the start and fills it later, as
Android's does; `RLIMIT_AS` alone never stops small allocations there. When PDFium can't get memory it either fails the
call (the read goes on without the copy) or the process dies; both are handled.

**Budget (desktop and server).** Asked before every job (`MemoryProbe`): half of the free RAM, at most 4 GiB. The other half
is for the app, other programs and a second Lectrice starting a worker at the same moment; inside one app only one worker
runs at a time. When half of the RAM is less than 768 MiB (twice what the largest real book takes), free swap counts too, up
to those 768 MiB. Below 128 MiB no worker starts. Unknown free memory counts as enough. The point is that the worker meets
its own limit before the kernel has to kill something: systemd ends a whole app when one process in its scope is killed for
memory. For the same reason the worker doesn't offer itself as the first to be killed (`oom_score_adj`).

**Room for the app's own part.** The text is cleaned in the app, which takes many times the memory of the text itself. `PdfLimits`
bounds it: 30 000 texts on a page and 1 000 000 in a document (a text is a piece in one type on one line), more ends in
`PdfTooComplex`. Before the cleaning the app asks for the free memory once more: when what the cleaning can take at most
(`PdfContent::cleaning_bytes`) is more than the share a worker would get, the import ends in `NotEnoughMemory`. A launcher
that can't tell (`WorkerLauncher::room_for_cleaning`, the phone) counts as enough, so a phone needs a lower `max_texts`.

Wall clock: reading gets `PdfLimits::max_duration` (5 min) plus 30 s of grace before the kill; drawing gets the import's
own deadline (the port's rule stays: at the deadline the rest of the figures is left out, without an error).

## 6. Failures
| What happens | What the app does |
|---|---|
| The worker answers `Error` | that error (e.g. `PdfInvalid`, `PdfEncrypted`, `PdfNoText`, `PdfTooComplex`), as now |
| It dies (memory, crash, killed), times out, or breaks the format | new error `PdfReadFailed` (1011): "This PDF could not be read safely." Logged with the cause (exit status, signal, which limit) |
| Drawing ends that way after some figures | the figures already stored stay; the book opens with the rest left out (same as a deadline) |
| Too little free memory to start a worker or to clean the text it read, or a worker that got less than 768 MiB dies | new error `NotEnoughMemory` (1013, 503): "There isn't enough free memory to open this PDF." Also while drawing: the shortage passes, and a book saved without its pictures would stay so |
| The worker program or library is missing / can't start | new error `PdfReaderMissing` (1012, 503): "Lectrice's PDF reader is missing. Reinstall Lectrice." |

The app process never shares memory with the worker, so none of this can take it down. The next file starts a new worker.

**A book that is in the library already opens in any case.** When it can't be cleaned again (any row above, or its text can't be
saved), it opens as it was saved, and the next opening tries again: the same rule as for a cancelled update (§11).

**Drawing later (`FigureRedraw`).** Its 60 seconds and its try count from the moment the reader is free, not while another PDF is
read. A later try begins in the middle of what is left: two pictures that end every worker don't hide all between them.

## 7. Cost
Per job: starting a process and binding PDFium (measured, §10), sending the PDF through a pipe, and encoding/decoding the
content. An import has two jobs (read, then draw), so it sends the PDF twice. Book G (1 032 pages) must not get
noticeably slower; measured before and after in §10.

## 8. Wiring (composition roots)
- `lectrice-api` (web server and `clean` dev command): `[pdf] reader = "worker"` (default) or `"in-process"`, and
  `worker = "lectrice-pdf-worker"` (a path, or a bare name looked up next to the server program). A missing worker is
  reported at start in the log and on the first import as `PdfReaderMissing`; the server still starts.
- Desktop: `PdfReaderChoice::Worker` in the composition root; the helper sits next to the app program.
- Android: `LectriceCore(config, log, pdfWorker)`; `pdfWorker = null` keeps the in-process reader. `AppContainer` passes
  the service connector.
Shipping without the worker: pick `in-process` / `InProcess` / `null` in those three places and leave the helper out of
the packages.

## 9. Packaging
- **Linux (deb, rpm, AppImage):** the helper is a Tauri sidecar (`bundle.externalBin`), placed next to `lectrice` in
  `/usr/bin` (deb, rpm) and `usr/bin` inside the AppImage. The sidecar config is a separate file passed with `--config`
  by `scripts/build-release.sh`, so `cargo build` and the tests don't need the built helper. The build scripts build
  the helper first, with the same path remapping as the app.
- **Windows (NSIS):** same sidecar, `lectrice-pdf-worker.exe` in the install folder. Signing: whatever signs the app
  must sign the helper too (no signing is set up yet; the installers are unsigned today).
- **Path lookup:** the folder of the running program (`std::env::current_exe`), never `PATH`, so another program of that
  name can't be picked up. In development the helper is next to the app in `target/<profile>/`.
- **Android:** nothing new to ship: the service is in the APK and uses the same `liblectrice_ffi.so` and `libpdfium.so`.
- **Web server:** `backend/build-release.sh` builds both programs; the helper goes next to `lectrice-api`.

## 10. Tests and measurements
- Unit: frame caps, version and kind checks, a truncated frame, an oversized length refused before allocating.
- Adapter with stand-in workers: one that never answers (killed at the deadline, clean error, next job works), one that
  dies mid-answer, one that sends an oversized frame, one that is missing (`PdfReaderMissing`).
- Real worker: normal PDFs give exactly what the in-process reader gives (content and image bytes), on the generated
  fixtures always and on the seven real books (`#[ignore]`).
- Hostile files, run by hand through the real program; the result is in `docs/progress/pdf-process.md`.

## 11. Cancelling (2026-12-22)
The user can let go of a PDF while it opens. Nothing is resumed: opening takes seconds, so half-finished data isn't worth keeping.

- **One signal.** The caller makes a `Cancellation` and passes it in the `RequestContext`. `ImportPdf` and `GetDocument` hand it to the
  reader, the cleaner and the drawing. All shells use it: the web server and the desktop cancel by request id
  (`DELETE /api/requests/{id}`), the server also when the connection is lost, the phone through `CancelSignal`.
- **Reading and drawing:** the watchdog that ends a worker at its time limit ends it on the signal, too (§4), within 50 ms. A caller that
  waits for its turn stops waiting. **Cleaning:** stops at its next page.
- **A new book:** every end other than a saved book deletes the document's folder. The signal is looked at once more after saving, so a
  cancel while a large PDF is written still counts. After that the book is there, whole.
- **An update:** the signal counts until the new text is saved. The update's pictures are deleted; text, place, audio, exports and the
  book's own pictures were never touched. Opening the book offers the update again.
- **One caller per document** (`Openings`): a second import of the same file waits for the first, so what a cancelled one deletes is never
  the other's. The shells keep it when they load another engine.
- **Closing the app** cancels what runs and waits a moment. What a kill leaves behind (a folder without `meta.json`) goes at the next start;
  the web server leaves folders younger than 15 minutes alone, because another server may be writing them.
- `RequestCancelled` is an outcome of its own: logged as information, and shown to nobody.
