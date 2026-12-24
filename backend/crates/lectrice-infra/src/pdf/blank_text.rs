//! PDFium leaves out text whose glyphs are all drawn blank, also when the PDF says which letters they are.

use pdfium_render::prelude::*;

const MAX_FORM_DEPTH: u8 = 4;
const MAX_OBJECTS_PER_PAGE: usize = 50_000;
/// PDFium's own limit for text it takes as having no width.
const NO_WIDTH: f32 = 0.01;

/// Gives blank text an outline, so it has a width and PDFium reports its letters. Only the page in memory changes.
/// Returns whether there was any.
pub fn reveal_blank_text(page: &mut PdfPage<'_>) -> bool {
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    let mut left = MAX_OBJECTS_PER_PAGE;
    page.objects().iter().filter_map(|mut object| reveal(&mut object, 0, &mut left).then_some(())).count() > 0
}

fn reveal(object: &mut PdfPageObject<'_>, depth: u8, left: &mut usize) -> bool {
    if *left == 0 {
        return false;
    }
    *left -= 1;
    if let PdfPageObject::XObjectForm(form) = object {
        return depth < MAX_FORM_DEPTH && form.iter().filter_map(|mut child| reveal(&mut child, depth + 1, left).then_some(())).count() > 0;
    }
    let is_blank = object.bounds().is_ok_and(|bounds| (bounds.right().value - bounds.left().value).abs() < NO_WIDTH);
    let PdfPageObject::Text(text) = object else { return false };
    // Moving it by nothing makes PDFium measure it again.
    is_blank && text.set_render_mode(PdfPageTextRenderMode::FilledThenStroked).is_ok() && text.translate(PdfPoints::ZERO, PdfPoints::ZERO).is_ok()
}
