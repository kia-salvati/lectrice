//! Rule 8a: footnote bodies. Small, non-code lines at the bottom of a page, below every body line,
//! the first of which starts with a number (`1. And then…`, `1 A lamp…`, `1https://…`) that the text before has raised as a mark.
//! Notes set hardly smaller than the text need the mark on their own page, or a short rule over them.
//! `1) …`, `a. …` and `(a) …` are how a list looks too: each of them needs its mark raised in the text, a letter on this page or the
//! one before. So does a raised letter without a sign after it, which could be anything small.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::footnote_places::raised;
use super::line_kinds::{ends_sentence, starts_lowercase};
use super::lines::{Line, LineRole};
use super::page::Page;
use super::profile::Profile;
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic};

/// Footnotes are at most this share of the body size (book A 0.85, book E 0.80, book B 0.76)…
const MAX_FOOTNOTE_SIZE_RATIO: f32 = 0.88;
/// …and not tiny decorations.
const MIN_FOOTNOTE_SIZE_RATIO: f32 = 0.5;
/// Notes a little smaller than the text (10 points under 11) are told by a mark raised on the same page.
const MAX_MARKED_NOTE_SIZE_RATIO: f32 = 0.97;
/// Notes under a rule may be as large as the text.
const MAX_RULED_NOTE_SIZE_RATIO: f32 = 1.02;
/// The rule over the notes is thin, and at least this long but at most this share of the page's text wide.
const MAX_RULE_HEIGHT: f32 = 1.5;
const MIN_RULE_WIDTH: f32 = 30.0;
const MAX_RULE_SHARE: f32 = 0.6;
/// Each is compared with the lines of the page: a page with more is no page with notes.
const MAX_RULES_PER_PAGE: usize = 200;
/// The first note starts at most this many sizes under the rule, about where the rule does.
const MAX_RULE_GAP_RATIO: f32 = 2.5;

const SAME_SIZE_TOLERANCE_RATIO: f32 = 0.05;

/// A raised letter is a mark after a word of at least so many letters: after a shorter one it can be a power (`xᵃ`).
const MIN_LETTERS_BEFORE_MARK: usize = 3;

static FOOTNOTE_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(\d{1,3})(\.\s+|\s+)?|[*†‡§¶]+\s*)[\p{L}“\x22(]").expect("valid regex"));
/// A note that starts like the item of a list.
static ITEM_LIKE_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\((\d{1,3}|[a-z]|[ivx]{2,5})\)\s*|(\d{1,3})\)\s*|([a-z]|[ivx]{2,5})[.)]\s+)[\p{L}\d“\x22(]").expect("valid regex"));
static FOOTNOTE_MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(\((?:\d{1,3}|[a-z]|[ivx]{2,5})\)|\d{1,3}[.)]?|[ivx]{1,5}\b[.)]?|[a-z][.)]|[*†‡§¶]+)\s*").expect("valid regex"));

/// What a note starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NoteStart {
    /// `*`, `†`: a list has no such items.
    Sign,
    Number(String),
    /// `1)`, `a.`, `(a)`: maybe an item of a list. Or a raised letter.
    ItemLike(String),
}

impl NoteStart {
    fn mark(&self) -> &str {
        match self {
            Self::Sign => "",
            Self::Number(mark) | Self::ItemLike(mark) => mark,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Footnote {
    /// The page it starts on.
    pub page: u32,
    /// Its number or letter; empty for a sign and for notes without a mark.
    pub mark: String,
    pub lines: Vec<Line>,
}

/// The thin rules of each page that are long enough to stand over its notes.
pub fn note_rules(graphics: &[PageGraphic]) -> HashMap<u32, Vec<BoundingBox>> {
    let is_rule =
        |graphic: &&PageGraphic| graphic.kind == GraphicKind::Straight && graphic.bbox.height() <= MAX_RULE_HEIGHT && graphic.bbox.width() >= MIN_RULE_WIDTH;
    graphics.iter().filter(is_rule).fold(HashMap::new(), |mut rules, graphic| {
        let on_page = rules.entry(graphic.pdf_page).or_insert_with(Vec::new);
        if on_page.len() < MAX_RULES_PER_PAGE {
            on_page.push(graphic.bbox);
        }
        rules
    })
}

/// Goes through the pages in order, because a footnote can go on at the foot of the next page, and a list of notes at its top.
#[derive(Debug, Default)]
pub struct FootnoteReader {
    /// [`note_rules`] of the document.
    rules: HashMap<u32, Vec<BoundingBox>>,
    found: Vec<Footnote>,
    /// The numbers and letters raised in the text so far that no footnote has answered, with the last page each was raised on.
    awaited: HashMap<String, u32>,
    /// The last page read ended in the middle of the last footnote.
    is_open: bool,
}

impl FootnoteReader {
    pub fn new(rules: HashMap<u32, Vec<BoundingBox>>) -> Self {
        Self { rules, ..Self::default() }
    }

    /// Marks the footnote lines of `page` as `Footnote` and keeps them, top to bottom.
    pub fn read(&mut self, page: &mut Page, profile: &Profile) {
        self.awaited.extend(page.content_lines().flat_map(raised_in_text).map(|mark| (mark, page.index)));
        let at_the_foot = self.lines_at_the_foot(page, profile);
        let at_the_top = self.lines_at_the_top(page, profile, &at_the_foot);
        for index in at_the_top.into_iter().chain(at_the_foot) {
            let line = &mut page.lines[index];
            line.role = LineRole::Footnote;
            match note_start(line) {
                Some(start) => {
                    self.awaited.remove(start.mark());
                    self.found.push(Footnote { page: page.index, mark: start.mark().to_string(), lines: vec![line.clone()] });
                }
                // The first line starts a footnote or goes on with the open one, so there is always one to join.
                None => self.found.last_mut().into_iter().for_each(|footnote| footnote.lines.push(line.clone())),
            }
        }
        let ends_here = |footnote: &&Footnote| footnote.lines.last().is_some_and(|line| line.page == page.index && !ends_sentence(&line.text));
        self.is_open = self.found.last().filter(ends_here).is_some();
    }

    /// By the page each one starts on.
    pub fn into_footnotes(self) -> HashMap<u32, Vec<Footnote>> {
        self.found.into_iter().fold(HashMap::new(), |mut pages, footnote| {
            pages.entry(footnote.page).or_insert_with(Vec::new).push(footnote);
            pages
        })
    }

    fn lines_at_the_foot(&self, page: &Page, profile: &Profile) -> Vec<usize> {
        let bottom_up = content_from(page, |one, other| one.total_cmp(&other));
        let zone_length = bottom_up.iter().take_while(|&&index| is_footnote_sized(&page.lines[index], profile)).count();
        if zone_length == bottom_up.len() {
            return Vec::new();
        }
        let zone = &bottom_up[..zone_length];
        let own = self.length_of_notes(page, zone);
        if own == 0 {
            let large = self.large_notes_at_the_foot(page, profile, &bottom_up);
            if !large.is_empty() {
                return large;
            }
        }
        let open = self.found.last().filter(|_| self.is_open);
        let continued = zone[own..].iter().take_while(|&&index| open.is_some_and(|open| is_same_size(open, &page.lines[index]))).count();
        let goes_on = continued > 0 && starts_lowercase(&page.lines[zone[own + continued - 1]].text);
        zone[..if goes_on { own + continued } else { own }].iter().rev().copied().collect()
    }

    /// How many of the `zone`'s lines, from the bottom, are notes: up to the highest one that answers a mark of the text. One that
    /// starts like an item does so only when all of them under it do too: else they are the items of a list.
    fn length_of_notes(&self, page: &Page, zone: &[usize]) -> usize {
        let is_raised = |mark: &str| self.awaited.get(mark).is_some_and(|raised_on| !is_letter(mark) || raised_on + 1 >= page.index);
        let mut items_are_raised = true;
        let mut answers = |line: &Line| match note_start(line) {
            Some(NoteStart::ItemLike(mark)) => {
                items_are_raised &= is_raised(&mark);
                items_are_raised
            }
            Some(NoteStart::Number(mark)) => is_raised(&mark),
            Some(NoteStart::Sign) => true,
            None => false,
        };
        zone.iter().enumerate().filter(|(_, index)| answers(&page.lines[**index])).last().map_or(0, |(above, _)| above + 1)
    }

    /// Notes about as large as the text: all the lines under a short rule, or the last lines when they are at least a little smaller
    /// than the text. The first one starts with a number raised on this page (or, under a rule, with a sign).
    fn large_notes_at_the_foot(&self, page: &Page, profile: &Profile, bottom_up: &[usize]) -> Vec<usize> {
        let line = |index: usize| &page.lines[index];
        let up_to =
            |ratio: f32| move |&&index: &&usize| (MIN_FOOTNOTE_SIZE_RATIO..=ratio).contains(&profile.ratio(line(index).size)) && !line(index).style.monospace;
        let mut marked: HashSet<String> = page.content_lines().flat_map(raised_marks).collect();
        let is_small = |index: &&usize| up_to(MAX_RULED_NOTE_SIZE_RATIO)(index);
        // Over a note of this page can stand one whose mark is at the end of the page before.
        if bottom_up.iter().take_while(is_small).filter_map(|&index| note_start(line(index))).any(|start| marked.contains(start.mark())) {
            marked.extend(self.awaited.iter().filter(|(_, raised_on)| **raised_on + 1 == page.index).map(|(mark, _)| mark.clone()));
        }
        let is_marked = |start: &NoteStart| marked.contains(start.mark());
        // The items of a list start like some notes, but no mark of the text names all of them.
        let are_notes = |lines: &[usize]| {
            let is_item_like = |start: &NoteStart| matches!(start, NoteStart::ItemLike(_));
            let starts = || lines.iter().filter_map(|&index| note_start(line(index)));
            !starts().next_back().is_some_and(|first| is_item_like(&first)) || starts().filter(is_item_like).all(|start| is_marked(&start))
        };
        let (left, right) =
            bottom_up.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), &index| (left.min(line(index).left), right.max(line(index).right)));
        let ruled = self.rules.get(&page.index).into_iter().flatten().filter(|rule| rule.width() <= (right - left) * MAX_RULE_SHARE).find_map(|rule| {
            let under = bottom_up.iter().take_while(|&&index| line(index).baseline < rule.bottom).count();
            let first = line(*bottom_up[..under].last()?);
            let is_under_rule = rule.bottom - first.baseline <= first.size * MAX_RULE_GAP_RATIO && (first.left - rule.left).abs() <= first.size;
            let starts = note_start(first).is_some_and(|start| start == NoteStart::Sign || is_marked(&start));
            (is_under_rule && starts && are_notes(&bottom_up[..under]) && bottom_up[..under].iter().all(|index| up_to(MAX_RULED_NOTE_SIZE_RATIO)(&index)))
                .then_some(under)
        });
        let count = ruled.or_else(|| {
            let small = bottom_up.iter().take_while(up_to(MAX_MARKED_NOTE_SIZE_RATIO)).count();
            let first = bottom_up[..small].iter().rposition(|&index| note_start(line(index)).is_some_and(|start| is_marked(&start)))?;
            Some(first + 1).filter(|count| are_notes(&bottom_up[..*count]))
        });
        let count = count.filter(|count| *count < bottom_up.len()).unwrap_or_default();
        bottom_up[..count].iter().rev().copied().collect()
    }

    /// A list of notes that takes the whole page, or goes on at its top. It looks like any small list, so the text before it must
    /// have a raised mark with the number it starts with.
    fn lines_at_the_top(&self, page: &Page, profile: &Profile, at_the_foot: &[usize]) -> Vec<usize> {
        let top_down = content_from(page, |one, other| other.total_cmp(&one));
        let first = top_down.first().and_then(|&index| note_start(&page.lines[index]));
        if !first.is_some_and(|start| matches!(&start, NoteStart::Number(mark) if self.awaited.contains_key(mark))) {
            return Vec::new();
        }
        let at_the_foot: HashSet<usize> = at_the_foot.iter().copied().collect();
        top_down.into_iter().take_while(|index| is_footnote_sized(&page.lines[*index], profile) && !at_the_foot.contains(index)).collect()
    }
}

/// The page's content lines by the height of their baselines.
fn content_from(page: &Page, order: impl Fn(f32, f32) -> Ordering) -> Vec<usize> {
    let mut lines: Vec<usize> = (0..page.lines.len()).filter(|&index| page.lines[index].is_content()).collect();
    lines.sort_by(|&one, &other| order(page.lines[one].baseline, page.lines[other].baseline));
    lines
}

/// The numbers and letters raised in a line.
fn raised_in_text(line: &Line) -> impl Iterator<Item = String> {
    raised_ranges(line).flat_map(|range| marks_at(line, range))
}

/// The raised ones that can only be marks: after a number they are its power (`10²`).
fn raised_marks(line: &Line) -> impl Iterator<Item = String> {
    let follows_a_number = |mark: &Range<usize>| line.text[..mark.start].trim_end().ends_with(|before: char| before.is_ascii_digit());
    raised_ranges(line).filter(move |mark| !follows_a_number(mark)).flat_map(|range| marks_at(line, range))
}

fn raised_ranges(line: &Line) -> impl Iterator<Item = Range<usize>> {
    line.superscripts.iter().filter(|mark| mark.start > 0).cloned()
}

fn marks_at(line: &Line, range: Range<usize>) -> impl Iterator<Item = String> {
    let before = line.text[..range.start].trim_end();
    let word = before.chars().rev().take_while(|character| character.is_alphabetic()).take(MIN_LETTERS_BEFORE_MARK).count();
    let after_word = word >= MIN_LETTERS_BEFORE_MARK || before.ends_with(|character: char| !character.is_alphanumeric());
    let marks = line.text[range].split([',', ' ']).map(|mark| mark.trim_matches(['(', ')', '[', ']']));
    let named = |mark: &str| number_mark(mark).or_else(|| (after_word && (is_letter(mark) || is_roman(mark))).then(|| mark.to_string()));
    marks.filter_map(named).collect::<Vec<_>>().into_iter()
}

/// `01` and `1` name one note.
fn number_mark(text: &str) -> Option<String> {
    text.parse().ok().map(|number: u32| number.to_string())
}

fn is_letter(mark: &str) -> bool {
    mark.len() == 1 && mark.bytes().all(|byte| byte.is_ascii_lowercase())
}

fn is_roman(mark: &str) -> bool {
    !mark.is_empty() && mark.bytes().all(|byte| b"ivx".contains(&byte))
}

/// Shows the letters that name a note of their page or the next one small, as they are printed: a letter that names none is a part of
/// its word.
pub fn raise_letters(page: &mut Page, notes: &HashMap<u32, Vec<Footnote>>) {
    let near = [page.index, page.index + 1].into_iter().filter_map(|index| notes.get(&index)).flatten();
    let letters: HashSet<&str> = near.map(|note| note.mark.as_str()).filter(|mark| is_letter(mark)).collect();
    if letters.is_empty() {
        return;
    }
    for line in page.lines.iter_mut().filter(|line| line.is_content() && !line.superscripts.is_empty()) {
        for index in 0..line.superscripts.len() {
            let range = line.superscripts[index].clone();
            let marks: Vec<String> = marks_at(line, range.clone()).collect();
            if range.start == 0 || marks.is_empty() || !marks.iter().all(|mark| letters.contains(mark.as_str())) {
                continue;
            }
            let shown = raised(&marks.join(","));
            line.text.replace_range(range.clone(), &shown);
            line.superscripts[index].end = range.start + shown.len();
            let moved = |place: usize| place - range.len() + shown.len();
            line.superscripts[index + 1..].iter_mut().for_each(|later| *later = moved(later.start)..moved(later.end));
        }
    }
}

/// How many bytes of a note's first line are its mark (`1. `, `3 `, `*`, a raised letter). A year is none.
pub fn mark_length(line: &Line) -> usize {
    let text = line.text.as_str();
    let printed = FOOTNOTE_MARK.find(text).map(|mark| mark.end()).filter(|end| !text[*end..].starts_with(|next: char| next.is_ascii_digit()));
    let raised = || raised_start(line).map(|letter| text.len() - text[letter.end..].trim_start().len());
    printed.or_else(raised).unwrap_or(0)
}

fn is_same_size(footnote: &Footnote, line: &Line) -> bool {
    footnote.lines.last().is_some_and(|last| (last.size - line.size).abs() <= last.size * SAME_SIZE_TOLERANCE_RATIO)
}

fn is_footnote_sized(line: &Line, profile: &Profile) -> bool {
    let ratio = profile.ratio(line.size);
    (MIN_FOOTNOTE_SIZE_RATIO..=MAX_FOOTNOTE_SIZE_RATIO).contains(&ratio) && !line.style.monospace
}

/// The letter or small roman number raised at the start of a line.
fn raised_start(line: &Line) -> Option<Range<usize>> {
    let is_mark = |range: &Range<usize>| range.start == 0 && (is_letter(&line.text[range.clone()]) || is_roman(&line.text[range.clone()]));
    line.superscripts.first().filter(|range| is_mark(range)).cloned()
}

fn note_start(line: &Line) -> Option<NoteStart> {
    if let Some(captures) = FOOTNOTE_START.captures(&line.text) {
        return Some(captures.get(1).and_then(|number| number_mark(number.as_str())).map_or(NoteStart::Sign, NoteStart::Number));
    }
    if let Some(captures) = ITEM_LIKE_START.captures(&line.text) {
        let mark = captures.iter().skip(1).flatten().next()?.as_str();
        return Some(NoteStart::ItemLike(number_mark(mark).unwrap_or_else(|| mark.to_string())));
    }
    raised_start(line).map(|letter| NoteStart::ItemLike(line.text[letter].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;
    use crate::pdf::TextRun;

    fn page(lines: Vec<Line>) -> Page {
        Page {
            index: 21,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            areas: Vec::new(),
            slanted: Vec::new(),
            lines,
            role: PageRole::Body,
        }
    }

    fn profile() -> Profile {
        let body = lines_of(&[run("body", 50.0, 700.0, 15.0, "Times"), run("body", 50.0, 683.0, 15.0, "Times")]);
        Profile::from_pages(&[&page(body)])
    }

    /// The footnotes of pages read one after the other.
    fn read(pages: &mut [Page]) -> Vec<Footnote> {
        let mut reader = FootnoteReader::default();
        pages.iter_mut().for_each(|page| reader.read(page, &profile()));
        reader.found
    }

    #[test]
    fn small_numbered_lines_below_the_body_are_footnotes_even_when_they_come_first() {
        let mut pages = [page(lines_of(&[
            run("1. Maps of this kind are older than most people", 51.0, 85.0, 12.75, "Times"),
            run("think.", 51.0, 70.0, 12.75, "Times"),
            run("Suppose a walker holds a paper map", 50.0, 700.0, 15.0, "Times"),
            run("1", 310.0, 706.0, 9.0, "Times"),
        ]))];
        let footnotes = read(&mut pages);
        assert_eq!((footnotes.len(), footnotes[0].mark.as_str(), footnotes[0].lines.len()), (1, "1", 2));
        assert_eq!(pages[0].lines.iter().filter(|line| line.role == LineRole::Footnote).count(), 2);
    }

    #[test]
    fn a_footnote_goes_on_at_the_bottom_of_the_next_page() {
        let next = || page(lines_of(&[run("Body text", 50.0, 700.0, 15.0, "Times"), run("goes on until the river.", 50.0, 90.0, 12.0, "Times")]));
        let open = page(lines_of(&[
            run("Body text", 50.0, 700.0, 15.0, "Times"),
            run("3", 120.0, 706.0, 9.0, "Times"),
            run("3 A note that", 50.0, 60.0, 12.0, "Times"),
        ]));
        let footnotes = read(&mut [open, Page { index: 22, ..next() }]);
        assert_eq!((footnotes.len(), footnotes[0].mark.as_str(), footnotes[0].lines.len()), (1, "3", 1), "its lines are on the same test page");
        assert!(read(&mut [next()]).is_empty());
    }

    #[test]
    fn small_text_at_the_foot_that_starts_with_a_number_no_mark_names_is_text() {
        let boxed = || page(lines_of(&[run("Body text", 50.0, 700.0, 15.0, "Times"), run("10 years ago the lamp was new.", 50.0, 90.0, 12.0, "Times")]));
        assert!(read(&mut [boxed()]).is_empty());
        let marked = page(lines_of(&[run("Body text", 50.0, 700.0, 15.0, "Times"), run("10", 120.0, 706.0, 9.0, "Times")]));
        assert_eq!(read(&mut [marked, Page { index: 25, ..boxed() }]).len(), 1, "a mark some pages before");
    }

    #[test]
    fn a_page_of_notes_needs_their_marks_in_the_text_before_it() {
        let notes = || page(lines_of(&[run("1. The lamp was new.", 50.0, 700.0, 12.0, "Times"), run("2. So was the boat.", 50.0, 680.0, 12.0, "Times")]));
        let text = |mark: &str| page(lines_of(&[run("He lit it", 50.0, 700.0, 15.0, "Times"), run(mark, 117.5, 706.0, 9.0, "Times")]));
        assert_eq!(read(&mut [text("1"), notes()]).len(), 2);
        assert!(read(&mut [text("7"), notes()]).is_empty());
    }

    #[test]
    fn small_lines_without_a_number_or_body_sized_numbered_lists_are_not_footnotes() {
        let caption_only = page(lines_of(&[run("Body text", 50.0, 700.0, 15.0, "Times"), run("Figure 1.2", 50.0, 90.0, 12.0, "Times")]));
        assert!(read(&mut [caption_only]).is_empty());
        let list = page(lines_of(&[run("Body text", 50.0, 700.0, 15.0, "Times"), run("1. Bright and near", 50.0, 90.0, 15.0, "Times")]));
        assert!(read(&mut [list]).is_empty());
    }

    #[test]
    fn the_mark_of_a_note_is_told_from_its_text() {
        let after_mark = |runs: &[TextRun]| {
            let line = lines_of(runs).remove(0);
            line.text[mark_length(&line)..].to_string()
        };
        let plain = |text: &str| after_mark(&[run(text, 50.0, 90.0, 10.0, "Times")]);
        assert_eq!([plain("1. The lamp"), plain("12Lamps"), plain("* Lamps"), plain("iv A lamp")], ["The lamp", "Lamps", "Lamps", "A lamp"]);
        assert_eq!([plain("in the hall"), plain("1931, the harvest"), plain("a lamp")], ["in the hall", "1931, the harvest", "a lamp"]);
        assert_eq!(after_mark(&[run("a", 50.0, 94.0, 6.0, "Times"), run("The lamp", 55.0, 90.0, 10.0, "Times")]), "The lamp");
    }
}
