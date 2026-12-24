**PDF worker done** (2026-12-21). Committed and green in all three repos; nothing pushed, merged or tagged.

How to build and package (round 10):
- **Core / web server:** `backend/build-release.sh` builds `lectrice-api` and `lectrice-pdf-worker` side by side in
  `target/release/`. The server finds the worker next to itself (`[pdf] reader = "worker"`, the default; `worker = "<path>"`
  or `LECTRICE_PDF_WORKER` to point elsewhere). `LECTRICE_PDF_READER=in-process` reads in the server as before.
- **Desktop:** needs `lectrice-pdf-worker` in the local `.cargo/config.toml` override (added here; `.cargo/config.toml.example`
  has it). `scripts/build-release.sh` (Linux) and `scripts/build-windows.sh` (NSIS) now build the worker first, copy it to
  `src-tauri/binaries/lectrice-pdf-worker-<triple>` (gitignored) and pass `--config src-tauri/tauri.worker.conf.json`, which makes it
  a Tauri sidecar beside the app: `/usr/bin/lectrice-pdf-worker` in the deb and rpm, `usr/bin/` in the AppImage, the install folder on
  Windows. Run with `LECTRICE_MAIN_DIR=<core worktree>` as before. For `cargo tauri dev`, run `cargo build -p
  lectrice-desktop-pdf-worker` once so the worker is next to the dev binary.
- **Android:** nothing extra: `./gradlew :app:assembleDebug` (or the release build) runs `rust/build-android.sh`, which already uses
  the local override (it now lists `lectrice-pdf-worker`, also for the sherpa2 set). The service is in `core/data`'s manifest.
- **Pinned builds:** the desktop and Android manifests pin the core at tag `v0.4.0`, which has no `lectrice-pdf-worker` crate; they build
  only with the local override until a new core tag exists.
- **Shipping without the worker (the quick beta):** desktop `composition::PDF_READER = PdfReaderChoice::InProcess` and drop the
  `--config src-tauri/tauri.worker.conf.json` lines from the two scripts; Android `RustCore.READ_PDFS_IN_WORKER = false`; server
  `reader = "in-process"`. The in-process reader is unchanged.

# PDF reading in its own process

Spec: `docs/2026-12-21-pdf-process-spec.md`. The user has not chosen between this and a quick beta yet, so it is built as an
addition that each composition root can leave out (above).

## Design in brief
- `lectrice-infra::pdf::worker`: `IsolatedPdfReader` implements `PdfTextSource` and `PdfFigureSource` by sending one job (read, or
  draw figures) and the PDF to a fresh worker process per job, over pipes, in versioned frames whose size caps are checked before
  anything is allocated. A watchdog kills the worker at the time limit (read: the limit + a tenth) or the import's deadline (drawing).
  A worker that dies, is killed or breaks the format: reading fails with the new `PdfReadFailed` (1011, "This PDF could not be read
  safely."); drawing keeps the figures already stored and leaves the rest to a later try (last section). A worker that can't start: `PdfReaderMissing` (1012).
  The app names pictures from their bytes itself and accepts only PDF error names from the worker.
- `lectrice-pdf-worker` (new core crate, lib + program): sets its own limits before it reads the job, then runs the unchanged
  `PdfiumTextSource`. Linux/Android: `RLIMIT_AS` = size at start + budget (desktop 4 GiB, phone 1.5 GiB), `RLIMIT_CPU`, and on the
  desktop `PR_SET_PDEATHSIG`. Windows: a Job Object (process memory, process time); the only `unsafe` code, in that crate.
- Desktop: the program as a Tauri sidecar. Android: `PdfWorkerService` in process `:pdf`; `PdfWorkerConnector` binds it, sends two
  pipe ends in a Messenger message, gives the other ends to Rust, and after each job unbinds and kills that process.
  `LectriceApplication` does nothing in the `:pdf` process.

## Hostile files (real worker program, desktop budget, 5-minute limit, test process standing in for the app)
Seven files of three kinds that made the app itself run out of memory before. Through the worker, those that fit under its cap were read
in under a minute, and the others ended with `PdfReadFailed`, by the memory cap or by the time limit. The app's own memory stayed flat,
apart from the bytes of the PDF it holds, and the next file always worked. The files are not in git.

## Book G (1 032 pages) import, `lectrice-api clean`, same build, two runs each with the build lock held
In process: 11.68 s and 11.40 s. Through the worker: 11.55 s and 11.61 s (the packaged deb's worker: 11.65 s). Reading alone:
2.62-2.76 s in process, 2.74-2.79 s in the worker. The worker's peak memory for book G is about 350 MB.

## Same output
All seven books (A to G) through the worker against in process: equal `PdfContent` and equal pictures, byte for byte
(`real_books_read_the_same_through_the_worker`, `LECTRICE_WORKER_PDFS=...`). Order and lost-words gates before and after: no
picture out of place and no lost word in any book. Book C and book G block counts moved between the two runs (3217 → 3214,
11463 → 11426) because cleaning commits landed in between; the reader behind the gates is unchanged.

## Tests
- Core: frame caps, version, kind, truncation, image head (`protocol`); `lectrice-pdf-worker/tests/worker.rs`: same answers as in
  process, PDF errors by name, a worker over its memory, a worker that never answers (killed at the limit), drawing stopped at the
  deadline, workers killed or cut off mid-answer, oversized and wrong frames, a missing program or PDFium; `#[ignore]`d: the
  hostile files (`LECTRICE_HOSTILE_PDFS`) and the real books. Config: reader and worker by env.
- Android FFI on the laptop (`rust/lectrice-ffi/tests/pdf_worker.rs`): an import through `run_pdf_worker` over real pipes
  (`--include-ignored`, needs pdfium), and a worker that dies or never starts gives `PdfReadFailed` / `PdfReaderMissing`.
- Green: core workspace tests, clippy `-D warnings`, fmt of my files, Windows-target clippy of the worker and of the desktop
  workspace, the Windows worker program built with `cargo xwin` (static CRT), desktop tests and clippy, a deb with the worker
  inside, Android debug APK, `:app:lintDebug` (0 errors, the 6 old warnings), Android unit tests, frontend tests.

## Not tested
- **Windows at run time** (Job Object limits, `CREATE_NO_WINDOW`, the NSIS sidecar placement): built and type-checked only.
- **A phone:** the `:pdf` service process, the Messenger handoff of pipe ends, `killProcess`, and whether `setrlimit` is allowed there
  (if it is refused the job still runs in its own process, and that is logged). `isolatedProcess` was not tried.
- The rpm and AppImage were not built here (same sidecar mechanism as the deb).

# Round 11: the worker under pressure (2026-12-22)

| What | Cause, as proven | Now |
|---|---|---|
| Budget larger than the free memory | in a group of 3 GB without swap the kernel killed the worker at its 4 GiB budget, and systemd ended the whole group with it | half of the free RAM at the start of each job, at most 4 GiB; up to 768 MiB may come from swap; under 128 MiB no worker starts. The same run ends as `PdfReadFailed` and the app goes on; no kernel kill in groups of 3 GB, 1 GB and 700 MB |
| Too little memory | (new) | `NotEnoughMemory` (1013), also when a worker with less than 768 MiB dies, and while drawing: the import fails instead of saving a book without its pictures |
| A worker without memory waited for itself | a C++ exception unwound into Rust's clean-up, which called PDFium again under its own lock | the job's thread has no exception handler above it, so the process ends at the throw; the figure encoders no longer run in a `thread::scope`, which has one |
| The phone's memory limit didn't count small pieces | with an allocator that reserves its address space at the start, as Android's does, the old worker went to 885 MB resident at limits of 200 to 700 MB | `RLIMIT_DATA` counts all writable memory: the same worker ends at the limit in under 2 s |
| Core files with the PDF in them | ten stored dumps of 21 December | no core file, not dumpable; on the phone the abort signal keeps its default action, so no tombstone |
| Windows: a worker whose app is gone | read in the code: nothing ended it | a thread waits for the app's process. Not run on Windows |
| Phone: leftover or unkillable `:pdf` process | read in the code | every such process is ended and waited for before a job; the service ends itself when it is unbound and refuses a second job; the app's ends of the pipes give up once the worker is stopped; whatever `start()` throws is `null` |
| What the worker inherits | 11 open handles, the whole environment | other handles closed (Linux), empty environment |
| What a worker answers | page numbers and repeated pictures were taken as sent | pages numbered from 1 and within the limit, text and drawings only on them, each picture once |
| Three slow figure rules | 11.8 s, 12.5 s and 4.6 s on made-up pages | 0.07 s, 0.01 s and 0.02 s, with the same output |
| Words under a drawn table row | a line without borders right under a drawn row was added to cells that are never shown | it is a row of its own. Cleaner version 15 |

**Output.** The whole cleaned document (all 384 files: seven books, the tester's set, unseen sets of rounds 6 to 10) is the same
byte for byte before and after, for the speed changes alone and with the table fix: none of these files has such a table.
A generated PDF shows the fix.

**Same reading, same speed.** The seven books through the new worker against in process: equal content and pictures. Book G through
`lectrice-api clean`: 11.7 s before, 12.0 s after (three runs each; its data is 378 MB at most, 362 MB before). It opens in a group with 1 GB
and no swap; with 800 MB and none it says that memory is short.

**Not done, and why** (cancelling an import came later: `cancel-and-voice.md`): a
smaller cap for the content frame derived from the character limit (the text of a PDF can need many times its characters, so a tight cap
could refuse a real book); the handles Windows passes on (only those marked for it); `oom_score_adj` (systemd ends the app when any
process in its scope is killed, so offering the worker first would make the app the first to go).

**Still open without the hardware:** Windows: the job's thread when PDFium gets no memory, the wait for the app's end, the
Job Object. A phone: that Android's own allocator meets `RLIMIT_DATA` as the test allocator does, that no tombstone is written, that
`onUnbind` ends the process also when the app was killed, and that two failed workers in a row don't stop a third.

# Pictures lost to a dead worker (H10-1, 2026-12-22)

**Cause.** `IsolatedPdfReader::render_figures` answered `Ok` when its worker died, so the import saved the book with `image: null` at
each place not drawn yet. Nothing remembered which places these were, and a book is only worked on again when the cleaner version rises.

**Now**
- **At the import:** a dead worker gets one successor, within the same deadline, for what is missing, starting from the other end. So
  one picture that ends every worker costs itself and the few that were being encoded beside it, not all pictures after it.
- **Later:** what is still missing (also when the time ran out) is saved in `pending-figures.json` with the regions. Opening the book
  draws it on a background thread (`FigureRedraw`); the document is returned at once, and the pictures show the next time it is opened.
- **Bounds:** 2 workers per try, 3 tries per book after the import, each counted before it starts, 60 s and one book at a time, and
  no further try once the book's pictures reach 300 MB. A new PDF imported meanwhile waits for the reader, 60 s at most.
- Too little memory still fails an import, as before; in the background it uses up a try.

**Checked** with the web server and book G (418 pictures), killing the worker: once (all pictures there after the import, 12 s
instead of 8 s) and twice (152 pictures, the other 266 drawn within 4 s of the first opening). The saved document and the pictures
are the same as without a kill, byte for byte. Not checked on a phone or on Windows.
