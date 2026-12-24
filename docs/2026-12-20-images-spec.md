# Images in the reading view: spec (2026-12-20)

The product promises (user, 2026-12-20): the reading view follows the order of the PDF, and every figure, diagram, photo
and full-page image is shown at its place, next to its caption. Images are not spoken.

## 1. The idea in one paragraph
A figure is a **region of a page**. The PDF reader lists what is drawn on each page (images, paths, gradients) with its place.
The cleaner, which is pure, groups those pieces into figures and puts each one into the block order. Then PDFium **renders the
region** to an image file. One way of making images covers photos, vector diagrams, masks, odd colour spaces and labels made of
text, and a figure looks like it does in the PDF. Pulling out the embedded image files was rejected: it misses drawn diagrams,
breaks tiled images apart and needs a decoder for every PDF image format.

## 2. Finding figures (cleaner, `cleaning/figures.rs`)
1. **Pieces:** every image, path and gradient, also inside form XObjects, cut to its clip path and the page.
2. **Decoration goes** (named rules): the same image or shape at the same place on 3 or more pages (logos, header rules), thin
   rules and underlines that belong to no figure, the boxes word processors draw behind lines of text, icons smaller than a text line or two, and page-sized backgrounds behind a full
   page of text (this includes the scan behind an OCR text layer).
3. **Grouping:** pieces that touch or nearly touch become one figure.
4. **Not a figure:** a group made only of straight lines around running text, code or table rows. That is a box, a code
   background or a table grid, and its text stays text.
5. **Text inside a figure** (labels) belongs to the picture and is not repeated as paragraphs. Running text and code are never
   swallowed, not even where the empty margin of a picture reaches over a line. Every absorbed line is reported with the rule `InsideFigure`.

## 3. Place in the order
- A figure comes before the first line below it in its own column, or after the last line above it if nothing follows.
- A figure with a caption next to it stays with that caption, on the side the PDF has it.
- A figure never cuts a paragraph. If the paragraph runs on past it, also over a page break, the figure follows the whole paragraph.
- A page with only an image is shown as a figure. A PDF with no text at all is still refused (`PdfNoText`, product rule R2.10).

## 4. The document
- New block kind `figure`: `spoken: false`, no `text`, no sentences, no cue, and
  `image: { id, width, height, columnShare }`. `width` and `height` are pixels, so the page can keep the space free before the file
  loads. `columnShare` (0–1) is how much of the text column the figure filled in the PDF, so a small figure stays small.
- `image` is missing when a figure could not be rendered. The reader then shows a short note instead of nothing.
- Figures have no sentences, so they take no sentence ids. Playback, read-ahead and exports skip them without changes.

## 5. Files
- `<data>/library/<docId>/images/<id>`; `id` is the first 32 hex digits of the SHA-256 of the file plus `.png` or `.jpg`. Equal
  figures share one file, and a name can be checked before it becomes a path.
- PNG for drawings and screenshots; JPEG (quality 85) when PNG would be large, which means a photo.
- Images are written first, then `document.json`, then `meta.json`. After that, files the new document doesn't name are deleted.
- They sit in the document's folder, so deleting a book deletes them, and the storage screens count them.

## 6. Limits (a PDF is untrusted input)
| What | Limit |
|---|---|
| Resolution | 3 pixels per point (216 dpi), less for a figure that would pass the next limit |
| One image | longest side 2400 px, at most 5 megapixels |
| Figures in one book | 3 000; further ones have no `image` |
| Image files of one book | 300 MB; further ones have no `image` |
| Objects per page, nesting | 50 000 objects, 4 levels of forms |
| Time | reading and rendering each stay inside the import's 5-minute budget |

The bitmap size follows from the region on the page, never from the size an embedded image claims. One figure that fails costs
only that figure. Images are rendered one at a time and written at once, so a large book isn't held in memory.

## 7. Serving
- HTTP: `GET /api/documents/{id}/images/{imageId}` → the bytes, `Content-Type`, `X-Content-Type-Options: nosniff` and
  `Cache-Control: private, max-age=31536000, immutable` (the name is a hash). Unknown → 404 `ImageNotFound`.
- Desktop: the `lectrice:` protocol forwards to the same router, so the route works as is. The page loads images
  through its API client and shows them from `blob:` URLs, which the app's CSP already allows.

## 8. Books that are already in a library
- `CLEANER_VERSION` goes up, so an old book is cleaned again from its saved PDF the next time it is opened.
- **Reading position:** sentence ids change. The old position is mapped by its sentence: the same text nearest to the old place, else
  the first sentence of the same page, else the nearest earlier page.
- **Cached audio:** the cleaner version is part of the cache key, so old clips are never played for new sentences. They are made again
  and the old ones age out.

## 9. Android
- `lectrice-ffi`: `BlockKind::Figure`, `Block.image` and `image_file(document_id, image_id) -> path`.
- The app decodes at display size and only near the visible area, keeps the free space from `width` and `height`, and gives
  the figure a content description.
- The shell adds `figures` to `Adapters` (the same `PdfiumTextSource` object).
