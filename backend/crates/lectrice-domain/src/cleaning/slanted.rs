//! Text that doesn't run left to right: watermarks, stamps in the margin, turned labels. It would cut the body text
//! where it crosses it, so it is kept apart: watermarks and stamps are removed, longer text becomes a silent note after its page.

use std::collections::{HashMap, HashSet};

use super::bands::band_key;
use super::footnotes::Footnote;
use super::lines::{Line, LineRole, build_lines};
use super::page::Page;
use crate::pdf::{BoundingBox, TextRun};

/// The same slanted text on this many pages is a watermark or a running side title.
const MIN_REPEATED_PAGES: usize = 2;
/// A stamp in the margin has at most this many words on its page.
const MAX_STAMP_WORDS: usize = 25;

pub fn slanted_lines(page: u32, runs: &[&TextRun]) -> Vec<Line> {
    runs.iter().copied().filter(|run| run.slanted).flat_map(|run| build_lines(page, 0, &[run])).collect()
}

/// Labels inside a figure belong to it, text that repeats on pages is a watermark, and a few words are a stamp in the
/// margin. More than that could be content (a table set sideways), so it is kept.
pub fn mark_slanted(pages: &mut [Page], figures: &HashMap<u32, Vec<BoundingBox>>) {
    let mut seen: HashMap<String, HashSet<u32>> = HashMap::new();
    for page in pages.iter() {
        for line in &page.slanted {
            seen.entry(band_key(&line.text)).or_default().insert(page.index);
        }
    }
    for page in pages.iter_mut() {
        let boxes = figures.get(&page.index).map_or(&[][..], Vec::as_slice);
        for line in &mut page.slanted {
            let middle = (line.left + line.right) / 2.0;
            if boxes.iter().any(|bbox| (bbox.left..=bbox.right).contains(&middle) && (bbox.bottom..=bbox.top).contains(&line.baseline)) {
                line.role = LineRole::InsideFigure;
            } else if seen.get(&band_key(&line.text)).is_some_and(|pages| pages.len() >= MIN_REPEATED_PAGES) {
                line.role = LineRole::Watermark;
            }
        }
        let words: usize = page.slanted.iter().filter(|line| line.is_content()).map(Line::word_count).sum();
        if words <= MAX_STAMP_WORDS {
            page.slanted.iter_mut().filter(|line| line.is_content()).for_each(|line| line.role = LineRole::MarginText);
        }
    }
}

/// The slanted text that stays, as one note.
pub fn side_notes(page: &Page) -> Option<Footnote> {
    let lines: Vec<Line> = page.slanted.iter().filter(|line| line.is_content()).cloned().collect();
    (!lines.is_empty() && !page.role.is_dropped()).then_some(Footnote { page: page.index, mark: String::new(), lines })
}
