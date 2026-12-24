# Images in the reading view: UI brief (Opus → Fable, 2026-12-20)

Behaviour and data: `docs/2026-12-20-images-spec.md` §4 and §7. This brief decides what is built; don't add ideas.

## Part 1: mockup `design/2026-12-20-images-options.html`
One local, self-contained HTML file (no network, no external fonts or scripts) in the look of the app: take the colours, type and
sizes from `frontend/src/styles/tokens.css` and `frontend/src/components/ReadingView/`; for the phone take
`design/2026-10-23-android-quiet-v2.html`. Show every option in a **desktop frame** and a **phone frame**, light and dark (one theme
switch for the page). Invented text only (a made-up book about gardens or lamps) and drawings made as inline SVG: one wide
diagram with labels, one "photo" (an SVG scene with gradients), one small drawing, one tall one. No visible scrollbars.

| Option | In the text | Enlarge |
|---|---|---|
| **A "In the column" (recommended)** | The figure keeps the share of the column it had in the PDF, never wider than the column, centred. Caption under it. | Click/tap opens the viewer |
| **B "Wide"** | Like A, but a figure that filled the column in the PDF breaks out up to 1.4× the column on the desktop; edge to edge on the phone | Same viewer |
| **C "Compact"** | Every figure at most 220 px high, so reading stays dense | Viewer needed for detail |

Same for all options, shown once each in a "details" row with 2 choices where noted:
- **Dark theme:** (1, recommended) the picture keeps its colours on a light card with 6 px corners, dimmed to 90 % brightness;
  (2) drawings inverted, photos unchanged.
- **Loading:** the space is already there (`width`/`height` are known): a flat `--bg2` area, no spinner, no jump; the picture fades in
  over 150 ms (no fade with `prefers-reduced-motion`).
- **Could not be shown:** a one-line box: "This image couldn't be shown. It's on page 37 of the PDF."
- **Viewer:** dark backdrop, picture fitted to the window, caption under it, Close button top right; Esc, backdrop click and Back
  close it; on the phone pinch and double-tap zoom. Focus returns to the figure.
- While listening, a figure is never highlighted, and nothing is spoken for it.

A short text above each option: what it is, good for, cost. Mark A with "Recommended" and why: it looks like the book, text width
stays calm, and detail is one tap away.

## Part 2: code in `frontend/` (option A, dark theme choice 1)
- `types/document.ts`: `FigureBlock { kind: 'figure'; spoken: false; sentences: []; image?: FigureImage }`,
  `FigureImage { id: string; width: number; height: number; columnShare: number }`. It isn't a `SkippedBlock`: check every place that
  treats "`spoken` in block" as skipped or assumes a block has a sentence (`BlockView.isSkipped`, `utils/`, hooks, page markers: a
  page that starts with a figure still gets its marker, before the figure).
- `api/`: the image comes through the API client the way audio does (`requestBlob`, `/documents/{id}/images/{imageId}`) and is
  shown from an object URL (the CSP allows `blob:`), because the desktop has no HTTP origin. Revoke the URL on unmount. Load it only
  when the figure comes near the view (IntersectionObserver, about one window height ahead).
- `components/FigureView/` (`FigureView.tsx`, `FigureViewer.tsx`, CSS modules, a `useFigureImage` hook). The picture sits in a
  `button` ("Enlarge image, page 37"). The following caption is the `alt` text when there is one, else "Figure on page 37".
- The viewer is a native `<dialog>` with `showModal()`. Player keyboard shortcuts must not fire while it is open.
- Mock API: add two figures (inline SVG blobs, one with a caption) and one without `image`.
- Tests in the repo's style (`node --test`) for every pure helper. `npm run lint`, `npm test` and `npm run build` pass.
- Follow `rules/CLAUDE_FRONTEND_RULES.md`. No new dependency. Comments only for non-obvious intent.
- **Don't touch** `src/desktop/**` or the model download code: another agent works there.
