//! Rule 16 and the block side of rules 8b, 9, 11–15: lines become blocks. Paragraphs join across
//! lines and pages; footnotes and figures are placed after the block that was open where they stand.

use super::between::Between;
use super::block_text::BlockText;
use super::code::code_lines;
use super::footnote_places::{is_raised_mark, place_footnotes, raised};
use super::footnotes::{Footnote, mark_length};
use std::collections::{HashMap, VecDeque};
use std::sync::LazyLock;

use regex::Regex;

use super::headings::{RawHeading, core_words, name_headings};
use super::hyphenation::{LineJoin, Vocabulary};
use super::line_kinds::{Column, LineKind, ends_sentence, list_glyph_length, starts_lowercase};
use super::lines::Line;
use super::note_marks::is_note_mark;
use super::points::ends_with_points;
use super::profile::Profile;
use super::small_forms::{as_power, base_ran_into_number, restore_lost_powers};
use super::speech_filters::{is_web_address, silent_ranges};
use super::tables::table_row_texts;
use crate::cleaned::{CleanedBlock, FigureRegion, TextSpan};
use crate::deadline::WorkLimits;
use crate::document::BlockKind;
use crate::error::AppResult;
use crate::pdf::OutlineItem;

/// Lines of one paragraph are at most this many expected pitches apart.
pub const MAX_PARAGRAPH_PITCHES: f32 = 1.35;
const MIN_PARAGRAPH_GAP_PITCHES: f32 = 1.1;
const MAX_CAPTION_PITCHES: f32 = 2.0;
/// A caption starts at most this many body sizes under its figure.
const MAX_CAPTION_GAP_RATIO: f32 = 4.0;
/// A full line that stops mid-sentence still joins a lowercase next line this many pitches below (book C's
/// double-spaced glossary).
const MAX_CONTINUATION_PITCHES: f32 = 2.0;
/// With nothing between them, so does any line that ends on a comma, as far as this: no paragraph ends there.
const MAX_PITCHES_AFTER_COMMA: f32 = 4.0;
/// A line is centered when its left and right margins differ by less than this share of its size.
const CENTERED_TOLERANCE_RATIO: f32 = 2.0;
/// Stacked heading lines (`CHAPTER 1` over `Introduction`) are at most this many sizes apart.
const MAX_HEADING_STACK_GAP_RATIO: f32 = 2.5;
const MAX_HEADING_STACK_LINES: usize = 4;
/// A pull quote set in large type is a sentence of at least this many words.
const MIN_QUOTE_WORDS: usize = 8;
/// A line indented more than this share of its size starts a new paragraph.
const INDENT_RATIO: f32 = 0.8;
/// List continuation lines are indented at least this share of the size past the bullet.
const LIST_HANG_RATIO: f32 = 0.3;
/// A line ending a sentence this far (in sizes) before the column's right edge ends its paragraph.
const SHORT_LINE_RATIO: f32 = 2.5;
/// A name over its text has at most so many words, its number included.
const MAX_LABEL_WORDS: usize = 4;
/// A label leaves at least this share of its line empty.
const MIN_LABEL_SLACK: f32 = 0.6;
/// A word is measured by the average char of its line; one with capitals or an `m` is wider.
const WIDE_WORD_FACTOR: f32 = 1.3;
/// A space between two words, at least.
const WORD_SPACE_RATIO: f32 = 0.2;
pub const SAME_SIZE_TOLERANCE_RATIO: f32 = 0.05;
/// A sentence goes on over at most so many pages full of blocks.
const MAX_PAGES_OF_BLOCKS: usize = 4;
/// Where a search for the end of a paragraph found nothing, those of the paragraphs in between look at so many items again.
const MAX_ITEMS_SEARCHED_AGAIN: usize = 200;
/// A heading line that starts with a section number (`1.1 Evening notes`) starts the next heading.
static SECTION_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(\.\d+)+\.?\s").expect("valid regex"));
/// `Chapter 8`, `Part II`, `8 The Bells`, `B. Answers`.
static NUMBERED_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?i:chapter|part|appendix|section|lesson|unit|module)\s+(?:\d+|[IVXLivxl]+|[A-Za-z])\b|\d|[A-Z][.:)]\s)").expect("valid regex")
});
/// A number with more digits or parts than an item has, or with a word right after it.
static NUMBER_IN_SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(?:[.,:/]?\d+|\s+\p{L})").expect("valid regex"));
const CODE_LINE_SEPARATOR: &str = "\n";
const PROSE_LINE_SEPARATOR: &str = " ";

/// A content line with its kind and its offset from the page's text column.
#[derive(Debug, Clone)]
pub struct PlacedLine {
    pub line: Line,
    pub kind: LineKind,
    pub indent: f32,
    /// Distance from the line's right end to the column's right edge.
    pub right_gap: f32,
    /// A running head stands between this line and the one before: a page of the book ended there, in the middle of the PDF's page.
    pub starts_a_page: bool,
}

impl PlacedLine {
    pub fn new(line: Line, kind: LineKind, column: Column) -> Self {
        Self { indent: line.left - column.left, right_gap: column.right - line.right, starts_a_page: false, line, kind }
    }

    /// Centered lines (dedications) change their indent on every line without starting a new paragraph.
    fn is_centered(&self) -> bool {
        self.indent > self.line.size && (self.indent - self.right_gap).abs() <= self.line.size * CENTERED_TOLERANCE_RATIO
    }
}

/// One page as the assembler sees it: its content lines and figures in reading order and its footnotes.
#[derive(Debug, Clone)]
pub struct PageContent {
    pub silent: bool,
    pub items: Vec<PageItem>,
    pub footnotes: Vec<Footnote>,
}

#[derive(Debug, Clone)]
pub enum PageItem {
    Line(Box<PlacedLine>),
    Figure(FigureRegion),
}

impl PageItem {
    fn line(&self) -> Option<&PlacedLine> {
        if let Self::Line(placed) = self { Some(placed) } else { None }
    }

    fn page(&self) -> u32 {
        match self {
            Self::Line(placed) => placed.line.page,
            Self::Figure(region) => region.pdf_page,
        }
    }
}

/// What waits until the open block ends, so that it doesn't cut a paragraph that goes on after it.
enum Waiting {
    Footnote(Footnote),
    Figure { region: FigureRegion, caption: Vec<PlacedLine> },
    Box { items: Vec<PageItem>, silent: bool },
}

struct OpenBlock {
    kind: LineKind,
    silent: bool,
    lines: Vec<PlacedLine>,
}

pub struct Assembler<'a> {
    profile: &'a Profile,
    vocabulary: &'a Vocabulary,
    outline: &'a [OutlineItem],
    blocks: Vec<CleanedBlock>,
    /// Heading blocks (by index in `blocks`) waiting for their outline title and level.
    headings: Vec<(usize, RawHeading)>,
    /// The footnotes among `blocks`, by index.
    footnotes: Vec<usize>,
    open: Option<OpenBlock>,
    waiting: Vec<Waiting>,
    /// The figures among `waiting`, by index, on each page. A paragraph can go on over a whole book while its notes and pictures wait.
    waiting_figures: HashMap<u32, Vec<usize>>,
    /// A figure, or a block that waits, came between the open block's last line and the next one.
    interrupted: bool,
    /// The page of the open block's last line, or of the last thing that waits after it.
    last_page: u32,
    /// How many items of the document were taken so far.
    taken: usize,
    /// How many of them, from the first, were looked at in vain for the line where a paragraph goes on.
    searched: usize,
}

/// What a look at the items after the open paragraph found.
struct Ahead {
    /// How many of them wait until the paragraph ends.
    waiting: usize,
    looked_at: usize,
    /// The paragraph goes on under them, on the same page.
    is_in_mid_page: bool,
}

impl<'a> Assembler<'a> {
    pub fn new(profile: &'a Profile, vocabulary: &'a Vocabulary, outline: &'a [OutlineItem]) -> Self {
        Self {
            profile,
            vocabulary,
            outline,
            blocks: Vec::new(),
            headings: Vec::new(),
            footnotes: Vec::new(),
            open: None,
            waiting: Vec::new(),
            waiting_figures: HashMap::new(),
            interrupted: false,
            last_page: 0,
            taken: 0,
            searched: 0,
        }
    }

    pub fn assemble(mut self, pages: Vec<PageContent>, limits: &WorkLimits<'_>) -> AppResult<Vec<CleanedBlock>> {
        let mut pages = VecDeque::from(pages);
        while let Some(page) = pages.pop_front() {
            limits.check()?;
            let mut items = VecDeque::from(page.items);
            while !items.is_empty() {
                let Ahead { waiting, looked_at, is_in_mid_page } = self.items_in_paragraph(items.make_contiguous(), &pages);
                if waiting > 0 {
                    self.taken += waiting;
                    self.wait_beside(items.drain(..waiting).collect(), page.silent);
                    self.interrupted |= is_in_mid_page;
                    continue;
                }
                self.searched = self.searched.max(self.taken + looked_at);
                // A paragraph stays open over pictures, and what is true of the first of them is true of those in a row with it.
                while let Some(item) = items.pop_front() {
                    let is_in_a_row = matches!((&item, items.front()), (PageItem::Figure(_), Some(PageItem::Figure(_))));
                    self.taken += 1;
                    self.add_item(item, page.silent);
                    if !is_in_a_row {
                        break;
                    }
                }
            }
            self.waiting.extend(page.footnotes.into_iter().map(Waiting::Footnote));
            if self.open.is_none() {
                self.flush_waiting();
            }
        }
        self.close();
        limits.check()?;
        self.name_headings();
        limits.check()?;
        Ok(place_footnotes(self.blocks, &self.footnotes, is_note_mark))
    }

    fn add_item(&mut self, item: PageItem, silent: bool) {
        match item {
            PageItem::Line(placed) => self.add(*placed, silent),
            PageItem::Figure(region) => {
                self.wait_for_figure(region);
                self.interrupted = true;
            }
        }
    }

    fn wait_for_figure(&mut self, region: FigureRegion) {
        self.last_page = region.pdf_page;
        self.waiting_figures.entry(region.pdf_page).or_default().push(self.waiting.len());
        self.waiting.push(Waiting::Figure { region, caption: Vec::new() });
    }

    /// What stands beside the open paragraph, in no place between two of its lines.
    fn wait_beside(&mut self, items: Vec<PageItem>, silent: bool) {
        if items.iter().any(|item| item.line().is_some()) {
            self.last_page = items.last().map_or(self.last_page, PageItem::page);
            self.waiting.push(Waiting::Box { items, silent });
            return;
        }
        // The caption can come after more lines of the paragraph.
        for item in items {
            if let PageItem::Figure(region) = item {
                self.wait_for_figure(region);
            }
        }
    }

    /// How many of the page's next items stand inside the open paragraph: blocks of their own, after which it goes on. Either in the line
    /// right under its last one, so nothing can stand between the two, or on the next page or in the next column, where a block was put
    /// at the edge, or under a block in the middle of the page. `later`: the pages after this one.
    fn items_in_paragraph(&self, items: &[PageItem], later: &VecDeque<PageContent>) -> Ahead {
        let none = |looked_at| Ahead { waiting: 0, looked_at, is_in_mid_page: false };
        let Some(open) = self.open.as_ref().filter(|open| matches!(open.kind, LineKind::Body | LineKind::ListItem)) else { return none(0) };
        let Some(last) = open.lines.last().filter(|placed| !placed.line.in_box) else { return none(0) };
        let mut between = Between::default();
        let of_later_pages = later.iter().take(MAX_PAGES_OF_BLOCKS).flat_map(|page| &page.items);
        let mut page = self.last_page;
        let mut looked_at = 0;
        for item in items.iter().chain(of_later_pages) {
            // Else each of many short paragraphs would go through the same pages again.
            if looked_at >= MAX_ITEMS_SEARCHED_AGAIN && self.taken + looked_at < self.searched {
                break;
            }
            looked_at += 1;
            let next = item.line().filter(|next| !between.goes_on_in(&next.line, last, self.profile));
            let has_room_for_a_block = |next: &&PlacedLine| between.count > 0 && self.is_apart(last, next);
            let right_after = next.filter(|next| !has_room_for_a_block(next) && self.continues(open, next, page, self.interrupted));
            let is_under_a_block = |next: &&PlacedLine| between.has_drawn && next.line.page == last.line.page && self.continues(open, next, page, true);
            let of_paragraph = right_after.or_else(|| next.filter(is_under_a_block));
            // A page that was left out ends the text before it.
            if item.page() > page + 1 || of_paragraph.is_none() && !between.takes(item, last, self.profile) {
                break;
            }
            page = item.page();
            if let Some(next) = of_paragraph {
                let is_in_mid_page = right_after.is_none();
                let waiting = if between.can_wait(last, next, is_in_mid_page, self.profile) { between.count.min(items.len()) } else { 0 };
                return Ahead { waiting, looked_at, is_in_mid_page };
            }
        }
        none(looked_at)
    }

    fn name_headings(&mut self) {
        let raw: Vec<RawHeading> = self.headings.iter().map(|(_, heading)| heading.clone()).collect();
        for ((index, heading), (title, level)) in self.headings.iter().zip(name_headings(self.outline, &raw)) {
            let block = &mut self.blocks[*index];
            let silent = block.spans.iter().all(|span| !span.spoken);
            let mut text = BlockText::default();
            text.push(&title, heading.page);
            block.spans = finish_spans(text, silent);
            block.level = Some(level);
        }
    }

    fn add(&mut self, placed: PlacedLine, silent: bool) {
        if let Some(figure) = self.waiting_figure_of(&placed)
            && let Some(Waiting::Figure { caption, .. }) = self.waiting.get_mut(figure)
        {
            caption.push(placed);
            return;
        }
        let continues = self.open.as_ref().is_some_and(|open| open.silent == silent && self.continues(open, &placed, self.last_page, self.interrupted));
        self.last_page = placed.line.page;
        if continues {
            if let Some(open) = self.open.as_mut() {
                open.lines.push(placed);
            }
            self.interrupted = false;
            return;
        }
        self.close();
        self.interrupted = false;
        self.open = Some(OpenBlock { kind: placed.kind, silent, lines: vec![placed] });
    }

    /// The waiting figure this line is the caption of, which is one of its page: of pictures in a row, the one right above it.
    fn waiting_figure_of(&self, line: &PlacedLine) -> Option<usize> {
        let of_page = self.waiting_figures.get(&line.line.page)?;
        let stands_under = |region: &FigureRegion| region.bbox.left < line.line.right && region.bbox.right > line.line.left;
        let fits = |index: &usize| self.is_caption_of(&self.waiting[*index], line);
        let is_above = |index: &usize| matches!(&self.waiting[*index], Waiting::Figure { region, .. } if stands_under(region));
        let above = of_page.iter().rev().copied().find(|index| is_above(index) && fits(index));
        above.or_else(|| self.waiting.len().checked_sub(1).filter(fits))
    }

    /// The caption right under a figure, or one more line of it.
    fn is_caption_of(&self, figure: &Waiting, line: &PlacedLine) -> bool {
        let Waiting::Figure { region, caption } = figure else { return false };
        match caption.last() {
            Some(previous) => matches!(line.kind, LineKind::Body | LineKind::NoteBox) && self.continues_caption(previous, line),
            None => {
                let gap = region.bbox.bottom - line.line.baseline;
                line.kind == LineKind::Caption && line.line.page == region.pdf_page && (0.0..=self.profile.body_size * MAX_CAPTION_GAP_RATIO).contains(&gap)
            }
        }
    }

    /// `last_page`: that of the last thing before the line. `interrupted`: a figure or another block stands before it.
    fn continues(&self, open: &OpenBlock, next: &PlacedLine, last_page: u32, interrupted: bool) -> bool {
        let (Some(first), Some(previous)) = (open.lines.first(), open.lines.last()) else { return false };
        let interrupted = interrupted || next.starts_a_page && starts_lowercase(&next.line.text);
        // The text of a drawn box is read whole, and never runs on into the text beside it.
        let other_box = (previous.line.in_box || next.line.in_box) && previous.line.page == next.line.page && previous.line.region != next.line.region;
        // Nor does the text of the page before run on into a box after its last sentence.
        let next_box = !previous.line.in_box && next.line.in_box && previous.line.page != next.line.page && ends_sentence(&previous.line.text);
        if other_box || next_box {
            return false;
        }
        // After a page that was left out nothing goes on.
        let is_next = match (open.kind, next.kind) {
            (LineKind::Code, LineKind::Code) | (LineKind::TableRow, LineKind::TableRow) => next.line.page <= previous.line.page + 1,
            (LineKind::Heading, LineKind::Heading) => {
                let is_one_title = if next.line.page == previous.line.page {
                    self.stacks_under(previous, next) && same_title(open, previous, next)
                } else {
                    !interrupted && self.is_cut_title(open, previous, next)
                };
                open.lines.len() < MAX_HEADING_STACK_LINES && is_one_title
            }
            (LineKind::Caption, LineKind::Body | LineKind::NoteBox) => self.continues_caption(previous, next),
            // Items in smaller type look like a note box from their second line on.
            (LineKind::ListItem, LineKind::Body | LineKind::NoteBox) => self.continues_list_item(open, previous, next, interrupted),
            (LineKind::Endnote, LineKind::Body) => self.continues_prose(previous, next, interrupted),
            (LineKind::Note, LineKind::Body) => {
                self.continues_prose(previous, next, interrupted) && (next.indent - first.indent).abs() <= next.line.size * INDENT_RATIO
            }
            (LineKind::NoteBox, LineKind::NoteBox) | (LineKind::Body, LineKind::Body) => self.continues_prose(previous, next, interrupted),
            _ => false,
        };
        is_next && (next.line.page <= last_page + 1 || interrupted)
    }

    /// Further under the line above than a paragraph with nothing between its lines is set.
    fn is_apart(&self, upper: &PlacedLine, lower: &PlacedLine) -> bool {
        let pitch = upper.line.baseline - lower.line.baseline;
        upper.line.page == lower.line.page && pitch > self.profile.expected_pitch(upper.line.size.max(lower.line.size)) * MAX_CONTINUATION_PITCHES
    }

    fn stacks_under(&self, upper: &PlacedLine, lower: &PlacedLine) -> bool {
        let gap = upper.line.baseline - lower.line.baseline;
        upper.line.page == lower.line.page && gap > 0.0 && gap <= upper.line.size.max(lower.line.size) * MAX_HEADING_STACK_GAP_RATIO
    }

    /// The end of a full page cut the title. A second title looks the same, but it has a number of its own, or the first one had room for its
    /// first word. A title can be set in a narrower measure than the text: its longest line shows it.
    fn is_cut_title(&self, open: &OpenBlock, upper: &PlacedLine, lower: &PlacedLine) -> bool {
        let (above, below) = (&upper.line, &lower.line);
        let is_at_the_foot = above.baseline - self.profile.expected_pitch(above.size) < self.profile.page_end;
        let is_same_type = above.font == below.font && (above.size - below.size).abs() <= below.size * SAME_SIZE_TOLERANCE_RATIO;
        let width = |line: &Line| line.right - line.left;
        let measure = open.lines.iter().map(|placed| width(&placed.line)).fold(0.0, f32::max);
        let had_no_room = is_full(upper, lower) || open.lines.len() > 1 && width(above) + first_word_width(below) > measure;
        let is_unfinished = had_no_room || starts_lowercase(&below.text);
        is_at_the_foot && is_same_type && is_unfinished && !NUMBERED_TITLE.is_match(&below.text)
    }

    /// Caption lines (a credit line under book A's `Figure 1.1 …`) may sit a bit further apart than prose lines.
    fn continues_caption(&self, previous: &PlacedLine, next: &PlacedLine) -> bool {
        let (upper, lower) = (&previous.line, &next.line);
        let styled_apart = (lower.font != self.profile.body_font || !self.profile.is_body_size(lower.size)) && lower.style.family == upper.style.family;
        let same_size = (upper.size - lower.size).abs() <= self.profile.body_size * SAME_SIZE_TOLERANCE_RATIO;
        let pitch = upper.baseline - lower.baseline;
        let close_enough = pitch > 0.0 && pitch <= self.profile.expected_pitch(upper.size.max(lower.size)) * MAX_CAPTION_PITCHES;
        styled_apart && same_size && upper.page == lower.page && close_enough
    }

    fn continues_list_item(&self, open: &OpenBlock, previous: &PlacedLine, next: &PlacedLine, interrupted: bool) -> bool {
        let first = &open.lines[0];
        // Items without a hanging indent (`1 - Step One: … it can be a read,` over `write, …`)
        // go on when the next line carries on the sentence; a number does under a full line, but not the next item's (`9 . `).
        let is_full = previous.right_gap <= first_word_width(&next.line) + next.line.size;
        let goes_on_in_sentence =
            starts_lowercase(&next.line.text) || next.line.text.starts_with('(') || is_full && NUMBER_IN_SENTENCE.is_match(&next.line.text);
        let carries_on = goes_on_in_sentence && !ends_sentence(&previous.line.text) && next.indent >= first.indent - next.line.size * LIST_HANG_RATIO;
        let level_on_next_page = next.line.page != first.line.page && open.lines.len() > 1 && is_level(previous, next);
        let hangs = next.indent >= first.indent + next.line.size * LIST_HANG_RATIO || carries_on || level_on_next_page;
        let bold_label_ends = open.lines.len() == 1 && first.line.all_bold && !next.line.all_bold;
        // A first line with room left for the next line's first word was broken on purpose: it is a label
        // (`1. Tide Tables` over `The yearly list …`), not a wrapped item. A lowercase word, a bracket or a citation at the
        // start of a line belongs to the sentence above it, unless that is only a name over its text (`4. cron` over `cron is …`).
        let is_name = first.line.word_count() <= MAX_LABEL_WORDS && next.line.right - next.line.left > (first.line.right - first.line.left) * 2.0;
        let carries_on_above = !is_name && (starts_lowercase(&next.line.text) || next.line.text.starts_with(['[', '(']));
        let has_room = first.right_gap > first_word_width(&next.line) + next.line.size;
        let short_label_ends = open.lines.len() == 1 && has_room && !carries_on_above;
        hangs && !bold_label_ends && !short_label_ends && self.continues_prose_ignoring_indent(previous, next, interrupted)
    }

    fn continues_prose(&self, previous: &PlacedLine, next: &PlacedLine, interrupted: bool) -> bool {
        let both_centered = previous.is_centered() && next.is_centered();
        // A centered paragraph's first line can fill the column (dedications): a centered line that carries on
        // its sentence is not an indent.
        let full_previous = is_full(previous, next);
        let centered_continuation = next.is_centered() && full_previous && !ends_sentence(&previous.line.text);
        // Text set flush right starts each line further in: a full line whose sentence goes on in lowercase.
        let flush_right_continuation = full_previous && !ends_sentence(&previous.line.text) && starts_lowercase(&next.line.text);
        let indented = next.indent > previous.indent + next.line.size * INDENT_RATIO && !both_centered && !centered_continuation && !flush_right_continuation;
        let new_column = next.line.page != previous.line.page || next.line.region != previous.line.region;
        let new_column_indented = new_column && next.indent > next.line.size * INDENT_RATIO;
        // The columns of two pages are measured apart, so an indent on the second one can come from its other lines.
        let goes_on = new_column && (is_level(previous, next) || full_previous && carries_on_sentence(previous, next));
        (goes_on || !indented && !new_column_indented) && self.continues_prose_ignoring_indent(previous, next, interrupted)
    }

    fn continues_prose_ignoring_indent(&self, previous: &PlacedLine, next: &PlacedLine, interrupted: bool) -> bool {
        let (upper, lower) = (&previous.line, &next.line);
        // A web address is often set a little smaller and can give its line that size: the size of the rest counts.
        let near = |one: f32, other: f32| (one - other).abs() <= self.profile.body_size * SAME_SIZE_TOLERANCE_RATIO;
        let text_size = |line: &Line| line.pieces.iter().find(|piece| !is_web_address(&piece.text)).map(|piece| piece.size);
        let same_text_size = match (text_size(upper), text_size(lower)) {
            (Some(one), Some(other)) => near(one, other),
            _ => true,
        };
        if !near(upper.size, lower.size) && !same_text_size {
            return false;
        }
        let full_line = is_full(previous, next);
        let pitch = upper.baseline - lower.baseline;
        let in_next_column = lower.page == upper.page && lower.region > upper.region && pitch <= 0.0;
        // Pages that hold only figures may lie between.
        let after_figure = interrupted && lower.page >= upper.page;
        // The words under one picture of a box and those under the next.
        let is_own_text = upper.in_box && lower.in_box && !starts_lowercase(&lower.text);
        if after_figure && (ends_sentence(&upper.text) || is_own_text) {
            return false;
        }
        if lower.page > upper.page || in_next_column || after_figure {
            return starts_lowercase(&lower.text)
                || carries_on_sentence(previous, next)
                || (full_line && !ends_sentence(&upper.text) && !ends_with_points(upper));
        }
        if lower.page < upper.page {
            return false;
        }
        let expected_pitch = self.profile.expected_pitch(upper.size.max(lower.size));
        let close_enough = pitch > 0.0 && pitch <= expected_pitch * MAX_PARAGRAPH_PITCHES;
        // A little more room than between lines, after a finished sentence, is the room between two paragraphs.
        let paragraph_gap = pitch > expected_pitch * MIN_PARAGRAPH_GAP_PITCHES && ends_sentence(&upper.text) && !starts_lowercase(&lower.text);
        // A line that stops halfway across is a label of its own (`Polling` over the paragraph about it).
        let is_label = previous.right_gap > (upper.right - upper.left + previous.right_gap) * MIN_LABEL_SLACK && lower.text.starts_with(char::is_uppercase);
        let pitches_in_sentence = if upper.text.trim_end().ends_with(',') {
            MAX_PITCHES_AFTER_COMMA
        } else if full_line && !ends_sentence(&upper.text) {
            MAX_CONTINUATION_PITCHES
        } else {
            0.0
        };
        let continues_sentence = starts_lowercase(&lower.text) && pitch > 0.0 && pitch <= expected_pitch * pitches_in_sentence;
        (close_enough && !paragraph_gap && !(is_label && !previous.is_centered()) && !(ends_sentence(&upper.text) && !full_line)) || continues_sentence
    }

    fn close(&mut self) {
        if let Some(open) = self.open.take() {
            let (block, heading) = self.build_block(open);
            if block.spans.iter().any(|span| !span.text.trim().is_empty()) {
                if let Some(heading) = heading {
                    self.headings.push((self.blocks.len(), heading));
                }
                self.blocks.push(block);
            }
        }
        self.flush_waiting();
    }

    /// Nothing is open when this is called, nor after it.
    fn flush_waiting(&mut self) {
        self.waiting_figures.clear();
        for waiting in std::mem::take(&mut self.waiting) {
            // The rows of one table can wait one by one: what comes from a box stays open for the next one.
            if self.is_unfinished() && !matches!(waiting, Waiting::Box { .. }) {
                self.close();
            }
            match waiting {
                Waiting::Footnote(footnote) => {
                    self.footnotes.push(self.blocks.len());
                    let spans = self.note_spans(&footnote.lines);
                    self.blocks.push(CleanedBlock { kind: BlockKind::Footnote, level: None, page_index: footnote.page, spans, figure: None });
                }
                Waiting::Box { items, silent } => {
                    items.into_iter().for_each(|item| self.add_item(item, silent));
                }
                Waiting::Figure { region, caption } => {
                    self.blocks.push(CleanedBlock {
                        kind: BlockKind::Figure,
                        level: None,
                        page_index: region.pdf_page,
                        spans: Vec::new(),
                        figure: Some(region),
                    });
                    if !caption.is_empty() {
                        let (block, _) = self.build_block(OpenBlock { kind: LineKind::Caption, silent: false, lines: caption });
                        self.blocks.push(block);
                    }
                }
            }
        }
        if self.is_unfinished() {
            self.close();
        }
    }

    fn is_unfinished(&self) -> bool {
        self.open.is_some() || !self.waiting.is_empty()
    }

    /// The block, plus the printed heading when it is one (titles and levels are set once all headings are known).
    fn build_block(&self, open: OpenBlock) -> (CleanedBlock, Option<RawHeading>) {
        let page_index = open.lines[0].line.page;
        let lines: Vec<Line> = open.lines.into_iter().map(|placed| placed.line).collect();
        let (kind, spans) = match open.kind {
            LineKind::Code => (BlockKind::Code, layout_spans(&lines, code_lines(&lines))),
            LineKind::TableRow => (BlockKind::Table, table_spans(&lines)),
            LineKind::Heading => (BlockKind::Heading, self.prose_spans(&lines, false, open.silent)),
            LineKind::Caption => (BlockKind::Caption, self.prose_spans(&lines, false, open.silent)),
            LineKind::ListItem => (BlockKind::ListItem, self.prose_spans(&lines, true, open.silent)),
            LineKind::Endnote => (BlockKind::Footnote, self.note_spans(&lines)),
            LineKind::Note | LineKind::NoteBox => (BlockKind::Note, self.prose_spans(&lines, false, open.silent)),
            LineKind::Body => (BlockKind::Paragraph, self.prose_spans(&lines, false, open.silent)),
        };
        let kind = if kind == BlockKind::Heading && is_quoted_sentence(&lines, &spans) { BlockKind::Paragraph } else { kind };
        let heading = (kind == BlockKind::Heading).then(|| RawHeading {
            text: spans.iter().map(|span| span.text.as_str()).collect::<String>().trim().to_string(),
            page: page_index,
            size: lines.iter().map(|line| line.size).fold(0.0, f32::max),
        });
        (CleanedBlock { kind, level: None, page_index, spans, figure: None }, heading)
    }

    fn prose_spans(&self, lines: &[Line], strip_list_glyph: bool, silent: bool) -> Vec<TextSpan> {
        let mut text = BlockText::default();
        let glyph = lines.first().filter(|_| strip_list_glyph).map_or(0, |line| list_glyph_length(&line.text));
        self.join_prose(&mut text, lines, glyph);
        finish_spans(text, silent)
    }

    /// A note: its mark, raised and never spoken, and its text.
    fn note_spans(&self, lines: &[Line]) -> Vec<TextSpan> {
        let mut text = BlockText::default();
        let Some(first) = lines.first() else { return Vec::new() };
        let mark_end = mark_length(first);
        if mark_end > 0 {
            let mark = first.text[..mark_end].trim().trim_matches(['.', '(', ')']);
            text.push_silent(&format!("{} ", raised(mark)), first.page);
        }
        self.join_prose(&mut text, lines, mark_end);
        finish_spans(text, false)
    }

    /// Leaves out the first `skipped` bytes of the first line.
    fn join_prose(&self, text: &mut BlockText, lines: &[Line], skipped: usize) {
        let mut previous: Option<&Line> = None;
        for line in lines {
            let start = if previous.is_none() { skipped } else { 0 };
            if let Some(upper) = previous {
                match self.vocabulary.join(&upper.text, upper.line_end_hyphen, &line.text) {
                    LineJoin::Space if !text.ends_with_space() => text.push(PROSE_LINE_SEPARATOR, line.page),
                    LineJoin::RemoveHyphen => text.pop_char(),
                    LineJoin::Space | LineJoin::KeepHyphen => {}
                }
            }
            self.push_line(text, line, start);
            previous = Some(line);
        }
    }

    /// Pushes the line's text from byte `start`; marks become superscript chars and are not spoken (footnote marks, and the
    /// numbers that the note rule may still find to be powers). Raised signs and letters after a base are powers: shown raised and
    /// read.
    fn push_line(&self, text: &mut BlockText, line: &Line, start: usize) {
        let mut cursor = start;
        for range in line.superscripts.iter().filter(|range| range.start >= start) {
            let (plain, marker, after) = (&line.text[cursor..range.start], &line.text[range.clone()], &line.text[range.end..]);
            let ran_into_number = base_ran_into_number(plain, marker, after);
            match plain.char_indices().last() {
                Some((last, _)) if ran_into_number => {
                    text.push(&restore_lost_powers(&plain[..last]), line.page);
                    text.push(" ", line.page);
                    text.push(&plain[last..], line.page);
                }
                _ => text.push(&restore_lost_powers(plain), line.page),
            }
            if ran_into_number {
                text.push(&raised(marker), line.page);
            } else if is_note_marker(marker) {
                text.push_silent(&raised(marker), line.page);
            } else if let Some(power) = as_power(marker, &line.text[..range.start]) {
                text.push(&power, line.page);
            } else {
                text.push(marker, line.page);
            }
            cursor = range.end;
        }
        text.push(&restore_lost_powers(&line.text[cursor..]), line.page);
    }
}

fn finish_spans(mut text: BlockText, silent: bool) -> Vec<TextSpan> {
    let ranges = silent_ranges(text.text());
    text.silence(ranges);
    text.into_spans(silent)
}

/// Large type over several lines of a box of its own that ends a sentence of some length: a pull quote, not a title.
fn is_quoted_sentence(lines: &[Line], spans: &[TextSpan]) -> bool {
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    lines.len() >= 2
        && lines.iter().all(|line| line.in_box)
        && ends_sentence(&text)
        && !text.trim_end().ends_with(':')
        && text.split_whitespace().count() >= MIN_QUOTE_WORDS
}

fn layout_spans(lines: &[Line], texts: Vec<String>) -> Vec<TextSpan> {
    let mut text = BlockText::default();
    for (index, (line, line_text)) in lines.iter().zip(texts).enumerate() {
        if index > 0 {
            text.push(CODE_LINE_SEPARATOR, line.page);
        }
        text.push(&line_text, line.page);
    }
    text.into_spans(false)
}

fn table_spans(lines: &[Line]) -> Vec<TextSpan> {
    let mut text = BlockText::default();
    for (row, (index, row_text)) in table_row_texts(lines).into_iter().enumerate() {
        if row > 0 {
            text.push(CODE_LINE_SEPARATOR, lines[index].page);
        }
        text.push(&row_text, lines[index].page);
    }
    text.into_spans(false)
}

/// A wrapped title goes on in its own size; a numbering label (`CHAPTER 1`, `PART I`) may sit over a title of another
/// size. A heading of another size under a named title, or one that starts with a section number, is the next heading.
fn same_title(open: &OpenBlock, previous: &PlacedLine, next: &PlacedLine) -> bool {
    if SECTION_NUMBER.is_match(&next.line.text) {
        return false;
    }
    let same_size = (previous.line.size - next.line.size).abs() <= next.line.size * SAME_SIZE_TOLERANCE_RATIO;
    let label_only = open.lines.iter().all(|placed| core_words(&placed.line.text).is_empty());
    same_size || label_only
}

/// Both lines start at the same place on their pages, or as far into the text: the margins of left and right pages differ.
fn is_level(previous: &PlacedLine, next: &PlacedLine) -> bool {
    let tolerance = next.line.size * LIST_HANG_RATIO;
    (previous.line.left - next.line.left).abs() <= tolerance || (previous.indent - next.indent).abs() <= tolerance
}

/// The line above stops in the middle of a sentence, and the next one goes on in lowercase, maybe inside a bracket or quote.
fn carries_on_sentence(previous: &PlacedLine, next: &PlacedLine) -> bool {
    let opening = ['(', '[', '“', '‘', '"', '—', '–'];
    !ends_sentence(&previous.line.text) && starts_lowercase(next.line.text.trim_start().trim_start_matches(opening))
}

/// The line above ends where the column does, or where the next line's first word no longer fitted.
pub fn is_full(previous: &PlacedLine, next: &PlacedLine) -> bool {
    let size = previous.line.size;
    previous.right_gap <= (size * SHORT_LINE_RATIO).max(first_word_width(&next.line) * WIDE_WORD_FACTOR + size * WORD_SPACE_RATIO)
}

/// The width of the line's first word, from the average char width of its first piece. The word can go on in the next piece (a
/// linked `[17]` before its full stop).
fn first_word_width(line: &Line) -> f32 {
    let Some(piece) = line.pieces.first() else { return 0.0 };
    let chars = piece.text.chars().count().max(1) as f32;
    let word_chars = line.text.split_whitespace().next().map_or(0, |word| word.chars().count()) as f32;
    (piece.right - piece.left) / chars * word_chars
}

/// `3`, `1,2` or `4–6`, a small roman number, a footnote sign, or the letter of a note (shown small by the note rule).
pub(super) fn is_note_marker(superscript: &str) -> bool {
    let is_made_of = |signs: &str| !superscript.is_empty() && superscript.chars().all(|character| signs.contains(character));
    if is_made_of("ivx") || is_made_of("*†‡§¶") || is_raised_mark(superscript) {
        return true;
    }
    superscript.starts_with(|character: char| character.is_ascii_digit())
        && superscript.chars().all(|character| character.is_ascii_digit() || matches!(character, ',' | '-' | '–' | ' '))
}
