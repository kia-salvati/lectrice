//! Rules 6 and 7: whole-page classifiers. The outline is tried first, then the shape of the lines.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::lines::{Line, LineRole};
use super::page::{Page, PageRole};
use crate::pdf::OutlineItem;

/// The table of contents is looked for in the first pages, the index in the last ones, copyright at either end.
const FRONT_SHARE: f32 = 0.15;
const BACK_SHARE: f32 = 0.35;
const COPYRIGHT_FRONT_SHARE: f32 = 0.1;
const COPYRIGHT_BACK_SHARE: f32 = 0.03;
const MIN_FRONT_PAGES: usize = 10;
/// A chapter number or a subtitle may stand above the title of a special section.
const MAX_LINES_ABOVE_TITLE: usize = 2;
const MAX_TITLE_WORDS: usize = 4;
/// Pages of contents follow each other; one page in between may look different (a part title).
const MAX_CONTENTS_GAP: u32 = 2;
/// Headings are at least this share of the text's size, or bold where the text isn't.
const HEADING_SIZE_RATIO: f32 = 1.15;
/// This share of a page's entries naming headings of the book makes it a table of contents.
const MIN_NAMED_SHARE: f32 = 0.5;
const MIN_LISTING_LINES: usize = 5;
/// Share of a page's lines that must look like TOC or index entries.
const LISTING_SHARE: f32 = 0.4;
const BIBLIOGRAPHY_SHARE: f32 = 0.3;
const MIN_BIBLIOGRAPHY_ENTRIES: usize = 3;

static TOC_ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"((\.\s*){2,}|\s)(\d{1,4}|[ivxlc]{1,7})$").expect("valid regex"));
static INDEX_ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(,\s*\d+(\s*[–-]\s*\d+)?([,.\s]|$))|(\bsee also\b)").expect("valid regex"));
static BIBLIOGRAPHY_ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[[A-Za-z+]+\d*[a-z]?\]").expect("valid regex"));
static COPYRIGHT_MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bISBN(-1[03])?:?\s*\d[\d‐-]{9,}|all rights reserved|copyright\s*©|©\s*\d{4}").expect("valid regex"));

pub fn classify_pages(pages: &mut [Page], outline: &[OutlineItem]) {
    let page_count = pages.len();
    for page in pages.iter_mut() {
        if page.content_char_count() == 0 {
            page.role = PageRole::Empty;
        }
    }
    for (role, first, last) in outline_sections(outline, pages.last().map_or(0, |page| page.index)) {
        // A section that starts below other text leaves that page as it is.
        let first = if pages.iter().any(|page| page.index == first && starts_below_text(page, role)) { first + 1 } else { first };
        for page in pages.iter_mut().filter(|page| page.role == PageRole::Body && (first..=last).contains(&page.index)) {
            page.role = role;
        }
    }
    let headings = HeadingWords::of(pages, outline);
    let mut previous = PageRole::Body;
    let mut last_contents: Option<u32> = None;
    for (position, page) in pages.iter_mut().enumerate() {
        if page.role == PageRole::Body {
            let contents_near = last_contents.is_some_and(|last| page.index - last <= MAX_CONTENTS_GAP);
            page.role = role_from_lines(page, position, page_count, previous, contents_near || names_contents(page) || headings.are_named_by(page));
        }
        if page.role == PageRole::TableOfContents {
            last_contents = Some(page.index);
        }
        previous = page.role;
    }
}

/// The words of the lines set larger or bolder than the text, and of the outline's titles: the headings a table of contents names.
struct HeadingWords(HashSet<String>);

impl HeadingWords {
    fn of(pages: &[Page], outline: &[OutlineItem]) -> Self {
        let titles = outline.iter().map(|item| words_key(&item.title)).filter(|title| !title.is_empty());
        let mut chars: HashMap<(i32, bool), usize> = HashMap::new();
        for line in pages.iter().flat_map(Page::content_lines) {
            *chars.entry(((line.size * 10.0).round() as i32, line.all_bold)).or_default() += line.char_count();
        }
        let Some(((body_size, body_bold), _)) = chars.into_iter().max_by_key(|((size, bold), count)| (*count, *size, *bold)) else {
            return Self(titles.collect());
        };
        let is_heading = |line: &Line| (line.size * 10.0).round() as i32 as f32 >= body_size as f32 * HEADING_SIZE_RATIO || line.all_bold && !body_bold;
        Self(pages.iter().flat_map(Page::content_lines).filter(|line| is_heading(line)).map(|line| words_key(&line.text)).chain(titles).collect())
    }

    /// Most entries of the page, without their page numbers, are headings of the book.
    fn are_named_by(&self, page: &Page) -> bool {
        let entries: Vec<String> =
            page.content_lines().filter(|line| TOC_ENTRY.is_match(line.text.trim())).map(|line| words_key(&TOC_ENTRY.replace(line.text.trim(), ""))).collect();
        let named = entries.iter().filter(|entry| self.0.contains(*entry)).count();
        !entries.is_empty() && named as f32 >= entries.len() as f32 * MIN_NAMED_SHARE
    }
}

fn words_key(text: &str) -> String {
    text.split(|character: char| !character.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join(" ")
}

/// A title or running header of a few words names the contents (`Contents`, `Contents at a Glance`, `Brief Contents`).
fn names_contents(page: &Page) -> bool {
    let is_title = |text: &str| text.split_whitespace().count() <= MAX_TITLE_WORDS && text.to_lowercase().contains("contents");
    let headers = page.lines.iter().filter(|line| line.role == LineRole::RunningHeader);
    page.content_lines().take(MAX_LINES_ABOVE_TITLE + 1).chain(headers).any(|line| is_title(&line.text))
}

/// The section's title stands on the page, with more than a few lines above it.
fn starts_below_text(page: &Page, role: PageRole) -> bool {
    page.content_lines().position(|line| role_for_title(&line.text) == Some(role)).is_some_and(|position| position > MAX_LINES_ABOVE_TITLE)
}

pub(super) fn role_for_title(title: &str) -> Option<PageRole> {
    let normalized: String = title.trim_start_matches(|character: char| !character.is_alphabetic()).to_lowercase();
    match normalized.trim() {
        "contents" | "table of contents" | "toc" => Some(PageRole::TableOfContents),
        "index" => Some(PageRole::Index),
        "bibliography" | "references" | "works cited" => Some(PageRole::Bibliography),
        "copyright" => Some(PageRole::Copyright),
        _ => None,
    }
}

/// `(role, first page, last page)` for outline items whose title names a special section. A section
/// ends where the next item of the same or a higher level starts.
fn outline_sections(outline: &[OutlineItem], last_page: u32) -> Vec<(PageRole, u32, u32)> {
    let mut sections = Vec::new();
    for (position, item) in outline.iter().enumerate() {
        let (Some(role), Some(first)) = (role_for_title(&item.title), item.pdf_page) else { continue };
        let next_start = outline[position + 1..].iter().filter(|next| next.level <= item.level).filter_map(|next| next.pdf_page).find(|page| *page > first);
        sections.push((role, first, next_start.map_or(last_page, |page| page - 1)));
    }
    sections
}

/// `is_contents`: there is proof besides the shape of its lines that the page is part of a table of contents.
fn role_from_lines(page: &Page, position: usize, page_count: usize, previous: PageRole, is_contents: bool) -> PageRole {
    let texts: Vec<&str> = page.content_lines().map(|line| line.text.trim()).collect();
    let share = |regex: &Regex| texts.iter().filter(|text| regex.is_match(text)).count() as f32 / texts.len().max(1) as f32;
    let in_front = |share_of_pages: f32| position < MIN_FRONT_PAGES.max((page_count as f32 * share_of_pages) as usize);
    let in_back = |share_of_pages: f32| position as f32 >= page_count as f32 * (1.0 - share_of_pages);
    let enough_lines = texts.len() >= MIN_LISTING_LINES;

    // Lines ending in numbers are also tables of objectives or prices, so the shape alone is no proof.
    if enough_lines && in_front(FRONT_SHARE) && share(&TOC_ENTRY) >= LISTING_SHARE && is_contents {
        return PageRole::TableOfContents;
    }
    let starts_index = texts.first().is_some_and(|first| first.eq_ignore_ascii_case("index"));
    if enough_lines && in_back(BACK_SHARE) && share(&INDEX_ENTRY) >= LISTING_SHARE && (starts_index || previous == PageRole::Index) {
        return PageRole::Index;
    }
    let bibliography_entries = texts.iter().filter(|text| BIBLIOGRAPHY_ENTRY.is_match(text)).count();
    if bibliography_entries >= MIN_BIBLIOGRAPHY_ENTRIES && share(&BIBLIOGRAPHY_ENTRY) >= BIBLIOGRAPHY_SHARE {
        return PageRole::Bibliography;
    }
    let at_an_end = in_front(COPYRIGHT_FRONT_SHARE) || in_back(COPYRIGHT_BACK_SHARE);
    if at_an_end && texts.iter().any(|text| COPYRIGHT_MARK.is_match(text)) {
        return PageRole::Copyright;
    }
    PageRole::Body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::pdf::TextRun;

    fn item(title: &str, level: u8, page: u32) -> OutlineItem {
        OutlineItem { title: title.into(), level, pdf_page: Some(page) }
    }

    #[test]
    fn outline_sections_end_at_the_next_item_of_the_same_level() {
        let outline = [item("Table of Contents", 1, 5), item("0: Preface", 1, 9), item("Editions", 2, 9), item("Index", 1, 308)];
        assert_eq!(outline_sections(&outline, 308), [(PageRole::TableOfContents, 5, 8), (PageRole::Index, 308, 308)]);
    }

    fn page_of(index: u32, runs: &[TextRun]) -> Page {
        Page {
            index,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            lines: lines_of(runs),
            areas: Vec::new(),
            slanted: Vec::new(),
            role: PageRole::Body,
        }
    }

    /// Twelve lines that end in a number, under `title` when given.
    fn listing(title: Option<&str>, entry: &str) -> Page {
        let mut runs: Vec<TextRun> = title.map(|title| run(title, 54.0, 740.0, 10.0, "Body")).into_iter().collect();
        runs.extend((0..12).map(|row| run(&format!("{entry} {}", 3 + row * 4), 54.0, 700.0 - row as f32 * 14.0, 10.0, "Body")));
        page_of(0, &runs)
    }

    /// Body pages, then `pages`, then more body pages: the role of each of `pages`.
    fn roles(pages: Vec<Page>) -> Vec<PageRole> {
        let count = pages.len() as u32;
        let prose = |index: u32| {
            page_of(index, &(0..12).map(|row| run("The keeper carries the lamp.", 54.0, 700.0 - row as f32 * 14.0, 10.0, "Body")).collect::<Vec<_>>())
        };
        let mut book: Vec<Page> = (0..2).map(prose).collect();
        book.extend(pages.into_iter().enumerate().map(|(at, page)| Page { index: 2 + at as u32, ..page }));
        book.extend((2 + count..40).map(prose));
        classify_pages(&mut book, &[]);
        book[2..2 + count as usize].iter().map(|page| page.role).collect()
    }

    #[test]
    fn lines_that_end_in_numbers_are_contents_only_with_proof() {
        assert_eq!(roles(vec![listing(None, "Compare the lamps of the harbour")]), [PageRole::Body], "a table of objectives");
        assert_eq!(roles(vec![listing(Some("Contents"), "The Lamp"), listing(None, "The River")]), [PageRole::TableOfContents; 2]);
        let mut named = vec![listing(None, "The Lamp")];
        named[0].lines.extend(lines_of(&[run("The Lamp", 54.0, 300.0, 16.0, "Body")]));
        assert_eq!(roles(named)[0], PageRole::TableOfContents, "its entries name headings of the book");
        let prose = |index: u32| {
            page_of(index, &(0..12).map(|row| run("The keeper carries the lamp.", 54.0, 700.0 - row as f32 * 14.0, 10.0, "Body")).collect::<Vec<_>>())
        };
        let mut book: Vec<Page> = (0..2).map(prose).collect();
        book.push(Page { index: 2, ..listing(None, "The Lamp") });
        book.extend((3..40).map(prose));
        let outline = [OutlineItem { title: "The Lamp".into(), level: 1, pdf_page: Some(30) }];
        classify_pages(&mut book, &outline);
        assert_eq!(book[2].role, PageRole::TableOfContents, "its entries name the outline's titles");
    }

    #[test]
    fn entry_shapes() {
        assert!(TOC_ENTRY.is_match("Notes on lamps .... 5"));
        assert!(TOC_ENTRY.is_match("Big Lamps vs Little Lamps 7"));
        assert!(INDEX_ENTRY.is_match("BOSS, 351–352"));
        assert!(INDEX_ENTRY.is_match("lantern shapes, 31-39"));
        assert!(BIBLIOGRAPHY_ENTRY.is_match("[AG90] D. Alexander"));
        assert!(BIBLIOGRAPHY_ENTRY.is_match("[RBP+91] James"));
        assert!(COPYRIGHT_MARK.is_match("ISBN: 978-1-234-56789-7"));
        assert!(COPYRIGHT_MARK.is_match("ISBN-13: 978-0-12-345678-9"));
        assert!(!COPYRIGHT_MARK.is_match("Type the ISBN (9781234567897) in the form and press Send."));
        assert!(!COPYRIGHT_MARK.is_match("the copyright holder of the code"));
    }
}
