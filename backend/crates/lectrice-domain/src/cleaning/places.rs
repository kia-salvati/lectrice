//! Where the content of a page enters the cleaning: past this, every place and size is a number that the rules can compare, add
//! and multiply.
//!
//! A PDF can multiply a place up to infinity or to something that is no number at all. Such a "place" isn't even near itself, so
//! a rule that looks for its neighbours never comes to an end, and each new rule would have to think of it again.
//! - A number too large for any page is brought back to the edge of what a page can be: the text stays on its side of the others.
//! - Text whose start or size is no number can't be put in any order by its place. It isn't dropped: programs that calculate with
//!   more digits may well show it. It keeps the order it was drawn in and becomes a silent note after its page.
//! - A drawing whose place is no number can't be cut out of its page, so it is left out.

use std::collections::HashMap;

use super::lines::build_lines;
use super::page::{Page, PageRole};
use crate::pdf::{BoundingBox, PdfContent, TextRun};

/// In points. A page has at most 14 400 on a side; products of two such places are still far from the largest number.
const MAX_PLACE: f32 = 1_000_000.0;

/// Makes all places and sizes of the content usable, and takes out the text that has none: one run for each page.
pub fn take_unplaced(content: &mut PdfContent) -> HashMap<u32, TextRun> {
    for page in &mut content.pages {
        page.width = within_a_page(page.width).max(0.0);
        page.height = within_a_page(page.height).max(0.0);
    }
    content.graphics.retain(|graphic| !edges(&graphic.bbox).iter().any(|edge| edge.is_nan()));
    for graphic in &mut content.graphics {
        graphic.bbox = upright(edges(&graphic.bbox).map(within_a_page));
    }
    let mut unplaced: HashMap<u32, TextRun> = HashMap::new();
    for run in content.runs.extract_if(.., |run| [run.bbox.left, run.baseline, run.font_size].iter().any(|value| value.is_nan())) {
        match unplaced.get_mut(&run.pdf_page) {
            Some(joined) => join(joined, &run),
            None => {
                let nowhere = BoundingBox { left: 0.0, bottom: 0.0, right: 0.0, top: 0.0 };
                unplaced.insert(run.pdf_page, TextRun { bbox: nowhere, baseline: 0.0, font_size: 0.0, line_end_hyphen: false, slanted: false, ..run });
            }
        }
    }
    for run in &mut content.runs {
        run.baseline = within_a_page(run.baseline);
        run.font_size = within_a_page(run.font_size).abs();
        let left = within_a_page(run.bbox.left);
        let or = |edge: f32, start: f32| if edge.is_nan() { start } else { within_a_page(edge) };
        run.bbox = upright([left, or(run.bbox.bottom, run.baseline), or(run.bbox.right, left), or(run.bbox.top, run.baseline)]);
    }
    unplaced
}

fn within_a_page(value: f32) -> f32 {
    value.clamp(-MAX_PLACE, MAX_PLACE)
}

/// The box between these edges, also when they were given the other way around.
fn upright([left, bottom, right, top]: [f32; 4]) -> BoundingBox {
    BoundingBox { left: left.min(right), bottom: bottom.min(top), right: left.max(right), top: bottom.max(top) }
}

fn edges(bbox: &BoundingBox) -> [f32; 4] {
    [bbox.left, bbox.bottom, bbox.right, bbox.top]
}

/// Letters without a place come one by one, with the spaces between their words; whole words come without.
fn join(joined: &mut TextRun, run: &TextRun) {
    let is_letter = |text: &str| text.trim_end().chars().count() <= 1;
    let ends_apart = joined.text.ends_with(char::is_whitespace) || run.text.starts_with(char::is_whitespace);
    if !ends_apart && !is_letter(&run.text) {
        joined.text.push(' ');
    }
    joined.text.push_str(&run.text);
}

/// Puts the text without a place beside the other text that is kept out of the page's lines. A page with nothing else is still
/// a page with text.
pub fn keep_unplaced(pages: &mut [Page], unplaced: &HashMap<u32, TextRun>) {
    for page in pages {
        let Some(run) = unplaced.get(&page.index) else { continue };
        page.slanted.extend(build_lines(page.index, 0, &[run]));
        if page.role == PageRole::Empty {
            page.role = PageRole::Body;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::clean_content;
    use crate::cleaning::lines::tests::run;
    use crate::document::BlockKind;
    use crate::pdf::{GraphicKind, PageGraphic, PdfPage};

    fn content(runs: Vec<TextRun>, graphics: Vec<PageGraphic>) -> PdfContent {
        let page = PdfPage { index: 1, width: 612.0, height: 792.0, quarter_turns: 0, label: None };
        PdfContent { pages: vec![page], runs, graphics, ..PdfContent::default() }
    }

    /// The letters of `text`, each with the space after it, at a place that is no number.
    fn nowhere(text: &str) -> Vec<TextRun> {
        let letters = text.split_inclusive(' ').flat_map(|word| {
            let (word, space) = word.strip_suffix(' ').map_or((word, ""), |word| (word, " "));
            let last = word.chars().count() - 1;
            word.chars().enumerate().map(move |(index, letter)| if index == last { format!("{letter}{space}") } else { letter.to_string() })
        });
        letters
            .map(|letter| TextRun { bbox: BoundingBox { left: f32::NAN, ..run("", 0.0, 0.0, 9.0, "").bbox }, ..run(&letter, 0.0, 700.0, 9.0, "Body") })
            .collect()
    }

    fn shown(content: &PdfContent) -> Vec<(BlockKind, String)> {
        clean_content(content).blocks.iter().map(|block| (block.kind, block.spans.iter().map(|span| span.text.as_str()).collect())).collect()
    }

    #[test]
    fn text_at_a_place_that_is_no_number_is_kept_as_a_note_after_its_page() {
        let own = run("The keeper trims the lamp before dusk comes.", 72.0, 700.0, 10.0, "Body");
        let mut runs = nowhere("fog over the pier");
        runs.insert(3, own);
        let note = (BlockKind::Footnote, "fog over the pier".to_string());
        assert_eq!(shown(&content(runs, Vec::new())), [(BlockKind::Paragraph, "The keeper trims the lamp before dusk comes.".to_string()), note.clone()]);
        assert_eq!(shown(&content(nowhere("fog over the pier"), Vec::new())), [note], "also on a page with nothing else");
    }

    #[test]
    fn a_place_too_large_for_a_page_stays_on_its_side_and_a_missing_edge_is_the_start_of_the_text() {
        let far = TextRun {
            bbox: BoundingBox { left: f32::NEG_INFINITY, right: f32::INFINITY, bottom: f32::NAN, top: 3e38 },
            ..run("far", 0.0, 700.0, -9.0, "Body")
        };
        let half = TextRun { bbox: BoundingBox { right: f32::NAN, ..run("", 72.0, 700.0, 9.0, "").bbox }, ..run("half", 72.0, 700.0, 9.0, "Body") };
        let drawing =
            |left: f32| PageGraphic { pdf_page: 1, bbox: BoundingBox { left, bottom: 0.0, right: 9.0, top: f32::INFINITY }, kind: GraphicKind::Shape };
        let mut content = content(vec![far, half], vec![drawing(f32::NAN), drawing(1.0)]);
        assert!(take_unplaced(&mut content).is_empty());
        assert_eq!(content.runs[0].bbox, BoundingBox { left: -MAX_PLACE, bottom: 700.0, right: MAX_PLACE, top: MAX_PLACE });
        assert_eq!((content.runs[0].font_size, content.runs[1].bbox.right), (9.0, 72.0));
        assert_eq!(
            content.graphics.iter().map(|graphic| graphic.bbox).collect::<Vec<_>>(),
            [BoundingBox { left: 1.0, bottom: 0.0, right: 9.0, top: MAX_PLACE }]
        );
    }
}
