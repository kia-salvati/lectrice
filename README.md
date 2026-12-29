# Lectrice

A free reader that reads PDFs aloud on your own computer, in the spirit of Speechify. Open a PDF, and Lectrice cleans it into a calm reading view and
reads it with a natural voice (Kokoro), sentence by sentence. No account and no cloud: nothing leaves your machine, unless you pair your phone with your
computer: then the phone's sentences go to the computer and the speech comes back, inside your own network. The internet is needed once, for the voice.

![The reading view with the chapter list and the sentence that is being read](design/screens/readme-reader-light.png)

This repository holds the shared core and the web page. Most people want one of the apps:

| App | For |
|---|---|
| [Lectrice for desktop](https://github.com/kia-salvati/lectrice-desktop/releases) | Windows 10 and 11, Linux (64-bit, x86) |
| [Lectrice for Android](https://github.com/kia-salvati/lectrice-android/releases) | Android 10 and newer (64-bit ARM) |

Status: beta. What changed: [CHANGELOG.md](CHANGELOG.md).

## What it does
- **Cleans the PDF:** page headers, page numbers, citation marks and reference lists go. Text, headings, pictures, tables, code and footnotes stay, in
  the order you would read them. Page numbers are shown beside the text and never spoken.
- **Reads aloud:** 28 English voices, 0.75× to 2× in steps of 0.05, a sleep timer, and the spoken sentence is always marked. Code, tables and footnotes are spoken only if you want.
- **Finds your place:** chapters, search, bookmarks, "back" after a jump, and any page as the PDF shows it.
- **Makes audiobooks:** a whole book as one M4B file with chapters (the web version also MP3).
- **Keeps what is yours:** a backup file moves places, bookmarks with their notes, and settings between your computer and your phone. It shows which books you read, and your notes.
- **Lets a computer help a phone:** the phone listens, the computer makes the speech, inside your own Wi-Fi.

![The dark theme with a picture in the text and the open controls](design/screens/readme-reader-dark.png)

It is made for books, manuals, reports and papers in English that have real text (no scans). Posters, slides and other languages may come out wrong.

## What is in here
- **`backend/`:** Rust, in layers (domain, app, infra, api). PDFium reads the PDF in a program of its own, rules clean it, sherpa-onnx speaks, ffmpeg makes the
  audiobooks. The apps take these crates by release tag.
- **`frontend/`:** the page, in React and TypeScript with Vite. The desktop app shows the same page.
- **`shared-cases/`:** rules that the page and the phone app both test.
- **`docs/`, `design/`, `research/`:** specs, screens and measurements from the work on it.

## Run the web version
You need Rust 1.92 or newer, g++, Node.js 22 or newer, and ffmpeg for audiobooks. Get the voice model and PDFium first:
- [kokoro-multi-lang-v1_0.tar.bz2](https://github.com/kia-salvati/lectrice/releases/download/model-kokoro-full-quality-v1/kokoro-multi-lang-v1_0.tar.bz2), unpacked into `models/kokoro-multi-lang-v1_0/`
- PDFium as described in [backend/README.md](backend/README.md)

```bash
cd backend && cargo build --release && cargo run --release -p lectrice-api   # http://127.0.0.1:7878
cd frontend && npm ci && npm run dev                                         # http://localhost:5173
```

`cargo build --release` also builds `lectrice-pdf-worker`, the program that reads the PDFs. `npm run dev:mock` shows the page with invented books and needs no backend.

Tests: `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` in `backend/`; `npm test`, `npm run lint` and `npm run build` in `frontend/`.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT),
at your option.

**Note on builds:** sherpa-onnx 1.13.x statically links espeak-ng, which is GPL-3.0. The source in
this repository is MIT/Apache-2.0, but a compiled `lectrice-api` binary built with sherpa-onnx 1.13.x
includes espeak-ng, so distributing that binary is subject to GPL-3.0. Third-party licenses:
PDFium (BSD-3-Clause, see `backend/vendor/pdfium/`), Kokoro model weights (Apache-2.0). [NOTICE](NOTICE) names other people's work inside the core.
