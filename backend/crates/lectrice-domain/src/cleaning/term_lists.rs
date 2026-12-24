//! Text with its terms in a column of their own on the left: the key words of a textbook, the dates of a history, the titles of
//! a law beside its sections. It looks like a table of two columns without lines, but what stands on the right is running text,
//! and it is read as such: each term, then its text.
//!
//! Short remarks can stand at the right of the texts (the source of an entry, the initials of its writer): each is read after its text.
//!
//! A table of two columns says what they hold in a header, or has rules; its cells are no sentences.

use super::fonts::FontStyle;
use super::frames::Entry;
use super::line_kinds::{ends_sentence, starts_lowercase};
use super::reading_order::Fragment;
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, TextRun};

/// More text than this on a page is no page of a book.
const MAX_RUNS: usize = 3_000;
const MAX_GRAPHICS: usize = 2_000;
/// Terms start (or, set flush right, end) this close to each other, and so do the lines of their texts.
const SAME_EDGE: f32 = 3.0;
/// Text on one row stands on baselines this close, in sizes.
const SAME_ROW_RATIO: f32 = 0.35;
/// The white space between a term and its text, in sizes.
const MIN_GUTTER_RATIO: f32 = 0.9;
/// Two rows of a list are at most this many sizes apart (paragraphs of one text, the space between two entries).
const MAX_ROW_PITCH_RATIO: f32 = 4.0;
/// A term is at most so many words over so many lines.
const MAX_TERM_WORDS: usize = 5;
const MAX_TERM_LINES: usize = 4;
/// The text of a term is a sentence of at least this many words.
const MIN_TEXT_WORDS: usize = 5;
/// A remark has at most so many words, and is at most this share of the text wide.
const MAX_REMARK_WORDS: usize = 15;
const MAX_REMARK_SHARE: f32 = 0.5;
/// Two entries can be anything unless both wrap; more need this share of wrapped texts.
const MIN_ENTRIES: usize = 2;
const MIN_WRAPPED_SHARE: f32 = 0.5;
/// Shorter numbers are those of a list.
const MIN_DATE_DIGITS: usize = 3;
/// The number or letter of a list item with its dot or bracket.
const MAX_MARKER_CHARS: usize = 4;
const MAX_RULE_HEIGHT: f32 = 2.5;
const MIN_TABLE_RULES: usize = 2;

/// The lists of the page, top to bottom, each with its entries. `pieces`: the pieces of the runs from the top.
pub fn term_lists<'a>(runs: &[&'a TextRun], pieces: &[Fragment], graphics: &[&PageGraphic]) -> Vec<Vec<Entry<'a>>> {
    if runs.len() > MAX_RUNS {
        return Vec::new();
    }
    let is_one_row = |one: &Fragment, other: &Fragment| (one.baseline - other.baseline).abs() <= one.size.max(other.size) * SAME_ROW_RATIO;
    // Smaller type can stand a little higher in its row.
    let from_the_left = |row: &[Fragment]| {
        let mut row = row.to_vec();
        row.sort_by(|one, other| one.left.total_cmp(&other.left));
        row
    };
    let rows: Vec<Vec<Fragment>> = pieces.chunk_by(is_one_row).map(from_the_left).collect();
    let mut lists = Vec::new();
    let mut start = 0;
    while start < rows.len() {
        let list = TermList::starting_at(&rows[start..], runs);
        // At least the row it started at, so that the search always goes on.
        let length = list.as_ref().map_or(1, |list| list.rows.max(1));
        let has_header = |list: &TermList| start.checked_sub(1).is_some_and(|above| list.has_header(&rows[above], &rows[start], runs));
        lists.extend(list.filter(|list| list.reads_as_text() && !list.has_rules(graphics) && !has_header(list)).map(|list| list.into_entries(runs)));
        start += length;
    }
    lists
}

/// A term and the lines of its text.
struct Item {
    term: Vec<String>,
    font: String,
    term_box: BoundingBox,
    lines: Vec<String>,
    remark_words: usize,
    remark_box: Option<BoundingBox>,
    area: BoundingBox,
    /// Indexes into the page's runs: those of the term and its lines.
    runs: Vec<usize>,
}

struct TermList {
    items: Vec<Item>,
    /// How many rows of the page it takes.
    rows: usize,
    text_left: f32,
    /// Where the longest line of its texts ends.
    text_right: f32,
    has_code: bool,
}

impl TermList {
    /// The list whose first term is in the first of `rows`; it ends at the first row that is no part of it.
    fn starting_at(rows: &[Vec<Fragment>], runs: &[&TextRun]) -> Option<Self> {
        let ([term, text] | [term, text, _]) = &rows.first()?[..] else { return None };
        let near = |one: f32, other: f32| (one - other).abs() <= SAME_EDGE;
        let is_term = |piece: &Fragment| near(piece.left, term.left) || near(piece.right, term.right);
        if text.left - term.right < text.size * MIN_GUTTER_RATIO {
            return None;
        }
        let mut list = Self { items: Vec::new(), rows: 0, text_left: text.left, text_right: f32::NEG_INFINITY, has_code: false };
        for (index, row) in rows.iter().enumerate() {
            let pitch = index.checked_sub(1).map_or(0.0, |above| rows[above][0].baseline - row[0].baseline);
            if pitch > row[0].size.max(text.size) * MAX_ROW_PITCH_RATIO {
                break;
            }
            let (texts, remark) = list.split_remark(row, runs);
            match texts {
                [] => {}
                [one] if one.left >= text.left - SAME_EDGE => list.add_line(one, runs),
                [one] if is_term(one) && one.right < text.left && list.term_goes_on(one, runs) => list.add_to_term(one, runs),
                [one, other] if is_term(one) && near(other.left, text.left) => {
                    if list.term_goes_on(one, runs) {
                        list.add_to_term(one, runs);
                        list.add_line(other, runs);
                    } else {
                        let term_box = bbox_of(one, runs);
                        let font = runs[one.runs[0]].font_name.clone();
                        list.items.push(Item {
                            term: vec![text_of(one, runs)],
                            font,
                            term_box,
                            lines: Vec::new(),
                            remark_words: 0,
                            remark_box: None,
                            area: term_box,
                            runs: one.runs.clone(),
                        });
                        list.add_line(other, runs);
                    }
                }
                _ => break,
            }
            if let Some(remark) = remark {
                list.add_remark(remark, runs);
            }
            list.rows = index + 1;
        }
        Some(list)
    }

    /// The texts of a row, and the short one at the right of all lines so far.
    fn split_remark<'a>(&self, row: &'a [Fragment], runs: &[&TextRun]) -> (&'a [Fragment], Option<&'a Fragment>) {
        let Some((last, texts)) = row.split_last() else { return (row, None) };
        let end = texts.get(1).map_or(self.text_right, |text| text.right.max(self.text_right));
        let is_short = last.right - last.left <= (end - self.text_left) * MAX_REMARK_SHARE && word_count(&text_of(last, runs)) <= MAX_REMARK_WORDS;
        if is_short && last.left - end >= last.size * MIN_GUTTER_RATIO { (texts, Some(last)) } else { (row, None) }
    }

    fn add_remark(&mut self, piece: &Fragment, runs: &[&TextRun]) {
        if let Some(item) = self.items.last_mut() {
            let bbox = bbox_of(piece, runs);
            item.remark_words += word_count(&text_of(piece, runs));
            item.remark_box = Some(item.remark_box.map_or(bbox, |remark| remark.union(bbox)));
            item.area = item.area.union(bbox);
            item.runs.extend(&piece.runs);
        }
    }

    fn add_line(&mut self, piece: &Fragment, runs: &[&TextRun]) {
        self.has_code |= piece.runs.iter().all(|index| FontStyle::parse(&runs[*index].font_name).monospace);
        if let Some(item) = self.items.last_mut() {
            let bbox = bbox_of(piece, runs);
            item.lines.push(text_of(piece, runs));
            self.text_right = self.text_right.max(piece.right);
            item.area = item.area.union(bbox);
            item.runs.extend(&piece.runs);
        }
    }

    fn add_to_term(&mut self, piece: &Fragment, runs: &[&TextRun]) {
        if let Some(item) = self.items.last_mut() {
            item.term.push(text_of(piece, runs));
            item.term_box = item.term_box.union(bbox_of(piece, runs));
            item.area = item.area.union(item.term_box);
            item.runs.extend(&piece.runs);
        }
    }

    /// The second line of a term stands beside a text that hasn't ended its sentence, under the first line of the term.
    fn term_goes_on(&self, piece: &Fragment, runs: &[&TextRun]) -> bool {
        self.items.last().is_some_and(|item| {
            let is_under = item.lines.len() == item.term.len() && item.term.len() < MAX_TERM_LINES;
            // The titles of the columns are short, and in another font than the first term under them.
            let in_sentence = item.lines.last().is_some_and(|line| !ends_sentence(line) && line.split_whitespace().count() > MAX_TERM_WORDS);
            let same_font = runs[piece.runs[0]].font_name == item.font;
            is_under && same_font && (in_sentence || starts_lowercase(&text_of(piece, runs)))
        })
    }

    fn reads_as_text(&self) -> bool {
        let words = |lines: &[String]| lines.iter().map(|line| word_count(line)).sum::<usize>();
        let is_marker = |term: &String| {
            let term = term.trim();
            let digits = term.bytes().filter(u8::is_ascii_digit).count();
            let is_number = !term.trim_start_matches('Q').contains(char::is_alphabetic) && digits < MIN_DATE_DIGITS;
            is_number || term.ends_with(['.', ')']) && term.chars().count() <= MAX_MARKER_CHARS
        };
        let is_term = |item: &Item| !item.term.iter().any(is_marker) && words(&item.term) <= MAX_TERM_WORDS;
        // The last text may go on at the top of the next page.
        let last = self.items.len().saturating_sub(1);
        let is_text = |(index, item): (usize, &Item)| {
            let (Some(first), Some(end)) = (item.lines.first(), item.lines.last()) else { return false };
            words(&item.lines) >= MIN_TEXT_WORDS && !starts_lowercase(first) && (ends_sentence(end) || index == last && item.lines.len() > 1)
        };
        let wrapped = self.items.iter().filter(|item| item.lines.len() > 1).count();
        let is_wrapped = wrapped as f32 >= self.items.len() as f32 * MIN_WRAPPED_SHARE && wrapped >= MIN_ENTRIES;
        // White space runs down between the texts and all remarks.
        let is_apart = |item: &Item| item.remark_box.is_none_or(|remark| remark.left > self.text_right) && item.remark_words <= MAX_REMARK_WORDS;
        let has_remarks_apart = self.items.iter().all(is_apart);
        !self.has_code
            && self.items.len() >= MIN_ENTRIES
            && is_wrapped
            && has_remarks_apart
            && self.items.iter().all(is_term)
            && self.items.iter().enumerate().all(is_text)
    }

    /// A short text over each column right above the first row (`Term` and `Meaning`), maybe a little off the column's edge.
    fn has_header(&self, above: &[Fragment], first: &[Fragment], runs: &[&TextRun]) -> bool {
        let ([name, title] | [name, title, _]) = above else { return false };
        let is_near = above[0].baseline - first[0].baseline <= first[0].size * MAX_ROW_PITCH_RATIO;
        let over_columns = (title.left - self.text_left).abs() <= title.size && name.left < self.text_left;
        let is_title = |piece: &Fragment| {
            let text = text_of(piece, runs);
            text.split_whitespace().count() <= MAX_TERM_WORDS && !ends_sentence(&text)
        };
        is_near && over_columns && is_title(name) && is_title(title)
    }

    /// Rules over the terms and the texts, between them or close above and below them (a header can stand between): a table.
    fn has_rules(&self, graphics: &[&PageGraphic]) -> bool {
        let Some(area) = self.items.iter().map(|item| item.area).reduce(BoundingBox::union) else { return false };
        let reach = self.items[0].term_box.height() * MAX_ROW_PITCH_RATIO;
        let is_rule = |graphic: &&&PageGraphic| {
            let bbox = &graphic.bbox;
            let is_flat = graphic.kind == GraphicKind::Straight && bbox.height() <= MAX_RULE_HEIGHT;
            let is_near = bbox.top >= area.bottom - reach && bbox.bottom <= area.top + reach;
            is_flat && is_near && bbox.left < self.text_left && bbox.right > self.text_left
        };
        graphics.iter().take(MAX_GRAPHICS).filter(is_rule).take(MIN_TABLE_RULES).count() >= MIN_TABLE_RULES
    }

    fn into_entries<'a>(self, runs: &[&'a TextRun]) -> Vec<Entry<'a>> {
        let texts_of = |item: &Item| item.runs.iter().map(|index| runs[*index]).collect();
        self.items.into_iter().map(|item| Entry { head: Some(item.term_box), remark: item.remark_box, area: item.area, texts: texts_of(&item) }).collect()
    }
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

fn text_of(piece: &Fragment, runs: &[&TextRun]) -> String {
    piece.runs.iter().map(|index| runs[*index].text.trim()).collect::<Vec<_>>().join(" ")
}

fn bbox_of(piece: &Fragment, runs: &[&TextRun]) -> BoundingBox {
    let whole = BoundingBox { left: piece.left, bottom: piece.baseline, right: piece.right, top: piece.baseline };
    piece.runs.iter().map(|index| runs[*index].bbox).fold(whole, BoundingBox::union)
}
