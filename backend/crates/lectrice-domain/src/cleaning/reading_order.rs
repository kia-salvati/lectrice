//! Rule 0: the order a person reads the page in. The PDF's own drawing order is kept unless the page contradicts it:
//! text columns are read one after the other, and within a column nothing is read before the text right above it or
//! left of it. Boxes that were drawn one by one are read from the left, row by row. Where the page leaves a choice (tables,
//! side notes, labels), the drawing order decides.
//!
//! Every region knows its area of the page. The areas fill the page, so the pictures find their column in them too
//! (`figure_places`).

use std::collections::{BinaryHeap, HashMap};
use std::ops::Range;

use super::fonts::FontStyle;
use super::line_kinds::starts_lowercase;
use super::lines::{BACKTRACK_RATIO, DROP_LETTER_RATIO, SAME_BASELINE_RATIO, is_lowered_smaller, is_raised_smaller};
use crate::pdf::{BoundingBox, TextRun};

/// Comparing every piece of text with every other one is only done up to this many pieces on a page; a page with
/// more is no prose page, and its drawing order is kept.
const MAX_COMPARED_PIECES: usize = 3000;
/// Building the pieces looks at the rows near each run. A broken or hostile page (runs in a type size of a million
/// points, or tens of thousands of runs on one row) is given up after this many looks, and its drawing order is kept.
const MAX_PIECE_LOOKS: usize = 1_500_000;
/// Rows further away than this many points are not looked at, whatever the type size claims.
const MAX_ROW_REACH: i32 = 300;
const MAX_PAGE_NUMBER_DIGITS: usize = 4;
/// Runs of one row closer than this share of their size belong to one piece of text.
const PIECE_GAP_RATIO: f32 = 0.9;
/// The text of a list item starts this close behind its bullet, in sizes of the text.
const MAX_BULLET_GAP_RATIO: f32 = 3.0;
const MAX_BULLET_SIGNS: usize = 3;
/// Text in sizes further apart than this is not one row (a drop letter beside its lines).
const MAX_ROW_SIZE_RATIO: f32 = 1.6;
/// A piece is above another when its baseline is at least this share of the size higher…
const ABOVE_RATIO: f32 = 0.5;
/// …and they overlap sideways by this share of the narrower one.
const MIN_OVERLAP_SHARE: f32 = 0.3;

/// The white space between two text columns, as a share of the text size.
const MIN_GUTTER_RATIO: f32 = 0.6;
/// Left edges closer than this start at the same place.
const EDGE_TOLERANCE: f32 = 2.0;
const MIN_COLUMN_ROWS: usize = 4;
/// On a page that has such columns, a shorter stretch between two full-width texts is split too.
const MIN_BAND_ROWS: usize = 2;
/// Only the most common left edges are tried as the start of a column.
const MAX_GUTTER_CANDIDATES: usize = 24;
/// Rows of a text column mostly fill it…
const FILLED_ROW_SHARE: f32 = 0.6;
const MIN_FILLED_ROWS: f32 = 0.5;
/// …and hold more words than a table cell.
const MIN_ROW_WORDS: f32 = 3.0;
/// Text under both columns is at least this many sizes below the left column's last line.
const MIN_CLEAR_DISTANCE_RATIO: f32 = 1.7;
/// A column narrower than this share of its neighbour is a side note: the drawing order says when it is read.
const PEER_WIDTH_RATIO: f32 = 0.6;
/// Columns drawn row by row alternate on every line; a table drawn cell by cell stays on one side for longer.
const MAX_ROWS_PER_TURN: f32 = 1.5;
/// Rows of running text go on in lowercase; rows of a table start anew.
const MIN_CONTINUING_ROWS: f32 = 0.4;
/// Sides whose rows stand at the same heights in more than this share are a table, whatever order they were drawn in.
const MAX_ALIGNED_SHARE: f32 = 0.5;
/// So many rows of at least so many pieces make a table that the table rules missed.
const MIN_TABLE_ROWS: usize = 3;
const MIN_TABLE_CELLS: usize = 3;

/// Boxes of text stand beside each other when they share this much of the lower one's height…
const MIN_SHARED_HEIGHT: f32 = 0.5;
/// …and the lines of one box are at most this many sizes apart.
const MAX_BOX_PITCH_RATIO: f32 = 3.0;
const MIN_BOX_WORDS: usize = 3;
/// Text reaches this share of its size below its baseline, and this share above it.
const DESCENT_RATIO: f32 = 0.3;
const ASCENT_RATIO: f32 = 0.8;

/// Holds everything, also what stands out over the edge of the page.
const WHOLE_PAGE: BoundingBox = BoundingBox { left: f32::NEG_INFINITY, bottom: f32::NEG_INFINITY, right: f32::INFINITY, top: f32::INFINITY };

/// A column, or the full-width text between columns.
#[derive(Debug, Clone)]
pub struct Region<T> {
    pub content: Vec<T>,
    /// The part of the page it fills, white space and pictures included.
    pub area: BoundingBox,
}

/// The page's runs in reading order, cut into regions. Lines never run from one region into the next.
pub fn reading_regions<'a>(runs: &[&'a TextRun]) -> Vec<Region<&'a TextRun>> {
    let all: Vec<usize> = (0..runs.len()).collect();
    let (number, text) = number_between_columns(runs, &all).map_or((None, all), |(number, text)| (Some(number), text));
    let Some(pieces) = pieces_of(runs, &text).filter(|pieces| pieces.len() <= MAX_COMPARED_PIECES) else {
        return vec![Region { content: runs.to_vec(), area: WHOLE_PAGE }];
    };
    let mut regions = Vec::new();
    split_columns(pieces, WHOLE_PAGE, &mut regions);
    let mut ordered: Vec<Region<&TextRun>> =
        regions.into_iter().map(|Region { content, area }| Region { content: ordered_runs(runs, content), area }).collect();
    ordered.extend(number.map(|number| Region { content: vec![runs[number]], area: runs[number].bbox }));
    ordered
}

/// The page number at the bottom, when it stands in the white space between two columns, and all other runs. Close to the
/// columns' last lines it would join one of them or cut them apart.
fn number_between_columns(runs: &[&TextRun], all: &[usize]) -> Option<(usize, Vec<usize>)> {
    let number = all.iter().copied().min_by(|a, b| {
        let rank = |run: &TextRun| if is_number(run) { run.baseline } else { f32::INFINITY };
        rank(runs[*a]).total_cmp(&rank(runs[*b]))
    })?;
    let run = runs[number];
    let lowest = runs.iter().map(|run| run.baseline).fold(f32::INFINITY, f32::min);
    if !is_number(run) || run.baseline > lowest + run.font_size * MAX_ROW_SIZE_RATIO {
        return None;
    }
    let text: Vec<usize> = all.iter().copied().filter(|index| *index != number).collect();
    let pieces = pieces_of(runs, &text).filter(|pieces| pieces.len() <= MAX_COMPARED_PIECES)?;
    let gutter = find_gutter(&pieces)?;
    let left_end = pieces.iter().filter(|piece| gutter.side(piece) == Side::Left).map(|piece| piece.right).fold(f32::NEG_INFINITY, f32::max);
    let middle = (run.bbox.left + run.bbox.right) / 2.0;
    (left_end < middle && middle < gutter.right).then_some((number, text))
}

fn is_number(run: &TextRun) -> bool {
    let text = run.text.trim();
    !text.is_empty() && text.len() <= MAX_PAGE_NUMBER_DIGITS && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// One to three signs, as bullets are made of; a dash or a bracket is none.
fn is_bullet(text: &str) -> bool {
    let signs = text.trim();
    (1..=MAX_BULLET_SIGNS).contains(&signs.chars().count()) && signs.chars().all(|sign| !sign.is_alphanumeric() && !sign.is_ascii() && !sign.is_whitespace())
}

/// Text on one row without a wide gap.
#[derive(Debug, Clone)]
struct Piece {
    /// Indexes into the page's runs, left to right.
    runs: Vec<usize>,
    left: f32,
    right: f32,
    baseline: f32,
    size: f32,
    words: usize,
    /// Nothing but signs: a bullet, maybe in tiny type.
    is_bullet: bool,
    monospace: bool,
    starts_lowercase: bool,
}

impl Piece {
    fn new(index: usize, run: &TextRun) -> Self {
        Self {
            runs: vec![index],
            left: run.bbox.left,
            right: run.bbox.right,
            baseline: run.baseline,
            size: run.font_size,
            words: run.text.split_whitespace().count(),
            is_bullet: is_bullet(&run.text),
            monospace: FontStyle::parse(&run.font_name).monospace,
            starts_lowercase: starts_lowercase(&run.text),
        }
    }

    fn top(&self) -> f32 {
        self.baseline + self.size * ASCENT_RATIO
    }

    fn bottom(&self) -> f32 {
        self.baseline - self.size * DESCENT_RATIO
    }

    fn first_drawn(&self) -> usize {
        self.runs.iter().copied().min().unwrap_or_default()
    }

    fn last_drawn(&self) -> usize {
        self.runs.iter().copied().max().unwrap_or_default()
    }

    fn continues(&self, run: &TextRun) -> bool {
        let size = self.size.max(run.font_size);
        let raise = run.baseline - self.baseline;
        let same_row = raise.abs() <= size * SAME_BASELINE_RATIO && size <= self.size.min(run.font_size) * MAX_ROW_SIZE_RATIO;
        let beside_drop_letter = size >= self.size.min(run.font_size) * DROP_LETTER_RATIO;
        let superscript = !beside_drop_letter
            && (is_raised_smaller(run.font_size, raise, self.size)
                || is_raised_smaller(self.size, -raise, run.font_size)
                || is_lowered_smaller(run.font_size, -raise, self.size));
        let gap = run.bbox.left - self.right;
        if self.is_bullet && raise.abs() <= size * SAME_BASELINE_RATIO {
            return (0.0..=size * MAX_BULLET_GAP_RATIO).contains(&gap);
        }
        (same_row || superscript) && gap <= size * PIECE_GAP_RATIO && gap >= -size * BACKTRACK_RATIO
    }

    fn push(&mut self, index: usize, run: &TextRun) {
        self.runs.push(index);
        self.right = self.right.max(run.bbox.right);
        self.words += run.text.split_whitespace().count();
        self.is_bullet &= is_bullet(&run.text);
        // The largest run gives the row its baseline.
        if run.font_size > self.size {
            self.size = run.font_size;
            self.baseline = run.baseline;
        }
    }

    fn is_above(&self, other: &Self) -> bool {
        let overlap = self.right.min(other.right) - self.left.max(other.left);
        let narrower = (self.right - self.left).min(other.right - other.left);
        self.baseline - other.baseline > self.size.min(other.size) * ABOVE_RATIO && overlap > 0.0 && overlap >= narrower * MIN_OVERLAP_SHARE
    }

    fn is_left_neighbour_of(&self, other: &Self) -> bool {
        let size = self.size.max(other.size);
        let same_row = (self.baseline - other.baseline).abs() <= size * SAME_BASELINE_RATIO;
        let gap = other.left - self.right;
        same_row && size <= self.size.min(other.size) * MAX_ROW_SIZE_RATIO && gap >= -size * BACKTRACK_RATIO && gap <= size * 2.0 * PIECE_GAP_RATIO
    }
}

/// Text on one row without a wide gap, for other rules that look at rows.
#[derive(Clone)]
pub struct Fragment {
    /// Indexes into the runs it was built from, left to right.
    pub runs: Vec<usize>,
    pub left: f32,
    pub right: f32,
    pub baseline: f32,
    pub size: f32,
}

/// [`fragments`] from the top and the left; none for a page with too many of them.
pub fn fragments_from_the_top(runs: &[&TextRun]) -> Vec<Fragment> {
    let mut pieces = fragments(runs).unwrap_or_default();
    pieces.sort_by(|one, other| other.baseline.total_cmp(&one.baseline).then(one.left.total_cmp(&other.left)));
    pieces
}

/// `None` for a page with too many pieces to compare.
fn fragments(runs: &[&TextRun]) -> Option<Vec<Fragment>> {
    let all: Vec<usize> = (0..runs.len()).collect();
    let pieces = pieces_of(runs, &all).filter(|pieces| pieces.len() <= MAX_COMPARED_PIECES)?;
    Some(pieces.into_iter().map(|Piece { runs, left, right, baseline, size, .. }| Fragment { runs, left, right, baseline, size }).collect())
}

/// Builds pieces from the places of the runs alone, so the order they were drawn in doesn't matter. `None` when the
/// page needs more than `MAX_PIECE_LOOKS`.
fn pieces_of(runs: &[&TextRun], chosen: &[usize]) -> Option<Vec<Piece>> {
    let mut left_to_right: Vec<usize> = chosen.to_vec();
    left_to_right.sort_by(|a, b| runs[*a].bbox.left.total_cmp(&runs[*b].bbox.left));
    let mut pieces: Vec<Piece> = Vec::new();
    // Pieces whose right end may still be reached, by baseline (in points) to look only at near rows.
    let mut by_row: HashMap<i32, Vec<usize>> = HashMap::new();
    let mut looks = 0_usize;
    for index in left_to_right {
        let run = runs[index];
        let reach = (row_key(run.font_size * MAX_ROW_SIZE_RATIO) + 1).clamp(1, MAX_ROW_REACH);
        let row = row_key(run.baseline);
        let mut near = 0_usize;
        let joined = (row - reach..=row + reach)
            .filter_map(|key| by_row.get(&key))
            .flatten()
            .copied()
            .inspect(|_| near += 1)
            .filter(|piece| pieces[*piece].continues(run))
            .max_by(|a, b| pieces[*a].right.total_cmp(&pieces[*b].right));
        looks += near + reach.unsigned_abs() as usize * 2;
        if looks > MAX_PIECE_LOOKS {
            return None;
        }
        match joined {
            Some(piece) => pieces[piece].push(index, run),
            None => {
                by_row.entry(row).or_default().push(pieces.len());
                pieces.push(Piece::new(index, run));
            }
        }
    }
    pieces.sort_by_key(Piece::first_drawn);
    Some(pieces)
}

/// Whole points; a broken PDF's huge or NaN coordinates saturate.
fn row_key(points: f32) -> i32 {
    points.clamp(-1e6, 1e6) as i32
}

// ---- columns ----

/// Splits the pieces at the page's best gutter, again on each side, and pushes the regions in reading order. Text that
/// doesn't stand in columns there stays together, in drawing order.
fn split_columns(pieces: Vec<Piece>, area: BoundingBox, regions: &mut Vec<Region<Piece>>) {
    let Some(gutter) = find_gutter(&pieces) else {
        push_region(pieces, area, regions);
        return;
    };
    let bands = bands(pieces, gutter);
    let last = bands.len() - 1;
    let mut plain = Vec::new();
    // The white space above a band belongs to it.
    let (mut plain_top, mut band_top) = (area.top, area.top);
    for (index, band) in bands.into_iter().enumerate() {
        let band_bottom = if index == last { area.bottom } else { band.lower_edge() };
        match band {
            Band::Columns(Columns { left, right, below }) if columns_kind(&left, &right).is_some() => {
                push_region(std::mem::take(&mut plain), BoundingBox { bottom: band_top, top: plain_top, ..area }, regions);
                let bottom = below.iter().map(Piece::top).reduce(f32::max).unwrap_or(band_bottom);
                let left_end = left.iter().map(|piece| piece.right).fold(f32::NEG_INFINITY, f32::max);
                let middle = (left_end + gutter.right) / 2.0;
                let left = (left, BoundingBox { right: middle, bottom, top: band_top, ..area });
                let right = (right, BoundingBox { left: middle, bottom, top: band_top, ..area });
                let (first, second) = if right_is_read_first(&left.0, &right.0) { (right, left) } else { (left, right) };
                split_columns(first.0, first.1, regions);
                split_columns(second.0, second.1, regions);
                plain = below;
                plain_top = bottom;
            }
            Band::Columns(Columns { left, right, below }) => plain.extend(left.into_iter().chain(right).chain(below)),
            Band::Full(full) => plain.extend(full),
        }
        band_top = band_bottom;
    }
    push_region(plain, BoundingBox { top: plain_top, ..area }, regions);
}

fn push_region(pieces: Vec<Piece>, area: BoundingBox, regions: &mut Vec<Region<Piece>>) {
    if !pieces.is_empty() {
        regions.push(Region { content: pieces, area });
    }
}

#[derive(Debug, Clone, Copy)]
struct Gutter {
    left: f32,
    right: f32,
}

impl Gutter {
    fn side(&self, piece: &Piece) -> Side {
        if piece.right <= self.left {
            Side::Left
        } else if piece.left >= self.right {
            Side::Right
        } else {
            Side::Across
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Across,
}

struct Columns {
    left: Vec<Piece>,
    right: Vec<Piece>,
    /// Short full-width text under both columns (a heading, a last line): it starts at the left but is drawn last.
    below: Vec<Piece>,
}

enum Band {
    Full(Vec<Piece>),
    Columns(Columns),
}

impl Band {
    fn lower_edge(&self) -> f32 {
        let pieces = match self {
            Self::Full(pieces) => [pieces.as_slice(), &[], &[]],
            Self::Columns(Columns { left, right, below }) => [left.as_slice(), right, below],
        };
        pieces.into_iter().flatten().map(Piece::bottom).fold(f32::INFINITY, f32::min)
    }
}

fn find_gutter(pieces: &[Piece]) -> Option<Gutter> {
    let mut edges: HashMap<i32, usize> = HashMap::new();
    for piece in pieces {
        *edges.entry((piece.left / EDGE_TOLERANCE).round() as i32).or_default() += 1;
    }
    // An edge seen once is tried last: the heading of a box that starts left of the box's list.
    let mut edges: Vec<(i32, usize)> = edges.into_iter().collect();
    edges.sort_by_key(|(edge, count)| (std::cmp::Reverse(*count), *edge));
    let size = median_size(pieces)?;
    let candidates = edges.into_iter().take(MAX_GUTTER_CANDIDATES).map(|(edge, _)| {
        let right = edge as f32 * EDGE_TOLERANCE - EDGE_TOLERANCE;
        Gutter { left: right - size * MIN_GUTTER_RATIO + EDGE_TOLERANCE, right }
    });
    candidates.filter_map(|gutter| Some((gutter, column_rows(pieces, gutter)?))).max_by_key(|(_, rows)| *rows).map(|(gutter, _)| gutter)
}

fn median_size(pieces: &[Piece]) -> Option<f32> {
    let mut sizes: Vec<f32> = pieces.iter().map(|piece| piece.size).collect();
    sizes.sort_by(f32::total_cmp);
    sizes.get(sizes.len() / 2).copied()
}

/// How many rows stand side by side at this gutter, or `None` when no part of the page has two columns of text there.
fn column_rows(pieces: &[Piece], gutter: Gutter) -> Option<usize> {
    let rows_side_by_side = bands(pieces.to_vec(), gutter).into_iter().filter_map(|band| match band {
        Band::Columns(Columns { left, right, .. }) => columns_kind(&left, &right),
        Band::Full(_) => None,
    });
    let rows: Vec<usize> = rows_side_by_side.collect();
    rows.iter().any(|rows| *rows >= MIN_COLUMN_ROWS).then(|| rows.iter().sum())
}

/// The number of rows side by side when both sides are text columns, `None` for anything else (a table, a header with a
/// page number on the right).
fn columns_kind(left: &[Piece], right: &[Piece]) -> Option<usize> {
    let (left_rows, right_rows) = (rows_of(left), rows_of(right));
    let rows = left_rows.len().min(right_rows.len());
    let is_text = || is_text_column(&left_rows) && is_text_column(&right_rows) && !is_drawn_like_a_table(left, right, &left_rows, &right_rows);
    let is_columns = rows >= MIN_BAND_ROWS && (is_text() || is_drawn_as_columns(left, right, &left_rows, &right_rows));
    is_columns.then_some(rows)
}

/// Lists, questions and short lines are no running text, but two of them are columns when the PDF draws one whole side before
/// the other, and either their rows don't line up as the rows of a table do, or both have items and lines that go on from the
/// one above (two boxes of wrapped items set alike).
fn is_drawn_as_columns(left: &[Piece], right: &[Piece], left_rows: &[Row], right_rows: &[Row]) -> bool {
    let (left_drawn, right_drawn) = (drawn_span(left), drawn_span(right));
    let one_after_the_other = left_drawn.end <= right_drawn.start || right_drawn.end <= left_drawn.start;
    let lines_up = |row: &Row| left_rows.iter().any(|other| (other.baseline - row.baseline).abs() <= EDGE_TOLERANCE);
    let wraps = |rows: &[Row]| rows.iter().any(|row| row.starts_lowercase) && rows.iter().any(|row| !row.starts_lowercase);
    let apart = share_of(right_rows, lines_up) < MAX_ALIGNED_SHARE || wraps(left_rows) && wraps(right_rows);
    one_after_the_other && left_rows.len().min(right_rows.len()) >= MIN_COLUMN_ROWS && apart
}

/// The first and one past the last drawn run of some pieces.
fn drawn_span(pieces: &[Piece]) -> Range<usize> {
    let first = pieces.iter().map(Piece::first_drawn).min().unwrap_or_default();
    first..pieces.iter().map(Piece::last_drawn).max().map_or(first, |last| last + 1)
}

/// Cuts the page at the text that runs across the gutter.
fn bands(mut pieces: Vec<Piece>, gutter: Gutter) -> Vec<Band> {
    pieces.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    let mut bands = Vec::new();
    let mut open: Vec<Piece> = Vec::new();
    for piece in pieces {
        let is_across = gutter.side(&piece) == Side::Across;
        let open_is_across = open.last().is_some_and(|last| gutter.side(last) == Side::Across);
        if !open.is_empty() && is_across != open_is_across {
            bands.push(close_band(std::mem::take(&mut open), gutter));
        }
        open.push(piece);
    }
    if !open.is_empty() {
        bands.push(close_band(open, gutter));
    }
    bands
}

fn close_band(mut pieces: Vec<Piece>, gutter: Gutter) -> Band {
    pieces.sort_by_key(Piece::first_drawn);
    let (left, right): (Vec<Piece>, Vec<Piece>) = pieces.iter().cloned().partition(|piece| gutter.side(piece) == Side::Left);
    if left.is_empty() || right.is_empty() || gutter.side(&pieces[0]) == Side::Across {
        return Band::Full(pieces);
    }
    let right_end = right.iter().map(|piece| piece.baseline).fold(f32::INFINITY, f32::min);
    let right_drawn = right.iter().map(Piece::last_drawn).max().unwrap_or_default();
    let (below, left) = split_below(left, right_end, right_drawn);
    Band::Columns(Columns { left, right, below })
}

/// Parts the short full-width text under both columns (`below`) from the left column. It is drawn after the right column,
/// under its end, and stands clear of the left column: that column's own last lines follow at line distance.
fn split_below(mut left: Vec<Piece>, right_end: f32, right_drawn: usize) -> (Vec<Piece>, Vec<Piece>) {
    left.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    let stands_clear = |index: usize| {
        let (upper, piece) = (&left[index - 1], &left[index]);
        upper.baseline - piece.baseline > piece.size * MIN_CLEAR_DISTANCE_RATIO
            && piece.baseline < right_end - piece.size * ABOVE_RATIO
            && left[index..].iter().all(|lower| lower.first_drawn() > right_drawn)
    };
    let start = (1..left.len()).find(|index| stands_clear(*index)).unwrap_or(left.len());
    let below = left.split_off(start);
    (below, left)
}

struct Row {
    left: f32,
    right: f32,
    baseline: f32,
    words: usize,
    monospace: bool,
    starts_lowercase: bool,
}

fn rows_of(pieces: &[Piece]) -> Vec<Row> {
    let mut sorted: Vec<&Piece> = pieces.iter().collect();
    sorted.sort_by(|a, b| b.baseline.total_cmp(&a.baseline));
    let mut rows: Vec<Row> = Vec::new();
    for piece in sorted {
        match rows.last_mut() {
            Some(row) if row.baseline - piece.baseline <= piece.size * SAME_BASELINE_RATIO => {
                if piece.left < row.left {
                    row.starts_lowercase = piece.starts_lowercase;
                }
                row.left = row.left.min(piece.left);
                row.right = row.right.max(piece.right);
                row.words += piece.words;
                row.monospace &= piece.monospace;
            }
            _ => rows.push(Row {
                left: piece.left,
                right: piece.right,
                baseline: piece.baseline,
                words: piece.words,
                monospace: piece.monospace,
                starts_lowercase: piece.starts_lowercase,
            }),
        }
    }
    rows
}

fn width_of(rows: &[Row]) -> f32 {
    rows.iter().map(|row| row.right).fold(f32::NEG_INFINITY, f32::max) - rows.iter().map(|row| row.left).fold(f32::INFINITY, f32::min)
}

fn share_of(rows: &[Row], test: impl Fn(&Row) -> bool) -> f32 {
    rows.iter().filter(|row| test(row)).count() as f32 / rows.len().max(1) as f32
}

fn is_text_column(rows: &[Row]) -> bool {
    let width = width_of(rows);
    let words = rows.iter().map(|row| row.words).sum::<usize>() as f32 / rows.len().max(1) as f32;
    let filled = share_of(rows, |row| row.right - row.left >= width * FILLED_ROW_SHARE);
    filled >= MIN_FILLED_ROWS && words >= MIN_ROW_WORDS && share_of(rows, |row| row.monospace) < 0.5
}

/// Columns are drawn one after the other, or row by row with text that runs on from row to row. Anything else that
/// jumps between the two sides is a table, and its drawing order is right.
fn is_drawn_like_a_table(left: &[Piece], right: &[Piece], left_rows: &[Row], right_rows: &[Row]) -> bool {
    let mut drawn: Vec<(usize, Side)> =
        left.iter().map(|piece| (piece.first_drawn(), Side::Left)).chain(right.iter().map(|piece| (piece.first_drawn(), Side::Right))).collect();
    drawn.sort_unstable_by_key(|(index, _)| *index);
    let turns = 1 + drawn.windows(2).filter(|pair| pair[0].1 != pair[1].1).count();
    if turns <= 2 {
        return false;
    }
    let rows_per_turn = (left_rows.len() + right_rows.len()) as f32 / turns as f32;
    let runs_on = |rows: &[Row]| share_of(rows, |row| row.starts_lowercase) >= MIN_CONTINUING_ROWS;
    rows_per_turn > MAX_ROWS_PER_TURN || !runs_on(left_rows) || !runs_on(right_rows)
}

fn right_is_read_first(left: &[Piece], right: &[Piece]) -> bool {
    let (left_width, right_width) = (column_width(left), column_width(right));
    let peers = left_width.min(right_width) >= left_width.max(right_width) * PEER_WIDTH_RATIO;
    let last_right = right.iter().map(Piece::last_drawn).max();
    let first_left = left.iter().map(Piece::first_drawn).min();
    !peers && last_right < first_left
}

/// A side that holds several columns itself is as wide as the widest of them.
fn column_width(pieces: &[Piece]) -> f32 {
    let Some(gutter) = find_gutter(pieces) else { return width_of(&rows_of(pieces)) };
    let width_of_side = |side: Side| {
        let pieces: Vec<Piece> = pieces.iter().filter(|piece| gutter.side(piece) == side).cloned().collect();
        width_of(&rows_of(&pieces))
    };
    width_of_side(Side::Left).max(width_of_side(Side::Right))
}

// ---- order inside one region ----

/// The region's runs in drawing order, unless that reads some text before what stands right above or left of it; then
/// the pieces are put in order, with the drawing order as the tie-break.
fn ordered_runs<'a>(runs: &[&'a TextRun], mut pieces: Vec<Piece>) -> Vec<&'a TextRun> {
    pieces.sort_by_key(Piece::first_drawn);
    let drawn_backwards = in_box_order(&mut pieces);
    let before = |a: &Piece, b: &Piece| a.is_above(b) || a.is_left_neighbour_of(b);
    let contradicted = drawn_backwards
        || pieces
            .iter()
            .enumerate()
            .any(|(index, piece)| piece.runs.windows(2).any(|pair| pair[0] > pair[1]) || pieces[..index].iter().any(|earlier| before(piece, earlier)))
        || has_interleaved_pieces(&pieces);
    let mut indexes: Vec<usize> = if let Some(rows) = contradicted.then(|| table_rows(&pieces)).flatten() {
        rows.into_iter().flat_map(|piece| pieces[piece].runs.clone()).collect()
    } else if contradicted {
        topological(&pieces, before).into_iter().flat_map(|piece| pieces[piece].runs.clone()).collect()
    } else {
        pieces.into_iter().flat_map(|piece| piece.runs).collect()
    };
    if !contradicted {
        indexes.sort_unstable();
    }
    indexes.into_iter().map(|index| runs[index]).collect()
}

/// A table the earlier rules didn't find (text laid over it broke its rows): many rows of three or more pieces. It is read row by
/// row, and inside a row cell by cell from the left, so no cell is read apart from its row. A row starts at each piece in the
/// first column; the widest row gives the columns.
fn table_rows(pieces: &[Piece]) -> Option<Vec<usize>> {
    let mut by_height: Vec<usize> = (0..pieces.len()).collect();
    by_height.sort_by(|one, other| pieces[*other].baseline.total_cmp(&pieces[*one].baseline));
    let same_row = |one: &usize, other: &usize| {
        let (one, other) = (&pieces[*one], &pieces[*other]);
        (one.baseline - other.baseline).abs() <= one.size.max(other.size) * SAME_BASELINE_RATIO
    };
    let bands: Vec<&[usize]> = by_height.chunk_by(same_row).collect();
    let wide: Vec<&&[usize]> = bands.iter().filter(|band| band.len() >= MIN_TABLE_CELLS).collect();
    let in_wide: usize = wide.iter().map(|band| band.len()).sum();
    // Lines of columns of prose go on in lowercase; the cells of a row start anew.
    let going_on = wide.iter().flat_map(|band| band.iter()).filter(|index| pieces[**index].starts_lowercase).count();
    if wide.len() < MIN_TABLE_ROWS || in_wide * 2 < pieces.len() || going_on as f32 >= in_wide as f32 * MIN_CONTINUING_ROWS {
        return None;
    }
    let mut columns: Vec<f32> = wide.iter().max_by_key(|band| band.len())?.iter().map(|index| pieces[*index].left).collect();
    columns.sort_by(f32::total_cmp);
    let column_of = |index: usize| columns.iter().rposition(|left| *left <= pieces[index].left + EDGE_TOLERANCE).unwrap_or_default();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    // A lone text over several columns is no cell: a row of another table, joined before, that lies under this one.
    let spans_columns = |band: &[usize]| {
        let [index] = band else { return false };
        columns.iter().filter(|left| (pieces[*index].left + EDGE_TOLERANCE..pieces[*index].right).contains(*left)).count() >= 2
    };
    for band in bands {
        match rows.last_mut() {
            Some(row) if !band.iter().any(|index| column_of(*index) == 0) && !spans_columns(band) => row.extend_from_slice(band),
            _ => rows.push(band.to_vec()),
        }
    }
    for row in &mut rows {
        row.sort_by(|one, other| column_of(*one).cmp(&column_of(*other)).then(pieces[*other].baseline.total_cmp(&pieces[*one].baseline)));
    }
    Some(rows.concat())
}

/// Text drawn in one go from top to bottom: a text box, a column, or one cell of a table.
struct TextBox {
    pieces: Range<usize>,
    bbox: BoundingBox,
    /// Of its first line.
    line_height: f32,
    words: usize,
}

impl TextBox {
    fn stands_beside(&self, other: &Self) -> bool {
        let shared = self.bbox.top.min(other.bbox.top) - self.bbox.bottom.max(other.bbox.bottom);
        let apart = self.bbox.right <= other.bbox.left || other.bbox.right <= self.bbox.left;
        apart && shared >= self.bbox.height().min(other.bbox.height()) * MIN_SHARED_HEIGHT
    }

    /// By more than a line, and both are more than a number or a sign at the edge.
    fn starts_above(&self, other: &Self) -> bool {
        self.bbox.top - other.bbox.top > other.line_height && self.words.min(other.words) >= MIN_BOX_WORDS
    }

    /// A column beside the body is not the same kind of text: the drawing order says when it is read.
    fn is_peer_of(&self, other: &Self) -> bool {
        let (narrow, wide) = if self.bbox.width() < other.bbox.width() { (self, other) } else { (other, self) };
        wide.pieces.len() < MIN_COLUMN_ROWS || narrow.bbox.width() >= wide.bbox.width() * PEER_WIDTH_RATIO
    }
}

/// Sorts the pieces (in drawing order) into the order of their boxes, row by row and from the left, when a box was drawn before
/// its left neighbour. Says whether it did.
fn in_box_order(pieces: &mut Vec<Piece>) -> bool {
    let boxes = text_boxes(pieces);
    let left_after_right = |later: usize| {
        let left = &boxes[later];
        let is_read_first = |right: &TextBox| left.bbox.right <= right.bbox.left && (left.stands_beside(right) || left.starts_above(right));
        boxes[..later].iter().any(|right| is_read_first(right) && left.is_peer_of(right))
    };
    if !(1..boxes.len()).any(left_after_right) {
        return false;
    }
    let mut waiting: Vec<&TextBox> = boxes.iter().collect();
    waiting.sort_by(|one, other| other.bbox.top.total_cmp(&one.bbox.top));
    let mut sorted: Vec<Piece> = Vec::with_capacity(pieces.len());
    while !waiting.is_empty() {
        let highest = waiting[0];
        let (mut row, below): (Vec<&TextBox>, Vec<&TextBox>) =
            waiting.into_iter().partition(|text_box| std::ptr::eq(*text_box, highest) || text_box.stands_beside(highest));
        row.sort_by(|one, other| one.bbox.left.total_cmp(&other.bbox.left));
        sorted.extend(row.into_iter().flat_map(|text_box| pieces[text_box.pieces.clone()].iter().cloned()));
        waiting = below;
    }
    *pieces = sorted;
    true
}

fn text_boxes(pieces: &[Piece]) -> Vec<TextBox> {
    let mut boxes: Vec<TextBox> = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let bbox = BoundingBox { left: piece.left, bottom: piece.bottom(), right: piece.right, top: piece.top() };
        let goes_on = index.checked_sub(1).map(|previous| &pieces[previous]).is_some_and(|previous| {
            let pitch = previous.baseline - piece.baseline;
            previous.is_above(piece) && pitch <= previous.size.max(piece.size) * MAX_BOX_PITCH_RATIO || previous.is_left_neighbour_of(piece)
        });
        match boxes.last_mut() {
            Some(text_box) if goes_on => {
                *text_box =
                    TextBox { pieces: text_box.pieces.start..index + 1, bbox: text_box.bbox.union(bbox), words: text_box.words + piece.words, ..*text_box }
            }
            _ => boxes.push(TextBox { pieces: index..index + 1, bbox, line_height: bbox.height(), words: piece.words }),
        }
    }
    boxes
}

/// Other text of the region was drawn between the runs of one piece.
fn has_interleaved_pieces(pieces: &[Piece]) -> bool {
    let spans: Vec<Range<usize>> = pieces.iter().map(|piece| piece.first_drawn()..piece.last_drawn()).collect();
    spans.windows(2).any(|pair| pair[1].start < pair[0].end)
}

/// Orders the pieces so each comes after all that must be read `before` it; of those that are ready, the first one in
/// `pieces` is next. Contradictions (a cycle) are broken the same way.
fn topological(pieces: &[Piece], before: impl Fn(&Piece, &Piece) -> bool) -> Vec<usize> {
    let mut waits_for = vec![0_usize; pieces.len()];
    let mut followers: Vec<Vec<usize>> = vec![Vec::new(); pieces.len()];
    for (index, piece) in pieces.iter().enumerate() {
        for (other_index, other) in pieces.iter().enumerate() {
            if index != other_index && before(piece, other) {
                followers[index].push(other_index);
                waits_for[other_index] += 1;
            }
        }
    }
    let mut ready: BinaryHeap<std::cmp::Reverse<usize>> = (0..pieces.len()).filter(|index| waits_for[*index] == 0).map(std::cmp::Reverse).collect();
    let mut placed = vec![false; pieces.len()];
    let mut order = Vec::with_capacity(pieces.len());
    let mut unplaced = 0;
    while order.len() < pieces.len() {
        let next = ready.pop().map(|std::cmp::Reverse(index)| index).unwrap_or_else(|| {
            while placed[unplaced] {
                unplaced += 1;
            }
            unplaced
        });
        if std::mem::replace(&mut placed[next], true) {
            continue;
        }
        order.push(next);
        for follower in &followers[next] {
            waits_for[*follower] -= 1;
            if waits_for[*follower] == 0 && !placed[*follower] {
                ready.push(std::cmp::Reverse(*follower));
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn order(runs: &[TextRun]) -> Vec<Vec<&str>> {
        let references: Vec<&TextRun> = runs.iter().collect();
        reading_regions(&references).into_iter().map(|region| region.content.into_iter().map(|run| run.text.as_str()).collect()).collect()
    }

    /// Two columns of eight rows; each row says which column and row it is.
    fn columns() -> (Vec<TextRun>, Vec<TextRun>) {
        let column = |name: &str, left: f32| {
            (0..8).map(|row| run(&format!("lower case words of {name} row {row}"), left, 600.0 - row as f32 * 12.0, 10.0, "Body")).collect::<Vec<_>>()
        };
        (column("one", 50.0), column("two", 300.0))
    }

    fn names(regions: &[Vec<&str>]) -> Vec<&'static str> {
        regions
            .iter()
            .map(|region| {
                if region.iter().all(|text| text.contains("one")) {
                    "one"
                } else if region.iter().all(|text| text.contains("two")) {
                    "two"
                } else {
                    "mixed"
                }
            })
            .collect()
    }

    #[test]
    fn columns_are_read_one_after_the_other_however_they_are_drawn() {
        let (one, two) = columns();
        let in_turn: Vec<TextRun> = one.iter().cloned().chain(two.iter().cloned()).collect();
        let row_by_row: Vec<TextRun> = one.iter().cloned().zip(two.iter().cloned()).flat_map(|(a, b)| [a, b]).collect();
        let backwards: Vec<TextRun> = in_turn.iter().rev().cloned().collect();
        for drawn in [&in_turn, &row_by_row, &backwards] {
            let regions = order(drawn);
            assert_eq!(names(&regions), ["one", "two"]);
            assert!(regions[0].windows(2).all(|pair| pair[0] < pair[1]), "{regions:?}");
        }
    }

    #[test]
    fn three_columns_drawn_from_the_last_to_the_first_are_read_from_the_first() {
        let column = |name: &str, left: f32| {
            (0..8).map(|row| run(&format!("lower words of {name} row {row}"), left, 600.0 - row as f32 * 12.0, 10.0, "Body")).rev().collect::<Vec<_>>()
        };
        let drawn: Vec<TextRun> = [column("three", 390.0), column("two", 220.0), column("one", 50.0)].concat();
        let regions = order(&drawn);
        let first_rows: Vec<&str> = regions.iter().map(|region| region[0]).collect();
        assert_eq!(first_rows, ["lower words of one row 0", "lower words of two row 0", "lower words of three row 0"]);
    }

    #[test]
    fn full_width_text_separates_the_columns_above_and_below_it() {
        let (one, two) = columns();
        let across = run("a full width line that runs over both of the columns on this page", 50.0, 558.0, 10.0, "Body");
        let mut drawn: Vec<TextRun> = one.into_iter().chain(two).collect();
        for moved in drawn.iter_mut().filter(|moved| moved.baseline < 560.0) {
            moved.baseline -= 12.0;
        }
        drawn.push(across);
        let regions = order(&drawn);
        assert_eq!(names(&regions), ["one", "two", "mixed", "one", "two"]);
    }

    #[test]
    fn a_left_column_that_ends_lower_keeps_its_last_line_and_a_heading_below_comes_last() {
        let (one, two) = columns();
        let last_line = run("one last line", 50.0, 600.0 - 8.0 * 12.0, 10.0, "Body");
        let drawn: Vec<TextRun> = [last_line].into_iter().chain(one).chain(two).rev().collect();
        assert_eq!(names(&order(&drawn)), ["one", "two"]);
        let (one, two) = columns();
        let heading = run("A heading for both", 50.0, 480.0, 10.0, "Body");
        let drawn: Vec<TextRun> = one.into_iter().chain(two).chain([heading]).collect();
        assert_eq!(order(&drawn).last().unwrap(), &["A heading for both"]);
    }

    #[test]
    fn boxes_are_read_from_the_left_and_row_by_row_however_they_are_drawn() {
        let text_box = |name: &str, left: f32, top: f32| [0.0, 12.0].map(|drop| run(&format!("{name} box"), left, top - drop, 10.0, "Body")).to_vec();
        let (a, b, c, d) = (text_box("a", 50.0, 600.0), text_box("b", 250.0, 600.0), text_box("c", 50.0, 500.0), text_box("d", 250.0, 500.0));
        for drawn in [[&b, &a, &d, &c], [&d, &c, &b, &a], [&d, &b, &c, &a]] {
            let runs: Vec<TextRun> = drawn.into_iter().flatten().cloned().collect();
            assert_eq!(order(&runs), [["a box", "a box", "b box", "b box", "c box", "c box", "d box", "d box"]]);
        }
        let as_drawn: Vec<TextRun> = [&a, &c, &b, &d].into_iter().flatten().cloned().collect();
        assert_eq!(order(&as_drawn)[0][2], "c box", "a page that isn't contradicted keeps its drawing order");
    }

    #[test]
    fn the_areas_of_the_regions_fill_the_page() {
        let (one, two) = columns();
        let title = run("A title over both of the columns", 50.0, 640.0, 16.0, "Body");
        let runs: Vec<TextRun> = [title].into_iter().chain(one).chain(two).collect();
        let regions = reading_regions(&runs.iter().collect::<Vec<_>>());
        let area_at = |x: f32, y: f32| {
            let holds = |area: &BoundingBox| (area.left..area.right).contains(&x) && (area.bottom..area.top).contains(&y);
            regions.iter().enumerate().filter(|(_, region)| holds(&region.area)).map(|(index, _)| index).collect::<Vec<_>>()
        };
        assert_eq!([area_at(60.0, 700.0), area_at(60.0, 620.0), area_at(400.0, 620.0), area_at(400.0, 10.0)], [[0], [1], [2], [2]]);
    }

    #[test]
    fn a_page_number_between_the_columns_does_not_cut_their_last_lines() {
        let (one, two) = columns();
        let number = run("7", 290.0, one[7].baseline + 1.0, 9.0, "Body");
        let drawn: Vec<TextRun> = one.into_iter().chain(two).chain([number]).collect();
        let regions = order(&drawn);
        assert_eq!(names(&regions[..2]), ["one", "two"]);
        assert_eq!((regions[0].len(), regions[1].len(), &regions[2]), (8, 8, &vec!["7"]));
    }

    /// Questions with short options, `rows` lines from `top`, every line naming its side.
    fn questions(name: &str, left: f32, top: f32) -> Vec<TextRun> {
        let line = |row: usize| {
            if row.is_multiple_of(5) { format!("{} Which lamp of {name}?", row / 5 + 1) } else { format!("{}. Lamp {name}", ["A", "B", "C", "D"][row % 5 - 1]) }
        };
        (0..10).map(|row| run(&line(row), left, top - row as f32 * 13.5, 10.0, "Body")).collect()
    }

    #[test]
    fn short_lines_drawn_one_column_after_the_other_are_two_columns() {
        let drawn: Vec<TextRun> = questions("one", 50.0, 600.0).into_iter().chain(questions("two", 300.0, 606.0)).collect();
        assert_eq!(names(&order(&drawn)), ["one", "two"]);
    }

    #[test]
    fn two_boxes_set_alike_with_wrapped_items_are_read_box_by_box() {
        let side = |name: &str, left: f32| {
            let mut runs = vec![run(&format!("Box {name}"), left - 30.0, 640.0, 17.5, "Body")];
            for (row, text) in ["First item of {} goes", "on here", "Second item of {}", "Third item of {} goes", "on too"].iter().enumerate() {
                runs.push(run(&text.replace("{}", name), left, 600.0 - row as f32 * 20.0, 15.0, "Body"));
            }
            runs
        };
        let drawn: Vec<TextRun> = side("one", 90.0).into_iter().chain(side("two", 480.0)).collect();
        let regions = order(&drawn);
        assert_eq!(regions.len(), 2, "{regions:?}");
        assert!(regions[0].iter().all(|text| text.contains("one") || text.starts_with("on")) && regions[1][0] == "Box two", "{regions:?}");
    }

    #[test]
    fn a_table_drawn_row_by_row_stays_as_drawn() {
        let rows = (0..8).flat_map(|row| {
            let baseline = 600.0 - row as f32 * 12.0;
            [run(&format!("Name of the thing {row}"), 50.0, baseline, 10.0, "Body"), run(&format!("What the thing does {row}"), 300.0, baseline, 10.0, "Body")]
        });
        let drawn: Vec<TextRun> = rows.collect();
        let expected: Vec<&str> = drawn.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(order(&drawn), [expected]);
    }

    #[test]
    fn lines_drawn_bottom_up_and_words_drawn_at_random_are_put_in_order() {
        let words = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];
        let at = |index: usize| run(words[index], 50.0 + (index % 3) as f32 * 31.0, 600.0 - (index / 3) as f32 * 12.0, 10.0, "Body");
        let drawn = [at(4), at(2), at(0), at(5), at(1), at(3)];
        assert_eq!(order(&drawn), [words]);
    }

    #[test]
    fn a_drop_letter_and_a_side_label_keep_their_place() {
        let drawn = [
            run("O", 50.0, 576.0, 40.0, "Body"),
            run("nce upon a time there was", 80.0, 600.0, 10.0, "Body"),
            run("a lamp by the river that", 80.0, 588.0, 10.0, "Body"),
            run("burned all night", 80.0, 576.0, 10.0, "Body"),
        ];
        let expected: Vec<&str> = drawn.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(order(&drawn), [expected]);
    }

    /// Both pages once kept the cleaner busy for hours: every run looked at two million rows, or at every run before it.
    #[test]
    fn a_page_built_to_be_slow_keeps_its_drawing_order() {
        let huge_type: Vec<TextRun> = (0..20_000).map(|index| run("w", (index % 300) as f32 * 2.0, (index / 300) as f32, 1e6, "Body")).collect();
        let one_row: Vec<TextRun> = (0..60_000).rev().map(|index| run("w", index as f32 * 3.0, 500.0, 1.0, "Body")).collect();
        for runs in [huge_type, one_row] {
            let started = std::time::Instant::now();
            let regions = order(&runs);
            assert_eq!((regions.len(), regions[0].len()), (1, runs.len()));
            assert!(started.elapsed() < std::time::Duration::from_secs(20), "{:?}", started.elapsed());
        }
    }

    /// A table whose rows a text laid over it cut apart: each cell was a piece of its own, read one by one.
    #[test]
    fn a_table_the_table_rules_missed_is_read_row_by_row() {
        let mut drawn = Vec::new();
        for row in 0..4 {
            let baseline = 600.0 - row as f32 * 30.0;
            drawn.push(run(&format!("Name {row}"), 50.0, baseline, 8.0, "Body"));
            drawn.push(run(&format!("Kind {row}"), 120.0, baseline, 8.0, "Body"));
            drawn.push(run(&format!("Speed {row}"), 190.0, baseline, 8.0, "Body"));
            drawn.push(run(&format!("Note {row} that wraps"), 260.0, baseline - 4.0, 8.0, "Body"));
            drawn.push(run(&format!("onto a second line {row}"), 260.0, baseline - 14.0, 8.0, "Body"));
        }
        drawn.swap(1, 7);
        let read: Vec<&str> = order(&drawn).concat();
        let rows: Vec<char> = read.iter().filter_map(|text| text.chars().find(char::is_ascii_digit)).collect();
        assert_eq!(rows, "00000111112222233333".chars().collect::<Vec<_>>(), "{read:?}");
    }
}
