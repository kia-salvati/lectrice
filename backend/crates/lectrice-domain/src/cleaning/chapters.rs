//! The chapters of a PDF that has no outline. Their titles can be drawn as pictures, with no text to find, but the running headers
//! name them on every other page (`Chapter 2 • The River`).

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::bands::{Band, band_of};
use super::lines::{Line, LineRole};
use super::page::Page;
use crate::pdf::OutlineItem;

/// The header must be seen on this many pages, or it may be a sentence about a chapter.
const MIN_HEADER_PAGES: usize = 2;
const MIN_CHAPTERS: usize = 2;
const CHAPTER_LEVEL: u8 = 1;

static CHAPTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\S{1,6}\s+)??(?<kind>(?i:chapter|appendix))\s+(?<number>\d{1,3}|[IVXLivxl]{1,7}|[A-Z])\b[\s\p{P}\p{S}]*(?<title>\p{L}.*)$")
        .expect("valid regex")
});

/// What the headers say about one chapter.
struct Chapter {
    name: String,
    titles: HashMap<String, usize>,
    /// Positions of the first and the last page with its header.
    first: usize,
    last: usize,
}

/// One item per chapter, in page order, with the page its opening starts on. Empty when the headers don't name at least two.
pub fn chapters_in_headers(pages: &[Page], labels: &[Option<String>]) -> Vec<OutlineItem> {
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut has_header = vec![false; pages.len()];
    for (position, (page, label)) in pages.iter().zip(labels).enumerate() {
        let is_header =
            |line: &&Line| line.role == LineRole::RunningHeader && band_of(line, page.height) == Some(Band::Top) && line.text.contains(char::is_alphanumeric);
        let headers: Vec<&Line> = page.lines.iter().filter(is_header).collect();
        // A page with nothing but its number at the top is no opening either.
        let is_numbered = page.lines.iter().any(|line| line.role == LineRole::PageNumber && band_of(line, page.height) == Some(Band::Top));
        has_header[position] = is_numbered || !headers.is_empty();
        let Some(found) = headers.iter().find_map(|line| CHAPTER.captures(line.text.trim())) else { continue };
        let title = without_page_number(&found["title"], label.as_deref());
        let name = format!("{} {}", capitalized(&found["kind"]), found["number"].to_uppercase());
        match chapters.iter_mut().find(|chapter| chapter.name == name) {
            Some(chapter) => {
                *chapter.titles.entry(title).or_default() += 1;
                chapter.last = position;
            }
            None => chapters.push(Chapter { name, titles: HashMap::from([(title, 1)]), first: position, last: position }),
        }
    }
    chapters.retain(|chapter| chapter.titles.values().sum::<usize>() >= MIN_HEADER_PAGES);
    if chapters.len() < MIN_CHAPTERS {
        return Vec::new();
    }
    let mut after = 0;
    let mut items = Vec::with_capacity(chapters.len());
    for Chapter { name, titles, first, last } in chapters {
        let opening = opening_before(&has_header, after, first);
        after = last + 1;
        if let Some((title, _)) = titles.into_iter().max_by(|one, other| one.1.cmp(&other.1).then(other.0.cmp(&one.0))) {
            items.push(OutlineItem { title: format!("{name}: {title}"), level: CHAPTER_LEVEL, pdf_page: Some(pages[opening].index) });
        }
    }
    items
}

/// The first pages of a chapter have no header. Of the gaps in the headers between the chapter before and this one's first header,
/// the longest is its opening; an empty page at the end of a chapter is a shorter one. The front matter has gaps of its own, so the
/// first chapter takes the last gap.
fn opening_before(has_header: &[bool], after: usize, first: usize) -> usize {
    let mut gaps: Vec<(usize, usize)> = Vec::new();
    let open_pages = has_header.iter().enumerate().take(first).skip(after).filter(|(_, has_header)| !**has_header);
    for (position, _) in open_pages {
        match gaps.last_mut() {
            Some((start, length)) if *start + *length == position => *length += 1,
            _ => gaps.push((position, 1)),
        }
    }
    let opening = if after == 0 { gaps.last() } else { gaps.iter().rev().max_by_key(|(_, length)| *length) };
    opening.map_or(first, |(start, _)| *start)
}

fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters.flat_map(char::to_lowercase)).collect())
}

fn without_page_number(title: &str, label: Option<&str>) -> String {
    let title = title.trim();
    let cut = label.and_then(|label| title.strip_suffix(label)).filter(|rest| rest.ends_with(char::is_whitespace));
    cut.unwrap_or(title).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;

    fn page(index: u32, header: Option<&str>) -> Page {
        let header_run = header.map(|text| run(text, 54.0, 750.0, 8.0, "Body"));
        let mut lines = lines_of(&header_run.into_iter().chain([run("Text", 54.0, 500.0, 10.0, "Body")]).collect::<Vec<_>>());
        if header.is_some() {
            lines[0].role = LineRole::RunningHeader;
        }
        Page { index, width: 612.0, height: 792.0, quarter_turns: 0, embedded_label: None, lines, areas: Vec::new(), slanted: Vec::new(), role: PageRole::Body }
    }

    #[test]
    fn headers_name_the_chapters_and_their_openings_have_none() {
        let mill = Some("4 Chapter 1 • The Mill");
        let river = Some("Chapter 2 • The River");
        let headers = [None, None, mill, Some("The Wheel 5"), mill, Some("Questions 6"), None, None, Some("The Bank 9"), river, None, river];
        let pages: Vec<Page> = (1..).zip(headers).map(|(index, header)| page(index, header)).collect();
        let items = chapters_in_headers(&pages, &vec![None; pages.len()]);
        let found: Vec<(&str, Option<u32>)> = items.iter().map(|item| (item.title.as_str(), item.pdf_page)).collect();
        assert_eq!(found, [("Chapter 1: The Mill", Some(1)), ("Chapter 2: The River", Some(7))]);
        assert!(chapters_in_headers(&pages[..5], &vec![None; 5]).is_empty(), "one chapter alone proves nothing");
    }
}
