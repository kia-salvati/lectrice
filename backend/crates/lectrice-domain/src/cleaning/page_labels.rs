//! Rule 2: printed page labels. Embedded labels win; without them the label is inferred from page
//! numbers printed in the header/footer bands (book C prints `11` on PDF page 11).

use std::collections::HashMap;

use super::bands::edge_numbers;
use super::page::Page;
use crate::document::PageLabel;

/// The inferred offset (PDF index − printed number) must be seen on this share of the pages with text…
const MIN_OFFSET_SHARE: f32 = 0.2;
/// …and on at least this many pages, or on both pages of a document of two.
const MIN_OFFSET_PAGES: usize = 3;

/// The label expected on each page, in page order.
pub fn resolve_labels(pages: &[Page]) -> Vec<Option<String>> {
    if pages.iter().any(|page| page.embedded_label.is_some()) {
        return pages.iter().map(|page| page.embedded_label.clone()).collect();
    }
    let Some(offset) = printed_number_offset(pages) else { return vec![None; pages.len()] };
    pages.iter().map(|page| i64::from(page.index).checked_sub(offset).filter(|number| *number >= 1).map(|number| number.to_string())).collect()
}

pub fn page_labels(pages: &[Page], labels: &[Option<String>]) -> Vec<PageLabel> {
    pages.iter().zip(labels).filter_map(|(page, label)| label.as_ref().map(|label| PageLabel { index: page.index, label: label.clone() })).collect()
}

/// How far the PDF's page index is ahead of the printed numbers.
fn printed_number_offset(pages: &[Page]) -> Option<i64> {
    let mut pages_per_offset: HashMap<i64, usize> = HashMap::new();
    for (page, numbers) in pages.iter().zip(edge_numbers(pages)) {
        for number in numbers {
            *pages_per_offset.entry(i64::from(page.index) - i64::from(number)).or_default() += 1;
        }
    }
    let text_pages = pages.iter().filter(|page| !page.lines.is_empty()).count();
    let threshold = MIN_OFFSET_PAGES.min(text_pages.max(2)).max((text_pages as f32 * MIN_OFFSET_SHARE).ceil() as usize);
    pages_per_offset.into_iter().filter(|(_, count)| *count >= threshold).max_by_key(|(offset, count)| (*count, -offset.abs())).map(|(offset, _)| offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;

    fn page(index: u32, footer: &str) -> Page {
        let lines = lines_of(&[run("Body text", 111.0, 500.0, 8.4, "Courier"), run(footer, 480.0, 63.0, 13.2, "Courier,Bold")]);
        Page { index, width: 612.0, height: 792.0, quarter_turns: 0, embedded_label: None, areas: Vec::new(), slanted: Vec::new(), lines, role: PageRole::Body }
    }

    #[test]
    fn printed_footer_numbers_give_the_labels_when_none_are_embedded() {
        let pages = [page(11, "11"), page(12, "12"), page(13, "13"), page(14, "Chapter end")];
        assert_eq!(resolve_labels(&pages), [Some("11".into()), Some("12".into()), Some("13".into()), Some("14".into())]);
    }

    #[test]
    fn embedded_labels_win_and_scattered_numbers_give_none() {
        let mut embedded = page(9, "1");
        embedded.embedded_label = Some("1".into());
        assert_eq!(resolve_labels(&[embedded]), [Some("1".into())]);
        assert_eq!(resolve_labels(&[page(1, "7"), page(2, "40")]), [None, None]);
    }

    #[test]
    fn one_off_numbered_chapter_titles_are_not_page_numbers() {
        let pages = [page(0, "1 Morning Tide"), page(1, "2 Harbour Lights"), page(2, "3 The Long Pier")];
        assert_eq!(resolve_labels(&pages), [None, None, None]);
    }
}
