//! Some PDFs draw every letter by itself. Where two equal letters overlap (`ff` in `stuff`), PDFium takes the second for a shadow
//! of the first and drops it.

use pdfium_render::prelude::*;

const MAX_OBJECTS_PER_PAGE: usize = 50_000;
/// PDFium compares a piece of text with this many before it.
const COMPARED: usize = 5;
/// The second of two letters stands at least this share of its width further on; a shadow or a fake bold less.
const MIN_STEP_SHARE: f32 = 0.35;
/// Equal letters have boxes equal to this many points.
const SAME_BOX_TOLERANCE: f32 = 0.05;
/// Enough of a difference for PDFium to see two sizes, and far too little for a reader.
const SIZE_NUDGE: f32 = 1.0001;

/// Makes the second of two such letters differ from the first. Only the page in memory changes.
pub fn keep_double_letters(page: &PdfPage<'_>) {
    let mut before: [Option<PdfRect>; COMPARED] = [None; COMPARED];
    let mut next = 0;
    for object in page.objects().iter().take(MAX_OBJECTS_PER_PAGE) {
        let PdfPageObject::Text(text) = &object else { continue };
        let Ok(bounds) = object.bounds().map(|bounds| bounds.to_rect()) else { continue };
        if before.iter().flatten().any(|earlier| is_double(earlier, &bounds)) {
            // A letter that can't be changed is lost, as it was before.
            let _ = text.set_unscaled_font_size(PdfPoints::new(text.unscaled_font_size().value * SIZE_NUDGE));
        }
        before[next % COMPARED] = Some(bounds);
        next += 1;
    }
}

fn is_double(first: &PdfRect, second: &PdfRect) -> bool {
    let width = second.width().value;
    let near = |one: PdfPoints, other: PdfPoints| (one.value - other.value).abs() < SAME_BOX_TOLERANCE;
    let same_box = near(first.width(), second.width()) && near(first.bottom(), second.bottom()) && near(first.top(), second.top());
    let overlaps = first.right().value > second.left().value;
    width > 0.0 && same_box && overlaps && second.left().value - first.left().value >= width * MIN_STEP_SHARE
}
