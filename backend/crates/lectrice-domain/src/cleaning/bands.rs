//! Rules 4 and 5: running headers, footers and page numbers, found by position (never by char order).

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::lines::{Line, LineRole, split_cells};
use super::page::Page;

/// The top band starts at this share of the page height (measured from the bottom).
const TOP_BAND_START: f32 = 0.88;
/// The bottom band ends at this share of the page height.
const BOTTOM_BAND_END: f32 = 0.10;
/// A band text seen on this share of the pages with text is a running header or footer…
const REPEATED_SHARE: f32 = 0.3;
const MAX_HEADER_STEP: u32 = 2;
const MIN_SENTENCE_WORDS: usize = 4;
/// …and on at least this many pages.
const MIN_REPEATED_PAGES: usize = 3;
/// A number counts as a possible page number when its line's shape is seen on at least this many pages.
const MIN_SHAPE_PAGES: usize = 2;
/// Stands for the page number when two band texts are compared.
const PAGE_MARK: &str = "#";
/// A header names its page once or twice. Each place costs a copy of the line, so a line that repeats the number
/// thousands of times is looked at only this far.
const MAX_LABEL_PLACES: usize = 4;
/// A displaced running head has no line closer than this many of its sizes above or below it that starts where it starts (as the
/// lines of a paragraph or a list do)…
const NEIGHBOUR_LINES: f32 = 2.0;
/// …give or take this many points.
const SAME_EDGE: f32 = 2.0;
/// A page has one displaced head; lines that name the section past this many are not looked at.
const MAX_DISPLACED_NAMES: usize = 8;
/// Pieces of a line this many points larger or smaller than the line are in another type.
const OTHER_SIZE: f32 = 0.5;
/// Sections of the same name looked at before a page (`Review Questions` in each chapter): the last ones are its own.
const MAX_SECTIONS_LOOKED_AT: usize = 4;
/// Headings are at least this share of the text's size, or bold and about as large as it.
const MIN_HEADING_SIZE_RATIO: f32 = 1.15;
const MIN_BOLD_HEADING_SIZE_RATIO: f32 = 0.95;

static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").expect("valid regex"));
/// Printed roman page numbers are lowercase; an uppercase `I` is more likely a part heading.
static PAGE_NUMBER_ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,4}|[ivxlc]{1,7})$").expect("valid regex"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Band {
    Top,
    Bottom,
}

/// What makes two band lines the same header. The size counts too: a chapter's title at the top of its first page is
/// larger than the running header that repeats it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BandKey {
    band: Band,
    text: String,
    size: i32,
}

impl BandKey {
    fn new(band: Band, text: &str, line: &Line) -> Self {
        let text = text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        Self { band, text, size: line.size.round() as i32 }
    }
}

/// How the book sets its text, to tell a heading at the top of a page from a running header.
struct BodyType {
    size: f32,
    bold: bool,
}

impl BodyType {
    fn of(pages: &[Page]) -> Option<Self> {
        let mut chars: HashMap<(i32, bool), usize> = HashMap::new();
        for line in pages.iter().flat_map(Page::content_lines) {
            *chars.entry(((line.size * 10.0).round() as i32, line.all_bold)).or_default() += line.char_count();
        }
        let ((size, bold), _) = chars.into_iter().max_by_key(|((size, bold), count)| (*count, *size, *bold))?;
        Some(Self { size: size as f32 / 10.0, bold })
    }

    fn is_heading_like(&self, line: &Line) -> bool {
        line.size >= self.size * MIN_HEADING_SIZE_RATIO || line.all_bold && !self.bold && line.size >= self.size * MIN_BOLD_HEADING_SIZE_RATIO
    }
}

pub fn band_of(line: &Line, page_height: f32) -> Option<Band> {
    if line.baseline >= page_height * TOP_BAND_START {
        Some(Band::Top)
    } else if line.baseline <= page_height * BOTTOM_BAND_END {
        Some(Band::Bottom)
    } else {
        None
    }
}

/// The first and last tokens of a band line, split on spaces and `|` (`12 | Chapter 2`, `… Lanterns | 13`).
pub fn edge_tokens(text: &str) -> Option<(&str, &str)> {
    let mut tokens = text.split(|character: char| character.is_whitespace() || character == '|').filter(|token| !token.is_empty());
    let first = tokens.next()?;
    Some((first, tokens.next_back().unwrap_or(first)))
}

/// Marks running headers, footers and page numbers. `labels[i]` is the printed label expected on `pages[i]`.
///
/// Text goes only with proof that it belongs to the page and not to the book's text. Either the same words stand there page after
/// page, or one number in them counts along with the pages and the rest is the same. `Lesson 1`, `Lesson 2` and `3 May`, `4 May` at
/// the top of their pages prove nothing: they stay.
pub fn mark_running_headers(pages: &mut [Page], labels: &[Option<String>]) {
    let Some(body) = BodyType::of(pages) else { return };
    let proof = Proof::of(pages, labels, &body);
    for (page, label) in pages.iter_mut().zip(labels) {
        let height = page.height;
        let has_bare_number = has_bare_number(page, label.as_deref());
        let is_header = |line: &Line, band: Band| proof.is_running_header(line, band, label.as_deref(), has_bare_number, &body);
        let mut lines = Vec::with_capacity(page.lines.len());
        for mut line in std::mem::take(&mut page.lines) {
            let Some(band) = band_of(&line, height).filter(|_| line.is_content()) else {
                lines.push(line);
                continue;
            };
            if PAGE_NUMBER_ONLY.is_match(line.text.trim()) {
                line.role = LineRole::PageNumber;
            } else if is_header(&line, band) {
                // A table's first row can share its baseline with the running head: only the head goes.
                let mut cells = if holds_other_text(&line) { split_cells(&line) } else { Vec::new() };
                for cell in &mut cells {
                    if PAGE_NUMBER_ONLY.is_match(cell.text.trim()) {
                        cell.role = LineRole::PageNumber;
                    } else if is_header(cell, band) {
                        cell.role = LineRole::RunningHeader;
                    }
                }
                let is_split = cells.iter().any(|cell| cell.role == LineRole::RunningHeader) && cells.iter().any(Line::is_content);
                if is_split {
                    lines.extend(cells);
                    continue;
                }
                line.role = LineRole::RunningHeader;
            }
            lines.push(line);
        }
        page.lines = lines;
    }
    mark_displaced_section_names(pages, &proof, &body);
}

/// Cells in a size other than the line's own: text of the page beside the header.
fn holds_other_text(line: &Line) -> bool {
    line.has_cells() && line.pieces.iter().any(|piece| (piece.size - line.size).abs() > OTHER_SIZE)
}

/// A word processor may set a page's running head away from the top: just above or below the heading it repeats, or cut in two
/// parts. Such a line goes when it is set exactly like the book's running headers, is no line of a paragraph, and names the section its
/// page is in (or the one starting on the next page) or repeats a part of the running headers of other pages.
fn mark_displaced_section_names(pages: &mut [Page], proof: &Proof, body: &BodyType) {
    let style = |line: &Line| (line.font.clone(), (line.size * 10.0).round() as i32);
    let mut pages_with: HashMap<(String, i32), HashSet<u32>> = HashMap::new();
    let mut pages_naming: HashMap<String, HashSet<u32>> = HashMap::new();
    for page in pages.iter() {
        for line in page.lines.iter().filter(|line| line.role == LineRole::RunningHeader && line.text.contains(char::is_alphabetic)) {
            pages_with.entry(style(line)).or_default().insert(page.index);
            for part in header_parts(&line.text) {
                pages_naming.entry(part).or_default().insert(page.index);
            }
        }
    }
    let header_styles: HashSet<(String, i32)> = pages_with.into_iter().filter(|(_, pages)| pages.len() >= MIN_REPEATED_PAGES).map(|(style, _)| style).collect();
    if header_styles.is_empty() {
        return;
    }
    let header_names: HashSet<String> = pages_naming.into_iter().filter(|(_, pages)| pages.len() >= MIN_REPEATED_PAGES).map(|(part, _)| part).collect();
    for page in pages.iter_mut() {
        let index = page.index;
        let repeats_heading = |line: &Line| proof.headings.is_current(&words_key(&line.text), index);
        let is_alone = |line: &Line, lines: &[Line]| {
            let near = |other: &Line| (other.baseline - line.baseline).abs() < line.size * NEIGHBOUR_LINES && (other.left - line.left).abs() < SAME_EDGE;
            !lines.iter().any(|other| !std::ptr::eq(other, line) && other.is_content() && near(other))
        };
        let repeats_a_header = |line: &Line| {
            let parts = header_parts(&line.text);
            !parts.is_empty() && parts.iter().all(|part| header_names.contains(part))
        };
        let names_section = |line: &Line| {
            line.is_content()
                && !body.is_heading_like(line)
                // A word in italics may give the line its font: one piece in the headers' font is enough.
                && line.pieces.iter().any(|piece| header_styles.contains(&(piece.font.clone(), (piece.size * 10.0).round() as i32)))
                && line.text.trim_start().starts_with(char::is_alphanumeric)
                && (repeats_heading(line) || repeats_a_header(line))
        };
        // Each candidate is compared with every line of the page.
        let displaced: Vec<usize> = (0..page.lines.len())
            .filter(|&at| names_section(&page.lines[at]))
            .take(MAX_DISPLACED_NAMES)
            .filter(|&at| is_alone(&page.lines[at], &page.lines))
            .collect();
        for at in displaced {
            page.lines[at].role = LineRole::RunningHeader;
        }
    }
}

/// The headings of the book in page order: consecutive lines set alike make one heading.
struct SectionHeadings {
    /// For the words of each heading, the pages its sections start on and the page where the next heading of its size
    /// starts, in page order.
    sections: HashMap<String, Vec<(u32, u32)>>,
}

impl SectionHeadings {
    fn of(pages: &[Page], body: &BodyType) -> Self {
        // Page, size in tenths of a point, and words.
        let mut headings: Vec<(u32, i32, String)> = Vec::new();
        for page in pages {
            let mut previous: Option<&Line> = None;
            for line in &page.lines {
                if !body.is_heading_like(line) {
                    previous = None;
                    continue;
                }
                let size = (line.size * 10.0).round() as i32;
                match headings.last_mut() {
                    Some((on, last_size, words)) if previous.is_some() && *on == page.index && *last_size == size => {
                        words.push(' ');
                        words.push_str(&words_key(&line.text));
                    }
                    _ => headings.push((page.index, size, words_key(&line.text))),
                }
                previous = Some(line);
            }
        }
        let mut ends = vec![u32::MAX; headings.len()];
        let mut next_of_size: HashMap<i32, usize> = HashMap::new();
        for (at, (_, size, words)) in headings.iter().enumerate().rev() {
            if let Some(&next) = next_of_size.get(size) {
                ends[at] = if headings[next].2 == *words { ends[next] } else { headings[next].0 };
            }
            next_of_size.insert(*size, at);
        }
        let mut sections: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
        for ((on, _, words), end) in headings.into_iter().zip(ends) {
            sections.entry(words).or_default().push((on, end));
        }
        Self { sections }
    }

    /// No heading of the same size comes between the heading with these words and the page, or the section starts on the page (or
    /// the next one) even when another follows on it.
    fn is_current(&self, words: &str, page: u32) -> bool {
        let Some(sections) = self.sections.get(words) else { return false };
        let started = sections.partition_point(|(on, _)| *on <= page + 1);
        sections[..started].iter().rev().take(MAX_SECTIONS_LOOKED_AT).any(|(on, end)| *end > page || *on >= page)
    }
}

/// The page's number stands alone somewhere at its edge.
fn has_bare_number(page: &Page, label: Option<&str>) -> bool {
    let is_label = |text: &str| label.is_some_and(|label| text.eq_ignore_ascii_case(label));
    page.lines.iter().any(|line| band_of(line, page.height).is_some() && is_label(line.text.trim()))
}

/// The texts seen at the edges of enough pages.
struct Proof {
    same_words: HashSet<BandKey>,
    /// Texts with their page number as `#`.
    same_but_number: HashSet<BandKey>,
    /// Where running headers stand on enough pages: their band and baseline. Also those of a text seen once, with the page's number.
    places: HashSet<(Band, i32)>,
    /// A section name repeated small at a header's place is its header.
    headings: SectionHeadings,
}

impl Proof {
    fn of(pages: &[Page], labels: &[Option<String>], body: &BodyType) -> Self {
        let text_pages = pages.iter().filter(|page| !page.lines.is_empty()).count();
        let words = |line: &Line, band: Band, _: Option<&str>| vec![BandKey::new(band, without_roman_number(&line.text), line)];
        let numbered = |line: &Line, band: Band, label: Option<&str>| {
            if body.is_heading_like(line) { Vec::new() } else { numbered_keys(line, band, label) }
        };
        let (same_words, same_but_number) = (repeated(pages, labels, text_pages, words), repeated(pages, labels, text_pages, numbered));
        let mut pages_at: HashMap<(Band, i32), usize> = HashMap::new();
        for (page, label) in pages.iter().zip(labels) {
            let has_bare_number = has_bare_number(page, label.as_deref());
            let is_proven = |line: &Line, band: Band| {
                let counts_along = !has_bare_number && !body.is_heading_like(line) && carries_label(&line.text, label.as_deref());
                counts_along || same_words.contains(&BandKey::new(band, without_roman_number(&line.text), line))
            };
            let places: HashSet<(Band, i32)> = page
                .lines
                .iter()
                .filter_map(|line| band_of(line, page.height).map(|band| (line, band)))
                .filter(|(line, band)| is_proven(line, *band))
                .map(|(line, band)| (band, line.baseline.round() as i32))
                .collect();
            for place in places {
                *pages_at.entry(place).or_default() += 1;
            }
        }
        let places = pages_at.into_iter().filter(|(_, count)| *count >= MIN_REPEATED_PAGES).map(|(place, _)| place).collect();
        Self { same_words, same_but_number, places, headings: SectionHeadings::of(pages, body) }
    }

    /// At a running header's place (give or take a point), smaller than the headings, and naming the section of its page.
    fn is_section_name(&self, line: &Line, band: Band) -> bool {
        let baseline = line.baseline.round() as i32;
        let in_place = (baseline - 1..=baseline + 1).any(|near| self.places.contains(&(band, near)));
        in_place && self.headings.is_current(&words_key(&line.text), line.page)
    }

    fn is_running_header(&self, line: &Line, band: Band, label: Option<&str>, has_bare_number: bool, body: &BodyType) -> bool {
        if self.same_words.contains(&BandKey::new(band, without_roman_number(&line.text), line)) {
            return !is_sentence(&line.text);
        }
        if body.is_heading_like(line) {
            return false;
        }
        if self.is_section_name(line, band) {
            return true;
        }
        // Beside the page's own number, another one that counts along is the number of a lesson or a day.
        if has_bare_number && line.text.contains(char::is_alphabetic) {
            return false;
        }
        // The header of a short chapter is seen on few pages, but it stands where the others do.
        let in_place = || self.places.contains(&(band, line.baseline.round() as i32)) && carries_label(&line.text, label);
        numbered_keys(line, band, label).iter().any(|key| self.same_but_number.contains(key)) || in_place()
    }
}

/// The keys seen on enough pages of the book, or page after page: the header of one chapter of many (or every other page, when
/// left and right pages have their own).
fn repeated(pages: &[Page], labels: &[Option<String>], text_pages: usize, keys_of: impl Fn(&Line, Band, Option<&str>) -> Vec<BandKey>) -> HashSet<BandKey> {
    // In a two-page document, a header on both pages is all the proof there can be.
    let threshold = MIN_REPEATED_PAGES.min(text_pages.max(2)).max((text_pages as f32 * REPEATED_SHARE).ceil() as usize);
    let mut seen: HashMap<BandKey, Seen> = HashMap::new();
    for (page, label) in pages.iter().zip(labels) {
        let in_bands = page.lines.iter().filter_map(|line| band_of(line, page.height).map(|band| (line, band)));
        let keys: HashSet<BandKey> = in_bands.flat_map(|(line, band)| keys_of(line, band, label.as_deref())).collect();
        for key in keys {
            let seen = seen.entry(key).or_default();
            seen.in_a_row = if seen.pages > 0 && page.index.saturating_sub(seen.last) <= MAX_HEADER_STEP { seen.in_a_row + 1 } else { 1 };
            seen.longest_row = seen.longest_row.max(seen.in_a_row);
            seen.pages += 1;
            seen.last = page.index;
        }
    }
    seen.into_iter().filter(|(_, seen)| seen.pages >= threshold || seen.longest_row >= MIN_REPEATED_PAGES).map(|(key, _)| key).collect()
}

#[derive(Default)]
struct Seen {
    pages: usize,
    last: u32,
    in_a_row: usize,
    longest_row: usize,
}

fn carries_label(text: &str, label: Option<&str>) -> bool {
    let Some(label) = label else { return false };
    edge_tokens(text).is_some_and(|(first, last)| first.eq_ignore_ascii_case(label) || last.eq_ignore_ascii_case(label))
}

/// Front matter counts in small roman numbers, which the labels of a PDF without its own page labels don't know.
fn without_roman_number(text: &str) -> &str {
    let is_roman = |word: &str| !word.is_empty() && word.bytes().all(|letter| b"ivxlc".contains(&letter));
    let text = text.trim();
    match (text.split_once(' '), text.rsplit_once(' ')) {
        (Some((first, rest)), _) if is_roman(first) => rest.trim(),
        (_, Some((rest, last))) if is_roman(last) => rest.trim(),
        _ => text,
    }
}

/// The line with its page number as `#`, once for each place the page's label has in it.
fn numbered_keys(line: &Line, band: Band, label: Option<&str>) -> Vec<BandKey> {
    let text = line.text.as_str();
    // `3-7`: the number of a page within its chapter.
    if !text.contains(char::is_alphabetic) {
        return vec![BandKey::new(band, &DIGITS.replace_all(text, PAGE_MARK), line)];
    }
    let is_label = |word: &str| label.is_some_and(|label| word.eq_ignore_ascii_case(label));
    let places = words_of(text).filter(|(_, word)| is_label(word)).take(MAX_LABEL_PLACES);
    let key = |(at, word): (usize, &str)| BandKey::new(band, &number_last(&format!("{}{PAGE_MARK}{}", &text[..at], &text[at + word.len()..])), line);
    places.map(key).collect()
}

/// Left pages have their number before the header's words, right pages after them: `# The River` and `The River #` are one header.
fn number_last(text: &str) -> String {
    match text.trim().strip_prefix(PAGE_MARK) {
        Some(words) if words.starts_with(char::is_whitespace) && words.contains(char::is_alphabetic) => format!("{} {PAGE_MARK}", words.trim()),
        _ => text.to_string(),
    }
}

/// The words and numbers of a text with the byte each starts at.
pub(super) fn words_of(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
}

/// The words of a text, lowercase, without what stands between them.
/// The parts of a running header between its separators (`Chapter 4 ■ Harbour Lamps`), without page numbers.
fn header_parts(text: &str) -> Vec<String> {
    let is_number = |word: &&str| PAGE_NUMBER_ONLY.is_match(&word.to_lowercase());
    text.split(['■', '|', '•'])
        .map(|part| words_key(&part.split_whitespace().filter(|word| !is_number(word)).collect::<Vec<_>>().join(" ")))
        .filter(|part| !part.is_empty())
        .collect()
}

fn words_key(text: &str) -> String {
    words_of(text).map(|(_, word)| word.to_lowercase()).collect::<Vec<_>>().join(" ")
}

/// Digits become `#`, so two texts that differ only in their numbers compare equal.
pub(super) fn band_key(text: &str) -> String {
    DIGITS.replace_all(&text.to_lowercase(), PAGE_MARK).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A refrain at the top of several pages is text: headers aren't whole sentences.
fn is_sentence(text: &str) -> bool {
    let text = text.trim();
    text.split_whitespace().count() >= MIN_SENTENCE_WORDS && text.ends_with(['.', '?', '!']) && !text.ends_with("..")
}

/// The numbers at the edges of each page that may be its page number: in a text that looks the same (digits aside) at the
/// edge of another page, and isn't set like a heading.
pub fn edge_numbers(pages: &[Page]) -> Vec<HashSet<u32>> {
    let Some(body) = BodyType::of(pages) else { return vec![HashSet::new(); pages.len()] };
    let shape = |line: &Line, band: Band| BandKey::new(band, &number_last(&DIGITS.replace_all(&line.text, PAGE_MARK)), line);
    let in_bands = |page: &Page| {
        let lines = page.lines.iter().filter_map(|line| band_of(line, page.height).map(|band| (line.clone(), band)));
        lines.filter(|(line, _)| !line.text.contains(char::is_alphabetic) || !body.is_heading_like(line)).collect::<Vec<_>>()
    };
    let lines: Vec<Vec<(Line, Band)>> = pages.iter().map(in_bands).collect();
    let mut pages_with: HashMap<BandKey, usize> = HashMap::new();
    for page in &lines {
        for key in page.iter().map(|(line, band)| shape(line, *band)).collect::<HashSet<_>>() {
            *pages_with.entry(key).or_default() += 1;
        }
    }
    let numbers = |page: &Vec<(Line, Band)>| {
        let repeated = page.iter().filter(|(line, band)| pages_with[&shape(line, *band)] >= MIN_SHAPE_PAGES);
        repeated.flat_map(|(line, _)| words_of(&line.text).filter_map(|(_, word)| word.parse().ok()).collect::<Vec<u32>>()).collect()
    };
    lines.iter().map(numbers).collect()
}

/// A bare number below all other text of its page is its page number, even when it stands closer to the text than the bottom
/// band, if such numbers count along with the pages.
pub fn mark_loose_page_numbers(pages: &mut [Page]) {
    let mut pages_per_offset: HashMap<i64, usize> = HashMap::new();
    for (_, offset) in pages.iter().filter_map(lowest_number) {
        *pages_per_offset.entry(offset).or_default() += 1;
    }
    for page in pages {
        if let Some((index, offset)) = lowest_number(page)
            && pages_per_offset.get(&offset).is_some_and(|count| *count >= MIN_REPEATED_PAGES)
        {
            page.lines[index].role = LineRole::PageNumber;
        }
    }
}

/// The page's lowest line when it is a bare number: its place in `lines`, and the page index minus the number.
fn lowest_number(page: &Page) -> Option<(usize, i64)> {
    let content = page.lines.iter().enumerate().filter(|(_, line)| line.is_content());
    let (index, line) = content.min_by(|(_, a), (_, b)| a.baseline.total_cmp(&b.baseline))?;
    let number: u16 = line.text.trim().parse().ok()?;
    Some((index, i64::from(page.index) - i64::from(number)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;
    use crate::cleaning::page_labels::resolve_labels;
    use crate::pdf::TextRun;

    #[test]
    fn edge_tokens_split_on_bars_and_spaces() {
        assert_eq!(edge_tokens("12 | Chapter 2: The Lantern Pattern"), Some(("12", "Pattern")));
        assert_eq!(edge_tokens("Changing Lamps with Lanterns | 13"), Some(("Changing", "13")));
        assert_eq!(edge_tokens("1: Lighthouse primer 4"), Some(("1:", "4")));
        assert_eq!(edge_tokens("vii"), Some(("vii", "vii")));
    }

    #[test]
    fn labels_must_sit_at_an_edge() {
        assert!(carries_label("1: Lighthouse primer 4", Some("4")));
        assert!(!carries_label("1https://www.cncf.io", Some("1")));
        assert!(!carries_label("Chapter 4 ends here", Some("4")));
        assert!(!carries_label("Anything 4", None));
    }

    /// Pages with eight lines of text under one line at the top, and a footer when `numbered`.
    fn roles_of_first_lines(tops: &[(&str, f32, &str)], numbered: bool) -> Vec<LineRole> {
        let page = |(index, (text, size, font)): (u32, &(&str, f32, &str))| {
            let mut runs = vec![run(text, 54.0, 740.0, *size, font)];
            runs.extend((0..8).map(|row| run("the keeper carries the lamp to the river", 54.0, 700.0 - row as f32 * 14.0, 10.0, "Body")));
            runs.extend(numbered.then(|| run(&index.to_string(), 300.0, 30.0, 10.0, "Body")));
            let lines = lines_of(&runs);
            Page {
                index,
                width: 612.0,
                height: 792.0,
                quarter_turns: 0,
                embedded_label: None,
                lines,
                areas: Vec::new(),
                slanted: Vec::new(),
                role: PageRole::Body,
            }
        };
        let mut pages: Vec<Page> = (1..).zip(tops).map(page).collect();
        let labels = resolve_labels(&pages);
        mark_running_headers(&mut pages, &labels);
        pages.iter().map(|page| page.lines[0].role).collect()
    }

    #[test]
    fn headings_that_differ_only_in_their_number_stay() {
        let lessons = ["Lesson 1", "Lesson 2", "Lesson 3", "Lesson 4"];
        for numbered in [true, false] {
            assert_eq!(roles_of_first_lines(&lessons.map(|text| (text, 16.0, "Body")), numbered), [LineRole::Content; 4]);
            assert_eq!(roles_of_first_lines(&lessons.map(|text| (text, 10.0, "Body,Bold")), numbered), [LineRole::Content; 4]);
        }
        assert_eq!(roles_of_first_lines(&lessons.map(|text| (text, 10.0, "Body")), true), [LineRole::Content; 4], "the page has a number of its own");
        let days = ["4 May 1931", "5 May 1931", "9 May 1931", "2 June 1931"];
        assert_eq!(roles_of_first_lines(&days.map(|text| (text, 10.0, "Body")), false), [LineRole::Content; 4]);
    }

    #[test]
    fn a_line_that_names_its_page_thousands_of_times_costs_a_few_copies() {
        let line = &lines_of(&[run(&format!("lamp {}", "7 ".repeat(50_000)), 54.0, 740.0, 9.0, "Body")])[0];
        assert_eq!(numbered_keys(line, Band::Top, Some("7")).len(), MAX_LABEL_PLACES);
        let twice = &lines_of(&[run("7 | The River | 7", 54.0, 740.0, 9.0, "Body")])[0];
        assert_eq!(numbered_keys(twice, Band::Top, Some("7")).len(), 2);
    }

    #[test]
    fn headers_that_repeat_or_count_the_pages_go() {
        let header = [LineRole::RunningHeader; 4];
        assert_eq!(roles_of_first_lines(&["The River Book"; 4].map(|text| (text, 9.0, "Body")), true), header);
        assert_eq!(roles_of_first_lines(&["The River 1", "The River 2", "The River 3", "The River 4"].map(|text| (text, 9.0, "Body")), false), header);
        assert_eq!(roles_of_first_lines(&["Page 1 of 4", "Page 2 of 4", "Page 3 of 4", "Page 4 of 4"].map(|text| (text, 9.0, "Body")), false), header);
        let preface = ["iv Before the Lamp", "Before the Lamp v", "vi Before the Lamp", "Before the Lamp"].map(|text| (text, 9.0, "Body"));
        assert_eq!(roles_of_first_lines(&preface, false), header);
        let chapters = ["1: Lamps 1", "1: Lamps 2", "1: Lamps 3", "2: Boats 4"].map(|text| (text, 9.0, "Body"));
        assert_eq!(roles_of_first_lines(&chapters, false), header, "the last one is seen once, but stands where the others do");
    }

    /// A page of a word-processor book: "Chapter 1 Lamps" over its even pages, the section's name over its odd ones, a page
    /// number below, and `extra` runs on top of eight body lines.
    fn word_processor_page(index: u32, extra: &[TextRun]) -> Page {
        let header = if index.is_multiple_of(2) { run("Chapter 1 Lamps", 54.0, 750.0, 9.0, "Sans") } else { run("The River Gate", 300.0, 750.0, 9.0, "Sans") };
        let mut runs = vec![header, run(&(index + 10).to_string(), 300.0, 40.0, 9.0, "Sans,Bold")];
        runs.extend((0..8).map(|row| run("the keeper carries the lamp to the river", 54.0, 600.0 - row as f32 * 14.0, 10.0, "Body")));
        runs.extend(extra.iter().cloned());
        let lines = lines_of(&runs).into_iter().map(|line| Line { page: index, ..line }).collect();
        Page { index, width: 612.0, height: 792.0, quarter_turns: 0, embedded_label: None, lines, areas: Vec::new(), slanted: Vec::new(), role: PageRole::Body }
    }

    fn roles_of(pages: &mut [Page], text: &str) -> Vec<LineRole> {
        let labels = resolve_labels(pages);
        mark_running_headers(pages, &labels);
        pages.iter().flat_map(|page| page.lines.iter().filter(|line| line.text == text).map(|line| line.role)).collect()
    }

    #[test]
    fn the_name_of_the_section_over_its_pages_goes_even_where_it_never_repeats() {
        let heading = run("The River Gate", 54.0, 700.0, 18.0, "Sans");
        let mut pages: Vec<Page> = (0..6).map(|index| word_processor_page(index, if index == 2 { std::slice::from_ref(&heading) } else { &[] })).collect();
        let roles = roles_of(&mut pages, "The River Gate");
        assert_eq!(roles.iter().filter(|role| **role == LineRole::RunningHeader).count(), 3, "pages 1, 3 and 5: {roles:?}");
        assert_eq!(roles.iter().filter(|role| **role == LineRole::Content).count(), 1, "the heading itself stays");
    }

    #[test]
    fn a_running_header_set_down_in_the_page_goes_also_where_it_names_no_heading_and_a_word_is_in_italics() {
        let displaced = [run("Chapter 7", 200.0, 300.0, 9.0, "Sans"), run("Lamps", 246.0, 300.0, 9.0, "Sans,Italic")];
        let mut pages: Vec<Page> = (0..6).map(|index| word_processor_page(index, if index == 3 { &displaced } else { &[] })).collect();
        let roles = roles_of(&mut pages, "Chapter 7 Lamps");
        assert_eq!(roles, [LineRole::RunningHeader], "it repeats the headers of other pages");
    }

    #[test]
    fn a_section_that_starts_on_the_page_is_current_there_though_the_next_starts_on_it_too() {
        let sections = HashMap::from([("summary".to_string(), vec![(4, 7)]), ("essentials".to_string(), vec![(9, 9)]), ("lab".to_string(), vec![(9, 12)])]);
        let headings = SectionHeadings { sections };
        assert!(headings.is_current("essentials", 9));
        assert!(headings.is_current("essentials", 8), "it starts on the next page");
        assert!(!headings.is_current("summary", 9));
        assert!(!headings.is_current("essentials", 11));
    }

    #[test]
    fn a_running_head_set_down_in_the_page_goes_but_the_same_words_in_a_list_or_paragraph_stay() {
        let heading = run("The River Gate", 54.0, 700.0, 18.0, "Sans");
        let displaced = run("The River Gate", 400.0, 300.0, 9.0, "Sans");
        let mut pages: Vec<Page> = (0..6).map(|index| word_processor_page(index, if index == 2 { std::slice::from_ref(&heading) } else { &[] })).collect();
        pages[3] = word_processor_page(3, &[displaced]);
        let in_list = [run("The River Gate", 54.0, 400.0, 9.0, "Sans"), run("The Old Bridge", 54.0, 388.0, 9.0, "Sans")];
        pages[4] = word_processor_page(4, &in_list);
        pages[5] = word_processor_page(5, &[run("• The River Gate", 54.0, 300.0, 9.0, "Sans")]);
        let labels = resolve_labels(&pages);
        mark_running_headers(&mut pages, &labels);
        let role_at = |page: usize, baseline: f32| pages[page].lines.iter().find(|line| line.baseline == baseline).map(|line| line.role);
        assert_eq!(role_at(3, 300.0), Some(LineRole::RunningHeader));
        assert_eq!(role_at(4, 400.0), Some(LineRole::Content), "a line of a list");
        assert_eq!(role_at(5, 300.0), Some(LineRole::Content), "a bullet item");
    }

    /// Every line that names the section was compared with every line of its page, on every page of the book.
    #[test]
    fn a_page_that_names_its_section_on_many_lines_has_only_the_first_few_looked_at() {
        let heading = run("The River Gate", 54.0, 700.0, 18.0, "Sans");
        let names: Vec<TextRun> = (0..30).map(|row| run("The River Gate", 400.0, 680.0 - row as f32 * 20.0, 9.0, "Sans")).collect();
        let mut pages: Vec<Page> = (0..6).map(|index| word_processor_page(index, if index == 2 { std::slice::from_ref(&heading) } else { &[] })).collect();
        pages[4] = word_processor_page(4, &names);
        let labels = resolve_labels(&pages);
        mark_running_headers(&mut pages, &labels);
        let role_count = |role: LineRole| pages[4].lines.iter().filter(|line| line.text == "The River Gate" && line.role == role).count();
        assert_eq!((role_count(LineRole::RunningHeader), role_count(LineRole::Content)), (MAX_DISPLACED_NAMES, 30 - MAX_DISPLACED_NAMES));
    }

    #[test]
    fn a_line_of_text_that_starts_with_the_number_of_its_page_stays() {
        let tops = ["The lamp was lit", "Nobody came", "3 boats sailed out", "The night fell"].map(|text| (text, 10.0, "Body"));
        assert_eq!(roles_of_first_lines(&tops, true), [LineRole::Content; 4]);
    }
}
