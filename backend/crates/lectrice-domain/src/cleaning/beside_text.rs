//! Blocks that stand beside running text: a legend, a small table with its caption, a list of key facts, a short listing. They can
//! have a frame, rules, shades or nothing, stand left or right, and there can be several on a page. This is the only place that
//! says so; `mod` keeps the lines beside such a block out of its table, `frames` reads it as a box of its own, and `assemble` lets
//! it wait while the paragraph beside it goes on.
//!
//! What a reader sees, and the rule:
//! 1. A strip of white space runs down the page between two things and ends where a line of the text crosses it.
//! 2. On one side of the strip the running text goes on line under line, in the typeface and size of the page's text.
//! 3. The line that crosses, next above or below, starts at the edge of that text and runs over the place of the block: the lines
//!    are shorter only beside it. When the whole paragraph stands beside the block, other lines of the page show how wide the text is.
//! 4. The other side is a block of at least two rows, or a drawn table, and no second column of the same text.
//!
//! The rows of a table with sentences in its last column look the same, but there each name stands beside a line that starts anew,
//! under one that ends early. So either the sentence goes on over the crossing line (no table does that), or the rows of the block
//! don't keep to such lines. Without that the page keeps its order.

use std::collections::HashMap;
use std::ops::Range;

use super::fonts::FontStyle;
use super::line_kinds::{ends_sentence, starts_lowercase};
use super::lines::{Edges, Line};
use super::reading_order::Fragment;
use crate::pdf::{BoundingBox, TextRun};

/// One block can hide another, which can hide a third.
const MAX_ROUNDS: usize = 3;
/// More text than this on a page is no page of a book.
pub const MAX_RUNS: usize = 3_000;
/// The text of the page is set in lines of at least this many words.
const MIN_TEXT_WORDS: usize = 5;
const SAME_SIZE: f32 = 0.05;
/// Text reaches this share of its size above its baseline, and this share below it.
const ASCENT_RATIO: f32 = 0.75;
const DESCENT_RATIO: f32 = 0.25;
/// Texts on one row stand on baselines this close, in sizes.
const SAME_ROW_RATIO: f32 = 0.5;
/// A row of a block has another pitch than the text: the next line beside it is at most this many sizes higher or lower.
const MAX_ROW_SHIFT_RATIO: f32 = 0.9;
/// The strip is at least this wide, in sizes of the text. A drawn table brings its own white space.
const MIN_STRIP_RATIO: f32 = 0.4;
/// The parts of a block stand at most this many sizes apart, down and across.
const MAX_ROW_GAP_RATIO: f32 = 1.6;
const MAX_CELL_GAP_RATIO: f32 = 8.0;
/// Larger type is the heading of the text, unless a line of the text stands beside it.
const MAX_BLOCK_SIZE_RATIO: f32 = 1.15;
const MIN_BLOCK_ROWS: usize = 2;
const MIN_WORD: usize = 3;
/// The numbers and letters of a list's items (`A.`, `12.`) stand beside its text too.
const MAX_MARKER_CHARS: usize = 4;
/// Lines beside a block, how many at least, and the shares of them that are set like the text, start at one edge, and go on in
/// lowercase as running text does.
const MIN_LINES_BESIDE: usize = 2;
const MIN_TEXT_SHARE: f32 = 0.8;
const MIN_CONTINUING_SHARE: f32 = 0.3;
const MIN_WORDS_PER_LINE: f32 = 3.0;
/// Lines of the text follow each other at most this many sizes apart, over the space between two paragraphs…
const MAX_LINE_PITCH_RATIO: f32 = 2.6;
/// …and inside one.
const MAX_PARAGRAPH_PITCH_RATIO: f32 = 1.8;
/// The crossing line starts where the lines beside the block or the block itself do, give or take this many sizes (an indent), and
/// covers this share of the block's width.
const MAX_EDGE_SHIFT_RATIO: f32 = 2.5;
/// The items of a list start further in than the text.
const MAX_INDENT_RATIO: f32 = 4.0;
const MIN_COVERED_SHARE: f32 = 0.6;
/// A line of the text ends at most this many sizes before its edge, which is much of a narrow block.
const MAX_RAG_RATIO: f32 = 3.5;
/// A block on the other side of the text stands at least this many sizes away from it.
const MIN_FAR_GAP_RATIO: f32 = 0.75;
/// So many lines anywhere on the page show that the text is wider than beside the block.
const MIN_WIDER_LINES: usize = 3;
/// So many lines of the text over and under the block, beside other lines, are a column.
const MIN_COLUMN_LINES: usize = 3;
/// In a table with sentences this share of its rows (a name can have two lines) stands beside a line that starts anew, and this share
/// of those lines beside a row.
const MIN_TABLE_ROWS: usize = 2;
const MIN_NAMED_SHARE: f32 = 0.5;
const MIN_LOCKED_SHARE: f32 = 0.6;
/// Lines start at one edge when they start this close to it, in sizes.
const SAME_EDGE_RATIO: f32 = 0.2;
/// The white space around a block, in sizes of the text: lines this far over and under it are still set beside it.
const MAX_SPACE_OVER_RATIO: f32 = 1.2;
const MAX_SPACE_UNDER_RATIO: f32 = 2.5;
/// So many rows and lines beside each other are two things, also when the page has no line over both.
const MIN_ROWS_BESIDE: usize = 4;
/// What stands in a margin is at most this share of the text wide.
const MAX_MARGIN_SHARE: f32 = 0.6;
/// A block in the typeface of the text holds short texts only, and more rows.
const MAX_WORDS_PER_PLAIN_CELL: f32 = 4.0;
const MIN_PLAIN_ROWS: usize = 3;

/// A block with the text around it.
#[derive(Debug, Clone, Copy)]
pub struct BlockBesideText {
    pub bbox: BoundingBox,
    /// The page on the side of the text, between the lines that cross over and under the block.
    text: BoundingBox,
    text_size: f32,
    /// The edge of the text on the side of the block.
    pub edges: Edges,
    /// Pictures without any text of their own.
    pub is_picture: bool,
    /// Pictures, maybe with text of their own.
    pub has_picture: bool,
    /// The text wraps around it.
    pub is_wrapped: bool,
    /// It stands in the margin, and the text goes on over or under it in lines as long as those beside it.
    pub is_in_margin: bool,
}

impl BlockBesideText {
    /// Whether it is read where the lines beside it start. Else its place on the page says when.
    pub fn is_read_beside(&self) -> bool {
        self.is_wrapped || self.is_in_margin
    }

    /// Whether the line is set beside the block, or the `frame` drawn around it.
    pub fn is_beside(&self, frame: &BoundingBox, line: &Line) -> bool {
        self.is_text_beside(frame, line.baseline, line.size) && line.left >= self.text.left && line.right <= self.text.right
    }

    /// Whether the block says where the line starts or ends: also under the block, as long as the lines start where those beside it do.
    pub fn sets_edges_of(&self, frame: &BoundingBox, line: &Line) -> bool {
        let is_level = self.edges.left.is_some_and(|left| (line.left - left).abs() <= line.size * SAME_EDGE_RATIO);
        let is_under = || is_level && line.baseline < frame.top && line.baseline > self.text.bottom && line.size <= self.text_size * MAX_BLOCK_SIZE_RATIO;
        self.is_beside(frame, line) || is_under()
    }

    /// Whether the line is one of its own.
    pub fn has_line(&self, line: &Line) -> bool {
        line.left >= self.bbox.left && line.right <= self.bbox.right && (self.bbox.bottom..=self.bbox.top).contains(&line.baseline)
    }

    /// Whether the run is a part of a line beside the block.
    pub fn has_beside(&self, run: &TextRun) -> bool {
        self.is_text_beside(&self.bbox, run.baseline, run.font_size) && run.bbox.left >= self.text.left && run.bbox.right <= self.text.right
    }

    fn is_text_beside(&self, frame: &BoundingBox, baseline: f32, size: f32) -> bool {
        let (bottom, top) = (frame.bottom - self.text_size * MAX_SPACE_UNDER_RATIO, frame.top + self.text_size * MAX_SPACE_OVER_RATIO);
        // A heading over the paragraph starts before the block.
        let is_text = size <= self.text_size * MAX_BLOCK_SIZE_RATIO;
        is_text && baseline > bottom.max(self.text.bottom) && baseline < top.min(self.text.top)
    }
}

/// The blocks beside the running text of the page. `pieces`: the pieces of the runs from the top; `drawn`: the tables, whose text is not
/// among the runs, and the pictures.
pub fn blocks_beside_text(runs: &[&TextRun], pieces: &[Fragment], drawn: &Drawn<'_>) -> Vec<BlockBesideText> {
    if runs.len() > MAX_RUNS {
        return Vec::new();
    }
    let Some(mut page) = PageItems::of(runs, pieces, drawn) else { return Vec::new() };
    let mut blocks: Vec<BlockBesideText> = Vec::new();
    for _ in 0..MAX_ROUNDS {
        let found = page.find_blocks();
        if found.is_empty() {
            break;
        }
        blocks.extend(found);
    }
    blocks
}

/// What is drawn on the page and can stand beside its text.
#[derive(Default)]
pub struct Drawn<'a> {
    pub tables: &'a [BoundingBox],
    pub pictures: &'a [BoundingBox],
}

/// A text without wide gaps, a drawn table or a picture.
struct Item {
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    baseline: f32,
    size: f32,
    /// Its whole box, as its font claims it.
    bbox: BoundingBox,
    words: usize,
    /// In the typeface and size of the page's running text.
    is_text: bool,
    is_drawn: bool,
    is_picture: bool,
    /// Of a block found before: the text and the other blocks are looked at without it.
    is_taken: bool,
    has_word: bool,
    starts_lowercase: bool,
    ends_sentence: bool,
    first_word_width: f32,
}

impl Item {
    fn middle(&self) -> f32 {
        (self.bottom + self.top) / 2.0
    }

    fn is_on_the_row_of(&self, other: &Self) -> bool {
        (self.baseline - other.baseline).abs() <= self.size.max(other.size) * SAME_ROW_RATIO
    }

    /// Also when the one stands between two lines of the other.
    fn is_beside(&self, other: &Self) -> bool {
        if self.is_drawn || other.is_drawn {
            let shared = self.top.min(other.top) - self.bottom.max(other.bottom);
            return shared >= (self.top - self.bottom).min(other.top - other.bottom) * SAME_ROW_RATIO;
        }
        (self.baseline - other.baseline).abs() <= self.size.max(other.size) * MAX_ROW_SHIFT_RATIO
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Left,
    Right,
}

/// The white space between two neighbours, as far up and down as nothing crosses it.
struct Strip {
    left: f32,
    right: f32,
    /// The items beside it, from the top.
    items: Range<usize>,
}

impl Strip {
    fn side_of(&self, item: &Item) -> Side {
        if item.right <= self.left { Side::Left } else { Side::Right }
    }
}

/// Lines of the text on one height.
struct TextRow {
    left: f32,
    right: f32,
    baseline: f32,
    words: usize,
    is_text: bool,
    starts_lowercase: bool,
    ends_sentence: bool,
    first_word_width: f32,
}

struct PageItems {
    /// From the top.
    items: Vec<Item>,
    /// Those that are text, from the top.
    texts: Vec<usize>,
    /// The size of the page's running text.
    size: f32,
}

impl PageItems {
    fn of(runs: &[&TextRun], pieces: &[Fragment], drawn: &Drawn<'_>) -> Option<Self> {
        let mut styles: HashMap<&str, FontStyle> = HashMap::new();
        for run in runs {
            styles.entry(&run.font_name).or_insert_with(|| FontStyle::parse(&run.font_name));
        }
        let style_of = |run: usize| &styles[runs[run].font_name.as_str()];
        let (family, size) = text_type(pieces, runs, |run| style_of(run).family.as_str())?;
        // The lines of a listing start and end anywhere, and what stands behind them are comments.
        if styles.values().any(|style| style.monospace && style.family == family) {
            return None;
        }
        let of_piece = |piece: &Fragment| {
            let texts = || piece.runs.iter().map(|run| runs[*run].text.as_str());
            Item {
                left: piece.left,
                right: piece.right,
                bottom: piece.baseline - piece.size * DESCENT_RATIO,
                top: piece.baseline + piece.size * ASCENT_RATIO,
                baseline: piece.baseline,
                size: piece.size,
                bbox: piece.runs.iter().map(|run| runs[*run].bbox).reduce(BoundingBox::union).unwrap_or(BoundingBox {
                    left: piece.left,
                    bottom: piece.baseline,
                    right: piece.right,
                    top: piece.baseline,
                }),
                words: texts().map(|text| text.split_whitespace().count()).sum(),
                is_text: (piece.size - size).abs() <= SAME_SIZE && piece.runs.iter().any(|run| style_of(*run).family == family),
                is_drawn: false,
                is_picture: false,
                is_taken: false,
                has_word: has_word(texts()),
                starts_lowercase: texts().next().is_some_and(starts_lowercase),
                ends_sentence: texts().next_back().is_some_and(ends_sentence),
                first_word_width: first_word_width(piece, runs),
            }
        };
        let of_drawn = |bbox: &BoundingBox, is_picture: bool| Item {
            left: bbox.left,
            right: bbox.right,
            bottom: bbox.bottom,
            top: bbox.top,
            baseline: bbox.bottom,
            size,
            bbox: *bbox,
            words: 0,
            is_text: false,
            is_drawn: true,
            is_picture,
            is_taken: false,
            has_word: true,
            starts_lowercase: false,
            ends_sentence: false,
            first_word_width: 0.0,
        };
        let drawn = drawn.tables.iter().map(|table| of_drawn(table, false)).chain(drawn.pictures.iter().map(|picture| of_drawn(picture, true)));
        let mut items: Vec<Item> = pieces.iter().flat_map(|piece| parts_of(piece, runs)).map(|part| of_piece(&part)).chain(drawn).collect();
        items.sort_by(|one, other| other.middle().total_cmp(&one.middle()).then(one.left.total_cmp(&other.left)));
        let texts = (0..items.len()).filter(|index| items[*index].is_text).collect();
        Some(Self { items, texts, size })
    }

    /// The blocks beside the text that are not found yet. One can hide another on the other side of its lines, so this is asked again
    /// after some are found.
    fn find_blocks(&mut self) -> Vec<BlockBesideText> {
        let mut blocks = Vec::new();
        // The strips each thing was looked at beside: the other things of its block would find the same one again.
        let mut seen: HashMap<(Side, usize), Vec<(f32, f32)>> = HashMap::new();
        for (left, right) in self.neighbours() {
            for (side, seed, beside) in [(Side::Right, right, left), (Side::Left, left, right)] {
                let is_between = |(from, to): &(f32, f32)| self.items[left].right <= *from && *to <= self.items[right].left;
                let is_known = seen.get(&(side, seed)).is_some_and(|strips| strips.iter().any(is_between));
                if !self.items[beside].is_text || is_known || self.items[left].is_taken || self.items[right].is_taken {
                    continue;
                }
                let Some(strip) = self.strip_between(left, right) else { continue };
                let members = self.members(&strip, side, seed);
                members.iter().for_each(|member| seen.entry((side, *member)).or_default().push((strip.left, strip.right)));
                if let Some(block) = self.block_of(&strip, side, &members) {
                    let bboxes = if block.is_in_margin { self.around_each_picture(&members) } else { vec![block.bbox] };
                    self.items.iter_mut().filter(|item| holds(&block.bbox, item)).for_each(|item| item.is_taken = true);
                    blocks.extend(bboxes.into_iter().map(|bbox| BlockBesideText { bbox, ..block }));
                }
            }
        }
        blocks
    }

    /// Each two things next to each other on one height, one of them text.
    fn neighbours(&self) -> Vec<(usize, usize)> {
        let level_after = |index: usize| {
            let item = &self.items[index];
            let is_right = move |other: &&usize| {
                **other != index && !self.items[**other].is_taken && self.items[**other].left >= item.right && item.is_beside(&self.items[**other])
            };
            self.near(index).filter(move |other| is_right(&other)).min_by(|one, other| self.items[*one].left.total_cmp(&self.items[*other].left))
        };
        let free = (0..self.items.len()).filter(|index| !self.items[*index].is_taken);
        let pairs = free.filter_map(|index| Some((index, level_after(index)?)));
        pairs.filter(|(left, right)| self.items[*left].is_text || self.items[*right].is_text).collect()
    }

    /// The items that can stand at the height of this one: a few before and after it in height, and what is drawn.
    fn near(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        let item = &self.items[index];
        let reaches = move |other: &Item| other.is_drawn || item.is_drawn || (other.middle() - item.middle()).abs() <= other.size.max(item.size);
        (0..self.items.len()).filter(move |other| reaches(&self.items[*other]))
    }

    fn strip_between(&self, left: usize, right: usize) -> Option<Strip> {
        let mut strip = Strip { left: self.items[left].right, right: self.items[right].left, items: left.min(right)..left.max(right) + 1 };
        let min_width_beside = |item: &Item| if item.is_drawn { 0.0 } else { self.size * MIN_STRIP_RATIO };
        let least = min_width_beside(&self.items[left]).min(min_width_beside(&self.items[right]));
        let text_side = if self.items[left].is_text { Side::Left } else { Side::Right };
        let narrowed = |strip: &Strip, item: &Item| {
            if item.is_taken || item.right <= strip.left || item.left >= strip.right {
                return Some((strip.left, strip.right));
            }
            let min_width = least.min(min_width_beside(item));
            let as_left = Some((item.right.max(strip.left), strip.right)).filter(|(left, right)| right - left >= min_width && item.left < *right);
            let as_right = Some((strip.left, item.left.min(strip.right))).filter(|(left, right)| right - left >= min_width && item.right > *left);
            // Inside the strip it could be of either side: text belongs to the text.
            match text_side == Side::Left && item.is_text || text_side == Side::Right && !item.is_text {
                true => as_left.or(as_right),
                false => as_right.or(as_left),
            }
        };
        for index in strip.items.clone() {
            (strip.left, strip.right) = narrowed(&strip, &self.items[index])?;
        }
        for index in strip.items.end..self.items.len() {
            let Some((left, right)) = narrowed(&strip, &self.items[index]) else { break };
            (strip.left, strip.right, strip.items.end) = (left, right, index + 1);
        }
        for index in (0..strip.items.start).rev() {
            let Some((left, right)) = narrowed(&strip, &self.items[index]) else { break };
            (strip.left, strip.right, strip.items.start) = (left, right, index);
        }
        Some(strip)
    }

    /// The block these things on one side of the strip make, when the text on the other side wraps around it.
    fn block_of(&self, strip: &Strip, side: Side, members: &[usize]) -> Option<BlockBesideText> {
        let block = members.iter().map(|index| &self.items[*index]);
        let (left, right) = block.clone().fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), item| (left.min(item.left), right.max(item.right)));
        let (bottom, top) = block.clone().fold((f32::INFINITY, f32::NEG_INFINITY), |(bottom, top), item| (bottom.min(item.bottom), top.max(item.top)));
        let lines_at = |is_level: &dyn Fn(&Item) -> bool| {
            let is_beside =
                |index: &usize| strip.side_of(&self.items[*index]) != side && is_level(&self.items[*index]) && !self.is_behind_text(strip, side, *index);
            self.rows_of(&strip.items.clone().filter(is_beside).collect::<Vec<_>>())
        };
        let mut lines = lines_at(&|item| (bottom..=top).contains(&item.middle()));
        if lines.len() < MIN_LINES_BESIDE {
            // Two rows can stand between the heights of the lines.
            lines = lines_at(&|item| item.top >= bottom && item.bottom <= top);
        }
        // Another block on the other side of some lines moves their edge there.
        let far: Vec<&Item> = strip.items.clone().filter(|index| self.is_behind_text(strip, side, *index)).map(|index| &self.items[index]).collect();
        let is_beside_far = |line: &TextRow| {
            let is_near =
                |item: &&Item| line.baseline >= item.bottom - self.size * MAX_SPACE_UNDER_RATIO && line.baseline <= item.top + self.size * MAX_SPACE_OVER_RATIO;
            far.iter().any(is_near)
        };
        // Of a few lines most can start a sentence by chance: then the column they stand in tells. The cells of a table never go on.
        let goes_on_in_its_column = || lines.iter().any(|line| line.starts_lowercase) && goes_on_in_lowercase(&lines_at(&|item| item.is_text));
        if !self.is_set_as_text(&lines, |line| side == Side::Right && is_beside_far(line)) || !goes_on_in_lowercase(&lines) && !goes_on_in_its_column() {
            return None;
        }
        let block_rows = self.rows_of(members);
        if !self.is_block(members) {
            return None;
        }
        let edge = if side == Side::Right { lines.iter().map(|line| line.left).fold(f32::INFINITY, f32::min) } else { left };
        // Over and under the other block they start at its edge.
        let far_edge = far.iter().filter(|item| item.top >= bottom && item.bottom <= top).map(|item| item.left).fold(edge, f32::min);
        let runs_over_from = |line: &TextRow, edge: f32| {
            let covered = line.right.min(right) - line.left.max(left);
            let shift = line.left - edge;
            // A block can stand a little further in than the text.
            let min_shift = if side == Side::Right { -MAX_EDGE_SHIFT_RATIO } else { -MAX_CELL_GAP_RATIO };
            let covers = covered >= (right - left) * MIN_COVERED_SHARE || covered > 0.0 && right - line.right <= self.size * MAX_RAG_RATIO;
            covers && (self.size * min_shift..=self.size * MAX_EDGE_SHIFT_RATIO).contains(&shift)
        };
        let runs_over = |line: &TextRow| runs_over_from(line, edge) || far_edge < edge && runs_over_from(line, far_edge);
        let crossing = self.crossing_lines(strip, members, &lines);
        // The last words of the paragraph can stand under a block at its left.
        let starts_under = |crossing: &Crossing| side == Side::Left && crossing.sentence_goes_on && (crossing.line.left - left).abs() <= self.size;
        let is_valid = |crossing: &&Crossing| {
            runs_over(&crossing.line) || side == Side::Right && runs_over_from(&crossing.line, crossing.beside_left) || starts_under(crossing)
        };
        let valid: Vec<&Crossing> = crossing.iter().filter(is_valid).collect();
        let goes_on = valid.iter().any(|crossing| crossing.sentence_goes_on);
        let has_drawn = members.iter().any(|index| self.items[*index].is_drawn);
        // At a drawn table that is its caption.
        let is_plain = !has_drawn && members.iter().filter(|index| self.items[**index].is_text).count() * 2 >= members.len();
        // One by one: the lines of two columns stand on one height too.
        let is_wider_elsewhere = || {
            let texts = self.texts.iter().copied().filter(|index| !self.items[*index].is_taken && members.binary_search(index).is_err());
            !is_plain && texts.filter(|index| self.rows_of(&[*index]).iter().any(runs_over)).take(MIN_WIDER_LINES).count() >= MIN_WIDER_LINES
        };
        let is_apart = has_drawn
            || !is_locked(&block_rows, &lines, self.size, |line| side == Side::Left && is_beside_far(line))
                && (!is_plain || block_rows.len() >= MIN_PLAIN_ROWS);
        // Over or under the block the text goes on beside the other text: two columns, and the block stands in one of them.
        let is_in_a_column = || {
            let is_line = |index: &usize| self.is_free_text(*index) && members.binary_search(index).is_err();
            let (own, beside): (Vec<usize>, Vec<usize>) = strip.items.clone().filter(is_line).partition(|index| strip.side_of(&self.items[*index]) == side);
            let (own, beside) = (self.rows_of(&own), self.rows_of(&beside));
            let has_line_beside = |row: &&TextRow| beside.iter().any(|line| (line.baseline - row.baseline).abs() <= self.size * MAX_PARAGRAPH_PITCH_RATIO);
            own.iter().filter(has_line_beside).take(MIN_COLUMN_LINES).count() >= MIN_COLUMN_LINES
        };
        let is_wrapped = goes_on || is_apart && (!valid.is_empty() || is_wider_elsewhere()) && !is_in_a_column();
        // Nothing shows that the text would be wider without the block, but it is no table and no column either.
        let is_picture = members.iter().all(|index| self.items[*index].is_picture);
        let has_picture = members.iter().any(|index| self.items[*index].is_picture);
        // A picture is no row, however high, and a drawn table one, however many it has.
        let rows_beside = if has_drawn { lines.len() } else { lines.len().min(block_rows.len()) };
        let is_in_margin = !is_wrapped && has_picture && self.passes_by(strip, &lines, &lines_at(&|item| item.is_text), (left, right), (bottom, top));
        let is_only_beside = || is_apart && !is_plain && (!is_picture || is_in_margin) && rows_beside >= MIN_ROWS_BESIDE && !is_in_a_column();
        if !is_wrapped && !is_only_beside() {
            return None;
        }
        let bbox = block.map(|item| item.bbox).reduce(BoundingBox::union)?;
        let around = |index: Option<usize>| index.and_then(|index| self.items.get(index));
        let above = around(strip.items.start.checked_sub(1)).map_or(f32::INFINITY, |item| item.bottom);
        let below = around(Some(strip.items.end)).map_or(f32::NEG_INFINITY, |item| item.top);
        let (text_left, text_right) = if side == Side::Right { (f32::NEG_INFINITY, strip.left) } else { (strip.right, f32::INFINITY) };
        let text = BoundingBox { left: text_left, bottom: below, right: text_right, top: above };
        // Lines far over or under the block can reach further.
        let is_near = |item: &&Item| {
            (bottom - self.size * MAX_SPACE_UNDER_RATIO..=top + self.size * MAX_SPACE_OVER_RATIO).contains(&item.baseline) && strip.side_of(item) != side
        };
        let near = || self.items[strip.items.clone()].iter().filter(|item| item.is_text).filter(is_near);
        let edges = match side {
            Side::Right => Edges { left: None, right: near().map(|item| item.right).reduce(f32::max) },
            Side::Left => Edges { left: near().map(|item| item.left).reduce(f32::min), right: None },
        };
        Some(BlockBesideText { bbox, text, text_size: self.size, edges, is_picture, has_picture, is_wrapped, is_in_margin })
    }

    /// Whether the text goes on past a block in the margin: the block is narrow beside its lines, `column`, all lines on that side of
    /// the strip, starts higher or ends lower, and no line of the page but a title runs into the margin. Two halves of a page, one of them
    /// a picture, are read one after the other.
    fn passes_by(&self, strip: &Strip, lines: &[TextRow], column: &[TextRow], (left, right): (f32, f32), (bottom, top): (f32, f32)) -> bool {
        let text_left = lines.iter().map(|line| line.left).fold(f32::INFINITY, f32::min);
        let text_right = lines.iter().map(|line| line.right).fold(f32::NEG_INFINITY, f32::max);
        let is_past = |line: &TextRow| line.baseline > top + self.size || line.baseline < bottom - self.size;
        let runs_into_margin = |item: &Item| {
            let is_line = item.words >= MIN_TEXT_WORDS && item.size <= self.size * MAX_BLOCK_SIZE_RATIO;
            is_line && item.left < strip.right && item.right > strip.left
        };
        right - left <= (text_right - text_left) * MAX_MARGIN_SHARE && column.iter().any(is_past) && !self.items.iter().any(runs_into_margin)
    }

    /// Photos can stand so close under each other in the margin that they look like one block. Each is read beside its own text: between two
    /// of them the widest white space parts them, and the words there go with the nearer one.
    fn around_each_picture(&self, members: &[usize]) -> Vec<BoundingBox> {
        let mut from_the_top: Vec<&Item> = members.iter().map(|index| &self.items[*index]).collect();
        from_the_top.sort_by(|one, other| other.top.total_cmp(&one.top));
        let mut bboxes: Vec<BoundingBox> = Vec::new();
        let mut start = 0;
        for index in 1..=from_the_top.len() {
            let is_last = index == from_the_top.len();
            let of_block = &from_the_top[start..index];
            let Some(picture) = of_block.iter().position(|item| item.is_picture).filter(|_| is_last || from_the_top[index].is_picture) else { continue };
            let space_over = |lower: &usize| {
                let bottom = of_block.iter().take(*lower).map(|item| item.bottom).fold(f32::INFINITY, f32::min);
                bottom - from_the_top[start + lower].top
            };
            let widest = || (picture + 1..=of_block.len()).max_by(|one, other| space_over(one).total_cmp(&space_over(other)));
            let cut = if is_last { Some(of_block.len()) } else { widest().filter(|cut| space_over(cut) > 0.0) };
            let Some(end) = cut.map(|cut| start + cut) else { continue };
            bboxes.extend(from_the_top[start..end].iter().map(|item| item.bbox).reduce(BoundingBox::union));
            start = end;
        }
        // Letters can claim more room than they take: a text in two boxes would be read twice.
        if bboxes.windows(2).any(|pair| pair[1].top > pair[0].bottom) { bboxes.into_iter().reduce(BoundingBox::union).into_iter().collect() } else { bboxes }
    }

    /// Whether the thing, no line of the text, has such a line between the strip and itself: it is a block of its own on the other side of
    /// the text.
    fn is_behind_text(&self, strip: &Strip, side: Side, index: usize) -> bool {
        let item = &self.items[index];
        if strip.side_of(item) == side || item.is_text && !item.is_taken {
            return false;
        }
        if item.is_taken {
            return true;
        }
        let from = self.texts.partition_point(|text| self.items[*text].middle() > item.top + self.size);
        let near = self.texts[from..].iter().map(|text| &self.items[*text]).take_while(|text| text.middle() >= item.bottom - self.size);
        let gap = self.size * MIN_FAR_GAP_RATIO;
        let mut texts = near.filter(|text| !text.is_taken && strip.side_of(text) != side && text.is_beside(item));
        texts.any(|text| if side == Side::Left { text.right + gap <= item.left } else { item.right + gap <= text.left })
    }

    /// What stands on one side of the strip close to the seed, or to something that does. The text's own lines and headings are no part of
    /// a block, unless a line of the text stands beside them.
    fn members(&self, strip: &Strip, side: Side, seed: usize) -> Vec<usize> {
        let (own, beside): (Vec<usize>, Vec<usize>) =
            strip.items.clone().filter(|index| !self.items[*index].is_taken).partition(|index| strip.side_of(&self.items[*index]) == side);
        let mut members = vec![seed];
        let mut waiting: Vec<usize> = own.into_iter().filter(|index| *index != seed).collect();
        // From the top, as the items are.
        let lines: Vec<f32> = beside.iter().map(|index| &self.items[*index]).filter(|item| item.is_text).map(|item| item.baseline).collect();
        let has_line_beside = |item: &Item| {
            let reach = self.size.max(item.size) * MAX_ROW_SHIFT_RATIO;
            lines.get(lines.partition_point(|line| *line > item.baseline + reach)).is_some_and(|line| *line >= item.baseline - reach)
        };
        waiting.retain(|index| {
            let item = &self.items[*index];
            // The lines of the text start on the left: on the right all in its type is of the block, also under the end of the text.
            let is_own = item.is_drawn || side == Side::Right && item.is_text || !item.is_text && item.size <= self.size * MAX_BLOCK_SIZE_RATIO;
            is_own || has_line_beside(item)
        });
        let mut next = 0;
        while next < members.len() {
            let near = |index: &mut usize| {
                let (one, other) = (&self.items[members[next]], &self.items[*index]);
                let size = one.size.min(other.size);
                let down = one.bottom.max(other.bottom) - one.top.min(other.top);
                let across = one.left.max(other.left) - one.right.min(other.right);
                // The cells of a row belong together, however far apart they stand.
                let is_cell_of_its_row = !other.is_text && one.is_on_the_row_of(other);
                if one.is_picture != other.is_picture {
                    // The strokes of a drawing can end before the place it was given, and its text can be small.
                    return down.max(across) <= self.size * MAX_ROW_GAP_RATIO;
                }
                is_cell_of_its_row || down <= size * MAX_ROW_GAP_RATIO && across <= size * MAX_CELL_GAP_RATIO
            };
            let added: Vec<usize> = waiting.extract_if(.., near).collect();
            members.extend(added);
            next += 1;
        }
        members.sort_unstable();
        members
    }

    /// Items from the top as rows.
    fn rows_of(&self, items: &[usize]) -> Vec<TextRow> {
        let mut rows: Vec<TextRow> = Vec::new();
        for item in items.iter().map(|index| &self.items[*index]) {
            match rows.last_mut().filter(|row| (row.baseline - item.baseline).abs() <= item.size * SAME_ROW_RATIO) {
                Some(row) => {
                    if item.left < row.left {
                        (row.left, row.starts_lowercase, row.first_word_width) = (item.left, item.starts_lowercase, item.first_word_width);
                    }
                    if item.right > row.right {
                        (row.right, row.ends_sentence) = (item.right, item.ends_sentence);
                    }
                    row.words += item.words;
                    row.is_text |= item.is_text;
                }
                None => rows.push(TextRow {
                    left: item.left,
                    right: item.right,
                    baseline: item.baseline,
                    words: item.words,
                    is_text: item.is_text,
                    starts_lowercase: item.starts_lowercase,
                    ends_sentence: item.ends_sentence,
                    first_word_width: item.first_word_width,
                }),
            }
        }
        rows
    }

    /// `is_moved`: whether another thing than the text's edge says where a line starts.
    fn is_set_as_text(&self, lines: &[TextRow], is_moved: impl Fn(&TextRow) -> bool) -> bool {
        let count = lines.len() as f32;
        let share = |test: &dyn Fn(&TextRow) -> bool| lines.iter().filter(|line| test(line)).count() as f32 / count.max(1.0);
        let edge = lines.iter().map(|line| line.left).fold(f32::INFINITY, f32::min);
        let words = lines.iter().map(|line| line.words).sum::<usize>() as f32;
        lines.len() >= MIN_LINES_BESIDE
            && share(&|line| line.is_text) >= MIN_TEXT_SHARE
            && share(&|line| line.left - edge <= self.size * MAX_INDENT_RATIO || is_moved(line)) >= MIN_TEXT_SHARE
            && words >= count * MIN_WORDS_PER_LINE
    }

    /// A drawn table, or rows of words, and no column of the page's text.
    fn is_block(&self, members: &[usize]) -> bool {
        let items = || members.iter().map(|index| &self.items[*index]);
        let plain: Vec<usize> = members.iter().copied().filter(|index| self.items[*index].is_text).collect();
        let lines = self.rows_of(&plain);
        let words = lines.iter().map(|line| line.words).sum::<usize>() as f32;
        let has_drawn = items().any(|item| item.is_drawn);
        // Fewer lines at a table are its caption.
        let has_lines = !has_drawn && plain.len() * 2 >= members.len() || lines.len() >= MIN_COLUMN_LINES;
        let is_text_column = has_lines && (words > plain.len() as f32 * MAX_WORDS_PER_PLAIN_CELL || goes_on_in_lowercase(&lines));
        let worded: Vec<f32> = items().filter(|item| item.has_word).map(|item| item.baseline).collect();
        let worded_rows = worded.chunk_by(|one, other| (one - other).abs() <= self.size * SAME_ROW_RATIO).count();
        !is_text_column && (has_drawn || worded_rows >= MIN_BLOCK_ROWS)
    }

    fn is_free_text(&self, index: usize) -> bool {
        self.items[index].is_text && !self.items[index].is_taken
    }

    /// The lines of the text over the strip, next above and below the lines beside the block.
    fn crossing_lines(&self, strip: &Strip, members: &[usize], lines: &[TextRow]) -> Vec<Crossing> {
        let is_line = |index: &usize| self.is_free_text(*index) && members.binary_search(index).is_err();
        let text = self.rows_of(&strip.items.clone().filter(is_line).collect::<Vec<_>>());
        let row_at = |index: Option<usize>| {
            let item = index.and_then(|index| self.items.get(index)).filter(|item| item.is_text)?;
            let row: Vec<usize> = self.near(index?).filter(|other| self.is_free_text(*other) && self.items[*other].is_on_the_row_of(item)).collect();
            self.rows_of(&row).into_iter().next()
        };
        let (Some(first), Some(last)) = (lines.first(), lines.last()) else { return Vec::new() };
        let follow = |upper: f32, lower: f32| upper - lower <= self.size * MAX_LINE_PITCH_RATIO;
        let same = |one: &TextRow, other: &TextRow| (one.baseline - other.baseline).abs() < f32::EPSILON;
        let mut crossing = Vec::new();
        if let Some(line) = row_at(strip.items.start.checked_sub(1)) {
            let start = text.iter().position(|row| same(row, first)).unwrap_or_default();
            let chain = text[..=start.min(text.len().saturating_sub(1))].iter().rev();
            let mut next = first;
            for row in chain.skip(1).take_while(|row| row.baseline < line.baseline) {
                if !follow(row.baseline, next.baseline) {
                    break;
                }
                next = row;
            }
            if follow(line.baseline, next.baseline) {
                let sentence_goes_on = !line.ends_sentence && next.starts_lowercase && line.baseline - next.baseline <= self.size * MAX_PARAGRAPH_PITCH_RATIO;
                crossing.push(Crossing { sentence_goes_on, beside_left: next.left, line });
            }
        }
        if let Some(line) = row_at(Some(strip.items.end)) {
            let start = text.iter().position(|row| same(row, last)).unwrap_or(text.len());
            let mut next = last;
            for row in text.iter().skip(start + 1).take_while(|row| row.baseline > line.baseline) {
                if !follow(next.baseline, row.baseline) {
                    break;
                }
                next = row;
            }
            if follow(next.baseline, line.baseline) {
                let sentence_goes_on = !next.ends_sentence && line.starts_lowercase && next.baseline - line.baseline <= self.size * MAX_PARAGRAPH_PITCH_RATIO;
                crossing.push(Crossing { sentence_goes_on, beside_left: next.left, line });
            }
        }
        crossing
    }
}

struct Crossing {
    line: TextRow,
    /// Where its neighbour beside the block starts.
    beside_left: f32,
    /// Between this line and that neighbour.
    sentence_goes_on: bool,
}

fn goes_on_in_lowercase(lines: &[TextRow]) -> bool {
    lines.iter().filter(|line| line.starts_lowercase).count() as f32 >= lines.len() as f32 * MIN_CONTINUING_SHARE
}

/// The rows of the block keep to the lines that start anew, where the line above had room for one more word: rows of a table, or terms
/// with their text. `is_cut`: whether another thing than the text's edge says where a line ends.
fn is_locked(block: &[TextRow], lines: &[TextRow], size: f32, is_cut: impl Fn(&TextRow) -> bool) -> bool {
    let level = |one: &TextRow, other: &TextRow| (one.baseline - other.baseline).abs() <= size * SAME_ROW_RATIO;
    let edge = lines.iter().map(|line| line.right).fold(f32::NEG_INFINITY, f32::max);
    let starts_anew = |index: &usize| {
        let has_room_above = |above: usize| !is_cut(&lines[above]) && edge - lines[above].right > lines[*index].first_word_width + size * SAME_ROW_RATIO;
        index.checked_sub(1).is_none_or(has_room_above)
    };
    let starts: Vec<&TextRow> = (0..lines.len()).filter(starts_anew).map(|index| &lines[index]).collect();
    let named = block.iter().filter(|row| starts.iter().any(|line| level(row, line))).count() as f32;
    let locked = starts.iter().filter(|line| block.iter().any(|row| level(row, line))).count() as f32;
    // A name of two lines beside one text is read like a block: before the text.
    starts.len() >= MIN_TABLE_ROWS && named >= block.len() as f32 * MIN_NAMED_SHARE && locked >= starts.len() as f32 * MIN_LOCKED_SHARE
}

/// A caption can come so close to the text beside it that the two look like one text on their row: it is cut where the type changes
/// after white space.
fn parts_of(piece: &Fragment, runs: &[&TextRun]) -> Vec<Fragment> {
    let is_one = |one: &usize, other: &usize| {
        let (one, other) = (runs[*one], runs[*other]);
        let is_same_type = one.font_name == other.font_name && (one.font_size - other.font_size).abs() <= SAME_SIZE;
        is_same_type || other.bbox.left - one.bbox.right < piece.size * MIN_STRIP_RATIO
    };
    let part = |part: &[usize]| {
        let largest = part.iter().map(|run| runs[*run]).max_by(|one, other| one.font_size.total_cmp(&other.font_size))?;
        let edges = part.iter().map(|run| (runs[*run].bbox.left, runs[*run].bbox.right));
        let (left, right) = edges.fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), (from, to)| (left.min(from), right.max(to)));
        Some(Fragment { runs: part.to_vec(), left, right, baseline: largest.baseline, size: largest.font_size })
    };
    piece.runs.chunk_by(is_one).filter_map(part).collect()
}

/// From the average letter of the first text.
fn first_word_width(piece: &Fragment, runs: &[&TextRun]) -> f32 {
    let Some(first) = piece.runs.first().map(|run| runs[*run]) else { return 0.0 };
    let letters = |text: &str| text.chars().count() as f32;
    first.bbox.width() / letters(&first.text).max(1.0) * first.text.split_whitespace().next().map_or(0.0, letters)
}

/// The typeface and size most of the page's running text is set in.
fn text_type<'a>(pieces: &[Fragment], runs: &[&TextRun], family_of: impl Fn(usize) -> &'a str) -> Option<(&'a str, f32)> {
    let mut words: HashMap<(&str, i32), usize> = HashMap::new();
    for piece in pieces {
        let count: usize = piece.runs.iter().map(|run| runs[*run].text.split_whitespace().count()).sum();
        if count >= MIN_TEXT_WORDS {
            *words.entry((family_of(piece.runs[0]), (piece.size / SAME_SIZE).round() as i32)).or_default() += count;
        }
    }
    let ((family, size), _) = words.into_iter().max_by_key(|((family, size), count)| (*count, *size, *family))?;
    Some((family, size as f32 * SAME_SIZE))
}

/// A word, or a number that marks no item of a list.
fn has_word<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    let is_marker = |part: &str| part.ends_with(['.', ')']) && part.chars().count() <= MAX_MARKER_CHARS;
    let is_word = |part: &str| part.split(|character: char| !character.is_alphanumeric()).any(|word| word.chars().count() >= MIN_WORD);
    texts.flat_map(str::split_whitespace).any(|part| is_word(part) && !is_marker(part))
}

fn holds(block: &BoundingBox, item: &Item) -> bool {
    item.left >= block.left && item.right <= block.right && (block.bottom..=block.top).contains(&item.middle())
}
