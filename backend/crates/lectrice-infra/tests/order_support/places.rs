//! Two more promises on real pages: a figure stands between the texts printed above and below it, and no word is lost. What is
//! printed where comes from PDFium's runs, and the words also from poppler, not from the cleaner.

use std::collections::{BTreeMap, HashMap};

use lectrice_domain::{BlockKind, BoundingBox, CleanedBlock, CleanedDocument, PdfContent};

use super::letters;

/// A text is found again by this many letters, or by all it has…
const PROBE: usize = 14;
/// …if these are at least so many.
const MIN_PROBE: usize = 5;
/// Shorter words are too common to tell one place from another.
const MIN_WORD_LETTERS: usize = 4;
/// The empty margin of a picture can reach this far over a line.
const MARGIN: f32 = 14.0;
/// Text beside a picture can start a little higher than the picture does.
const MARGIN_ABOVE: f32 = 4.0;

/// Pages with a figure whose neighbours in the reading view are printed on its other side.
pub fn misplaced_figures(cleaned: &CleanedDocument, content: &PdfContent) -> Vec<u32> {
    let pages = printed_letters(content);
    let blocks: Vec<&CleanedBlock> = cleaned.blocks.iter().collect();
    let mut found = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        let Some(figure) = block.figure else { continue };
        let Some(printed) = pages.get(&figure.pdf_page) else { continue };
        let is_text = |block: &&&CleanedBlock| !matches!(block.kind, BlockKind::Figure | BlockKind::Note | BlockKind::Footnote | BlockKind::Heading);
        let on_page = |block: &CleanedBlock| {
            letters(&block.spans.iter().filter(|span| span.page_index == figure.pdf_page).map(|span| span.text.as_str()).collect::<String>())
        };
        let before = blocks[..index].iter().rev().take_while(|block| block.page_index + 1 >= figure.pdf_page).find(is_text).map(|block| on_page(block));
        let after = blocks[index + 1..].iter().take_while(|block| block.page_index == figure.pdf_page).find(is_text).map(|block| on_page(block));
        let same_column = |place: &BoundingBox| place.left < figure.bbox.right && place.right > figure.bbox.left;
        let is_below = before
            .and_then(|text| place_of(printed, &text[text.len().saturating_sub(PROBE)..]))
            .is_some_and(|place| same_column(&place) && place.top < figure.bbox.bottom + MARGIN);
        let is_above = after
            .and_then(|text| place_of(printed, &text[..text.len().min(PROBE)]))
            .is_some_and(|place| same_column(&place) && place.bottom > figure.bbox.top - MARGIN_ABOVE);
        if is_below || is_above {
            found.push(figure.pdf_page);
        }
    }
    found
}

type Printed = Vec<(char, BoundingBox)>;

/// The letters of each page with the place of their whole row, so that a short last line counts as part of its column.
fn printed_letters(content: &PdfContent) -> BTreeMap<u32, Printed> {
    let widths: HashMap<u32, (f32, f32)> = content.runs.iter().fold(HashMap::new(), |mut widths, run| {
        let width = widths.entry(run.pdf_page).or_insert((run.bbox.left, run.bbox.right));
        *width = (width.0.min(run.bbox.left), width.1.max(run.bbox.right));
        widths
    });
    let mut pages: BTreeMap<u32, Printed> = BTreeMap::new();
    for run in &content.runs {
        let (left, right) = widths[&run.pdf_page];
        pages.entry(run.pdf_page).or_default().extend(letters(&run.text).into_iter().map(|letter| (letter, BoundingBox { left, right, ..run.bbox })));
    }
    pages
}

/// `None` when the text is too short or stands on the page more than once.
fn place_of(printed: &Printed, text: &[char]) -> Option<BoundingBox> {
    let matches = |start: &usize| text.iter().zip(&printed[*start..]).all(|(letter, (other, _))| letter == other);
    let mut starts = (0..(printed.len() + 1).saturating_sub(text.len())).filter(matches);
    let start = starts.next().filter(|_| text.len() >= MIN_PROBE && starts.next().is_none())?;
    Some(printed[start].1)
}

/// Words of the pages that are neither in the reading view nor among the lines it removed with a rule, by page.
pub fn lost_words(cleaned: &CleanedDocument, pages: &BTreeMap<u32, String>) -> Vec<(u32, String)> {
    let mut kept: HashMap<u32, String> = HashMap::new();
    let spans = cleaned.blocks.iter().flat_map(|block| &block.spans).map(|span| (span.page_index, span.text.as_str()));
    for (page, text) in spans.chain(cleaned.removed.iter().map(|line| (line.page_index, line.text.as_str()))) {
        kept.entry(page).or_default().extend(letters(text));
    }
    // Headings take their spelling from the outline.
    let outline: String = cleaned.outline.iter().flat_map(|item| letters(&item.title)).collect();
    let mut lost = Vec::new();
    for (page, text) in pages {
        let near: String = (page.saturating_sub(1)..=page + 1).filter_map(|page| kept.get(&page)).map(String::as_str).collect();
        for word in text.split(|character: char| !character.is_alphabetic()).map(|word| letters(word).into_iter().collect::<String>()) {
            let is_page_number = word.chars().all(|letter| "ivxlc".contains(letter));
            if word.chars().count() >= MIN_WORD_LETTERS && !is_page_number && !near.contains(&word) && !outline.contains(&word) {
                lost.push((*page, word));
            }
        }
    }
    lost
}

/// The text of each page as PDFium draws it.
pub fn drawn_text(content: &PdfContent) -> BTreeMap<u32, String> {
    content.runs.iter().filter(|run| !run.slanted).fold(BTreeMap::new(), |mut pages, run| {
        let text: &mut String = pages.entry(run.pdf_page).or_default();
        text.push_str(&run.text);
        text.push('\n');
        pages
    })
}
