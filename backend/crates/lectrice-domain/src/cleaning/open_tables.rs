//! Tables without lines between their columns. The white space that runs down between the columns says which cell each text is
//! in, and the first column says where a row starts. Each row becomes one line, like the rows of a drawn grid (`grids`).
//!
//! Looks for them where nothing else can be meant: between horizontal rules of one width, or in rows that were drawn one after
//! the other and start at the same places.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::fonts::FontStyle;
use super::grids::{GridTable, cell_text, cut_at, is_part_of_a_figure};
use super::line_kinds::{ends_sentence, is_figure_caption, is_table_caption, item_number, starts_lowercase};
use super::reading_order::{Fragment, fragments_from_the_top};
use super::table_edges::take_rows_like_theirs;
use super::table_headers::row_over;
use super::tables::{CELL_SEPARATOR, MAX_COLUMNS};
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, TextRun};

/// `2.3`, `4.1.2`: the number of a clause, which makes a list, unless a third column stands beside its text. Addresses (`10.1.1.1`) and
/// versions have more parts or digits.
static CLAUSE_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,2}(\.\d{1,2}){1,2}\.?$").expect("valid regex"));

/// More text than this on a page is no page with a table.
const MAX_RUNS: usize = 3_000;
const MAX_RULES: usize = 200;
const MAX_RULE_HEIGHT: f32 = 2.5;
/// Pieces drawn over each other are one rule when their heights differ by no more than this.
const SAME_RULE: f32 = 0.8;
const MIN_RULE_WIDTH: f32 = 100.0;
const MIN_CELL_WIDTH: f32 = 8.0;
/// Rules of one table start and end at the same places, give or take this many points.
const SAME_EDGE: f32 = 4.0;
/// Cells of one column start this close to each other.
pub(super) const SAME_LEFT: f32 = 3.0;
/// The white space between two columns, as a share of the text size.
const MIN_GUTTER_RATIO: f32 = 0.9;
/// Rows of an open table are at most this many sizes apart.
const MAX_ROW_PITCH_RATIO: f32 = 3.5;
/// The rows under a ruled header stand at most this many sizes under each other, and a header is at most this many sizes high.
const MAX_HEADED_ROW_PITCH_RATIO: f32 = 6.0;
const MAX_HEADER_HEIGHT_RATIO: f32 = 7.0;
/// A rule that starts this close to the edge of the page is cut there.
const PAGE_EDGE: f32 = 0.5;
/// A line this close under the one above it, in sizes, may be the second line of the same cell.
const MAX_CELL_PITCH_RATIO: f32 = 1.5;
const MIN_RULED_ROWS: usize = 2;
/// A table with fewer rules than this has them around its header and at its end only.
const MIN_ROW_RULES: usize = 4;
const MIN_OPEN_ROWS: usize = 3;
/// A heading between two rules ends the table above it: its type is at least this many times the page's usual size.
const MIN_HEADING_SIZE_RATIO: f32 = 1.5;
const MIN_LONE_HEADING_RATIO: f32 = 1.15;
/// A header between rules has at least this many cells, each of at most this many lines.
const MIN_HEADER_CELLS: usize = 3;
const MAX_HEADER_CELL_LINES: usize = 4;
/// Most rows of a table fill more than one column.
const MIN_FULL_ROW_SHARE: f32 = 0.6;
/// The first column names things; more words than this in most of its cells are running text.
const MAX_NAME_WORDS: usize = 5;
/// A name over two lines has at most so many.
const MAX_LONG_NAME_WORDS: usize = 8;
/// The text of a numbered list starts at most this many sizes right of its number.
const MAX_LIST_INDENT_RATIO: f32 = 4.0;
/// Cells that start in lowercase with so many words go on from the line above: two columns of text.
const MIN_PROSE_WORDS: usize = 3;
const MAX_PROSE_SHARE: f32 = 0.3;
const MIN_LISTED_SHARE: f32 = 0.5;
/// A column starts at the same place in this share of the lines, and at most this share of them runs over its start.
const MIN_START_SHARE: f32 = 0.3;
const MAX_CROSSING_SHARE: f32 = 0.25;
const ASCENT_RATIO: f32 = 0.8;
const DESCENT_RATIO: f32 = 0.3;

/// The page's open tables, and the runs that are in none of them.
pub fn take_open_tables<'a>(runs: Vec<&'a TextRun>, graphics: &[&PageGraphic]) -> (Vec<GridTable>, Vec<&'a TextRun>) {
    if runs.len() > MAX_RUNS {
        return (Vec::new(), runs);
    }
    let mut left = runs;
    let mut tables = Vec::new();
    for Ruled { zone, borders, rules } in ruled_zones(graphics, &left) {
        let zone = row_over(&zone, &left).map_or(zone, |row| BoundingBox { top: row.baseline + row.size * ASCENT_RATIO, ..zone });
        let zone = with_open_end(zone, &left);
        let (inside, outside): (Vec<&TextRun>, Vec<&TextRun>) = left.iter().copied().partition(|run| stands_in(&zone, run));
        // A row of labelled boxes under a figure's caption has edges like rules too.
        if inside.iter().map(|run| run.bbox).reduce(BoundingBox::union).is_some_and(|bbox| is_part_of_a_figure(&bbox, &inside, &outside)) {
            continue;
        }
        // Where the page cuts the rules, some of their joints are missing.
        let borders = if zone.left <= PAGE_EDGE { Vec::new() } else { borders };
        let table = OpenTable::ruled(&inside, &borders).or_else(|| OpenTable::under_header(&inside, &borders));
        if let Some(table) = table.and_then(|table| table.with_rows_between(&rules).rows(Some(zone))) {
            tables.push(table);
            left = outside;
        }
    }
    for stretch in aligned_stretches(&left) {
        let (inside, outside): (Vec<&TextRun>, Vec<&TextRun>) = left.iter().copied().partition(|run| stretch.iter().any(|one| std::ptr::eq(*one, *run)));
        let in_rows = drawn_row_by_row(&inside);
        let bbox = inside.iter().map(|run| run.bbox).reduce(BoundingBox::union);
        if bbox.is_some_and(|bbox| is_part_of_a_figure(&bbox, &inside, &outside)) || holds_a_paragraph(&inside, &outside) {
            continue;
        }
        let last = tables.len();
        if let Some(table) =
            OpenTable::found(&inside, [gutters(&inside), starts_of_cells(&inside)], MIN_OPEN_ROWS).filter(|_| in_rows).and_then(|table| table.rows(None))
        {
            tables.push(table);
            left = take_rows_like_theirs(&mut tables[last], outside);
        }
    }
    (tables, left)
}

/// A table that goes on on the next page, or has no rule at its end: only its header stands between two rules, and the rows follow
/// under the last one, each text inside one of the header's columns.
fn with_open_end(zone: BoundingBox, runs: &[&TextRun]) -> BoundingBox {
    let of_zone = |run: &&&TextRun| stands_in(&BoundingBox { bottom: f32::NEG_INFINITY, ..zone }, run);
    let (header, below): (Vec<&TextRun>, Vec<&TextRun>) = runs.iter().filter(of_zone).copied().partition(|run| run.baseline >= zone.bottom);
    let size = header.iter().map(|run| run.font_size).fold(0.0, f32::max);
    if zone.height() > size * MAX_HEADER_HEIGHT_RATIO {
        return zone;
    }
    let mut lefts: Vec<f32> = header.iter().filter(|run| !run.text.trim().is_empty()).map(|run| run.bbox.left).collect();
    lefts.sort_by(f32::total_cmp);
    let columns: Vec<f32> = lefts.chunk_by(|one, other| other - one <= SAME_LEFT).map(|column| column[0]).collect();
    if columns.len() < 2 {
        return zone;
    }
    let pieces = fragments_from_the_top(&below);
    let column_of = |piece: &Fragment| columns.iter().rposition(|left| *left <= piece.left + SAME_LEFT);
    let stands_in_one = |piece: &Fragment| column_of(piece).is_some_and(|column| columns.get(column + 1).is_none_or(|next| piece.right < *next));
    let mut end = zone.bottom;
    let rows: Vec<&[Fragment]> = pieces.chunk_by(|one, other| (one.baseline - other.baseline).abs() <= one.size * DESCENT_RATIO).collect();
    for (index, row) in rows.iter().enumerate() {
        let first = &row[0];
        // A name can stand a little above or below the cells of its row.
        let has_cells_near = || {
            let near = [index.checked_sub(1), Some(index + 1)].into_iter().flatten().filter_map(|near| rows.get(near));
            near.into_iter().any(|near| {
                (near[0].baseline - first.baseline).abs() <= first.size * MAX_CELL_PITCH_RATIO && column_of(&near[0]).is_some_and(|column| column > 0)
            })
        };
        let is_row = row.len() >= 2 || column_of(first).is_some_and(|column| column > 0) || has_cells_near();
        if end - first.baseline > first.size * MAX_HEADED_ROW_PITCH_RATIO || !is_row || !row.iter().all(stands_in_one) {
            break;
        }
        end = first.baseline;
    }
    BoundingBox { bottom: end.min(zone.bottom), ..zone }
}

/// Rules are cut at the edge of the page, but text that runs over it is not.
pub(super) fn stands_in(zone: &BoundingBox, run: &TextRun) -> bool {
    let is_cut = zone.left <= PAGE_EDGE;
    (is_cut || run.bbox.left >= zone.left - SAME_EDGE) && run.bbox.right <= zone.right + SAME_EDGE && (zone.bottom..=zone.top).contains(&run.baseline)
}

/// The space between the first and the last of the rules that start and end at the same places and have no other rule between.
struct Ruled {
    zone: BoundingBox,
    /// Where its rules are joined: the borders between its columns.
    borders: Vec<f32>,
    /// The heights of its rules, from the top.
    rules: Vec<f32>,
}

/// A caption or a heading between two rules starts the next table.
fn ruled_zones(graphics: &[&PageGraphic], runs: &[&TextRun]) -> Vec<Ruled> {
    let is_flat = |graphic: &&&PageGraphic| graphic.kind == GraphicKind::Straight && graphic.bbox.height() <= MAX_RULE_HEIGHT;
    let mut pieces: Vec<BoundingBox> = graphics.iter().filter(is_flat).map(|graphic| graphic.bbox).take(MAX_RULES).collect();
    pieces.sort_by(|one, other| other.top.round().total_cmp(&one.top.round()).then(one.left.total_cmp(&other.left)));
    // Word processors draw a rule cell by cell.
    let mut rules: Vec<BoundingBox> = Vec::new();
    let mut joints: Vec<(f32, f32)> = Vec::new();
    for piece in pieces {
        match rules.last_mut() {
            // The end of one table can lie over the start of the next: a rule a little lower that starts inside this one is another.
            Some(rule)
                if (rule.top - piece.top).abs() <= MAX_RULE_HEIGHT
                    && piece.left - rule.right <= SAME_EDGE
                    && piece.left >= rule.left
                    && (rule.right - piece.left <= SAME_EDGE || rule.top - piece.top <= SAME_RULE) =>
            {
                // The tiny piece where two cells meet is no cell.
                if piece.width() > MIN_CELL_WIDTH && rule.width() > MIN_CELL_WIDTH {
                    joints.push((piece.left, piece.top));
                }
                *rule = rule.union(piece);
            }
            _ => rules.push(piece),
        }
    }
    rules.retain(|rule| rule.width() >= MIN_RULE_WIDTH);
    // So does a heading: type much larger than most of the page's.
    let mut sizes: Vec<f32> = runs.iter().map(|run| run.font_size).collect();
    sizes.sort_by(f32::total_cmp);
    let usual = sizes.get(sizes.len() / 2).copied().unwrap_or(f32::INFINITY);
    let starts_a_table = |run: &&&TextRun| is_table_caption(&run.text) || is_figure_caption(&run.text) || run.font_size >= usual * MIN_HEADING_SIZE_RATIO;
    let captions: Vec<f32> = runs.iter().filter(starts_a_table).map(|run| run.baseline).collect();
    let mut zones: Vec<(BoundingBox, Vec<f32>)> = Vec::new();
    for rule in rules {
        let goes_on = |zone: &BoundingBox| {
            let same_edges = (zone.left - rule.left).abs() <= SAME_EDGE && (zone.right - rule.right).abs() <= SAME_EDGE;
            same_edges && !captions.iter().any(|caption| (rule.top..zone.bottom).contains(caption))
        };
        match zones.last_mut() {
            Some((zone, rules)) if goes_on(zone) => {
                *zone = zone.union(rule);
                rules.push(rule.top);
            }
            _ => zones.push((rule, vec![rule.top])),
        }
    }
    let borders_of = |zone: &BoundingBox, rules: usize| {
        let mut at: Vec<f32> = joints.iter().filter(|(_, y)| (zone.bottom - 1.0..=zone.top + 1.0).contains(y)).map(|(x, _)| *x).collect();
        at.sort_by(f32::total_cmp);
        let groups = at.chunk_by(|one, other| other - one <= SAME_LEFT).filter(|group| group.len() * 2 >= rules);
        groups.map(|group| group[0]).collect()
    };
    let zones = zones.into_iter().filter(|(_, rules)| rules.len() >= 2);
    zones.map(|(zone, rules)| Ruled { zone, borders: borders_of(&zone, rules.len()), rules }).collect()
}

/// Stretches of rows, from the top, in which every text starts in a column of the first row that has several.
fn aligned_stretches<'a>(runs: &[&'a TextRun]) -> Vec<Vec<&'a TextRun>> {
    let pieces = fragments_from_the_top(runs);
    let rows: Vec<&[Fragment]> = pieces.chunk_by(|one, other| (one.baseline - other.baseline).abs() <= one.size * DESCENT_RATIO).collect();
    let mut stretches = Vec::new();
    let mut start = 0;
    while start < rows.len() {
        let columns: Vec<f32> = rows[start].iter().map(|piece| piece.left).collect();
        let fits = |row: &[Fragment]| {
            let is_aligned = |piece: &Fragment| columns.iter().any(|left| (piece.left - left).abs() <= SAME_LEFT);
            (row.len() > 1 || is_aligned(&row[0]))
                && row.iter().all(|piece| {
                    let column = columns.iter().rposition(|left| *left <= piece.left + SAME_LEFT);
                    let end = column.and_then(|column| columns.get(column + 1)).copied().unwrap_or(f32::INFINITY);
                    column.is_some_and(|column| column > 0 || piece.left - columns[0] <= SAME_LEFT) && piece.right < end
                })
        };
        let goes_on = |index: &usize| {
            let (upper, lower) = (&rows[index - 1][0], &rows[*index][0]);
            let is_caption = runs.get(lower.runs[0]).is_some_and(|run| is_table_caption(&run.text) || is_figure_caption(&run.text));
            // A lone text in larger type is the heading under the table.
            let is_heading = rows[*index].len() == 1 && lower.size >= upper.size * MIN_LONE_HEADING_RATIO;
            upper.baseline - lower.baseline <= upper.size.max(lower.size) * MAX_ROW_PITCH_RATIO && !is_caption && !is_heading && fits(rows[*index])
        };
        let end = if columns.len() < 2 { start + 1 } else { (start + 1..rows.len()).find(|index| !goes_on(index)).unwrap_or(rows.len()) };
        // A row under the stretch that starts like it and holds several texts, but doesn't fit, makes the columns uncertain.
        let has_odd_row = rows.get(end).is_some_and(|row| {
            let pitch = rows[end - 1][0].baseline - row[0].baseline;
            row.len() >= 2 && pitch <= row[0].size * MAX_ROW_PITCH_RATIO && (row[0].left - columns[0]).abs() <= SAME_LEFT
        });
        if end - start >= MIN_OPEN_ROWS && !has_odd_row {
            stretches.push(rows[start..end].iter().copied().flatten().flat_map(|piece| piece.runs.iter().map(|index| runs[*index])).collect());
        }
        start = end;
    }
    stretches
}

/// The sentence of a cell goes on in a line over several columns right under the last row, or comes from one right above the first:
/// the lines of a paragraph beside a block that wasn't told from them (`beside_text`). Without a table they are at least read whole.
fn holds_a_paragraph(inside: &[&TextRun], outside: &[&TextRun]) -> bool {
    let baselines = || inside.iter().map(|run| run.baseline);
    let (lowest, highest) = (baselines().fold(f32::INFINITY, f32::min), baselines().fold(f32::NEG_INFINITY, f32::max));
    let is_at = |run: &&&TextRun, baseline: f32| (run.baseline - baseline).abs() <= run.font_size * DESCENT_RATIO;
    let goes_on = |cell: &TextRun, line: &TextRun, distance: f32| {
        let size = cell.font_size;
        let is_wider = line.bbox.left < cell.bbox.left - size && line.bbox.right > cell.bbox.left
            || line.bbox.left <= cell.bbox.left && line.bbox.right > cell.bbox.right + size;
        cell.font_name == line.font_name && (line.font_size - size).abs() < f32::EPSILON && is_wider && (0.0..=size * MAX_CELL_PITCH_RATIO).contains(&distance)
    };
    let sentence = |upper: &TextRun, lower: &TextRun| {
        !ends_sentence(&upper.text) && starts_lowercase(&lower.text) && lower.text.split_whitespace().count() >= MIN_PROSE_WORDS
    };
    let under = inside
        .iter()
        .filter(|run| is_at(run, lowest))
        .any(|cell| outside.iter().any(|line| goes_on(cell, line, cell.baseline - line.baseline) && sentence(cell, line)));
    let over = || {
        inside
            .iter()
            .filter(|run| is_at(run, highest))
            .any(|cell| outside.iter().any(|line| goes_on(cell, line, line.baseline - cell.baseline) && sentence(line, cell)))
    };
    under || over()
}

/// Columns of running text are drawn one after the other, a table mostly row by row.
fn drawn_row_by_row(runs: &[&TextRun]) -> bool {
    let left = runs.iter().map(|run| run.bbox.left).fold(f32::INFINITY, f32::min);
    let turns = runs.windows(2).filter(|pair| pair[1].bbox.left - left <= SAME_LEFT && pair[0].bbox.left - left > SAME_LEFT).count();
    turns + 1 >= MIN_OPEN_ROWS
}

struct OpenTable {
    fragments: Vec<(TextRun, usize)>,
    /// The baselines of the first column's cells, from the top: each starts a row.
    row_starts: Vec<f32>,
    columns: usize,
}

impl OpenTable {
    /// Between rules: the joints of the rules say where the columns are, else the places where most rows start a cell, else the white
    /// space between them.
    fn ruled(runs: &[&TextRun], joints: &[f32]) -> Option<Self> {
        Self::found(runs, [Some(joints.to_vec()).filter(|joints| !joints.is_empty()), starts_of_cells(runs), gutters(runs)], MIN_RULED_ROWS)
    }

    /// Between rules, a header of three or more cells, each a few lines (`Number of` over `Subnets`) that may start above the
    /// first name, with rows under it that hold their names only (a table to fill in), or no rows at all.
    fn under_header(runs: &[&TextRun], joints: &[f32]) -> Option<Self> {
        let ways = [starts_of_cells(runs), gutters(runs), Some(joints.to_vec()).filter(|joints| !joints.is_empty())];
        ways.into_iter().flatten().find_map(|borders| {
            if runs.iter().any(|run| FontStyle::parse(&run.font_name).monospace) || !(MIN_HEADER_CELLS..=MAX_COLUMNS).contains(&(borders.len() + 1)) {
                return None;
            }
            let cut: Vec<TextRun> = runs.iter().flat_map(|run| cut_at(run, &borders)).collect();
            let column_of = |run: &TextRun| borders.iter().filter(|border| **border <= run.bbox.left + SAME_LEFT).count();
            let mut fragments: Vec<(TextRun, usize)> = cut.into_iter().map(|run| (column_of(&run), run)).map(|(column, run)| (run, column)).collect();
            fragments.sort_by(|(one, _), (other, _)| other.baseline.total_cmp(&one.baseline));
            let mut row_starts = row_starts(&fragments);
            *row_starts.first_mut()? = fragments.first()?.0.baseline;
            let table = Self { fragments, row_starts, columns: borders.len() + 1 };
            let cells = table.cells()?;
            let header = &cells[0];
            let is_header = header.iter().all(|cell| (1..=MAX_HEADER_CELL_LINES).contains(&cell.len()));
            (is_header && table.has_names()).then_some(table)
        })
    }

    /// The table with the first borders that make one.
    fn found<const WAYS: usize>(runs: &[&TextRun], borders: [Option<Vec<f32>>; WAYS], min_rows: usize) -> Option<Self> {
        borders.into_iter().flatten().find_map(|borders| Self::of(runs, &borders, min_rows))
    }

    /// `borders`: where the columns after the first start.
    fn of(runs: &[&TextRun], borders: &[f32], min_rows: usize) -> Option<Self> {
        if borders.len() >= MAX_COLUMNS || runs.iter().any(|run| FontStyle::parse(&run.font_name).monospace) {
            return None;
        }
        let cut: Vec<TextRun> = runs.iter().flat_map(|run| cut_at(run, borders)).collect();
        let column_of = |run: &TextRun| borders.iter().filter(|border| **border <= run.bbox.left + SAME_LEFT).count();
        let mut fragments: Vec<(TextRun, usize)> = cut.into_iter().map(|run| (column_of(&run), run)).map(|(column, run)| (run, column)).collect();
        fragments.sort_by(|(one, _), (other, _)| other.baseline.total_cmp(&one.baseline));
        let table = Self { row_starts: row_starts(&fragments), columns: borders.len() + 1, fragments };
        (table.is_table(min_rows) && table.has_names()).then_some(table)
    }

    /// Where most rows have a rule of their own, a name at line distance under another with no rule between them is its second line,
    /// also with a line of another cell beside it.
    fn with_rows_between(mut self, rules: &[f32]) -> Self {
        let band_of = |start: f32| rules.iter().filter(|rule| **rule > start).count();
        let bands: Vec<usize> = self.row_starts.iter().map(|start| band_of(*start)).collect();
        let alone = bands.chunk_by(|one, other| one == other).filter(|band| band.len() == 1).count();
        if rules.len() < MIN_ROW_RULES || alone * 2 < rules.len() - 1 {
            return self;
        }
        let size = self.fragments.iter().map(|(run, _)| run.font_size).fold(0.0, f32::max);
        let lines = std::mem::take(&mut self.row_starts);
        let is_second_line = |index: usize| index > 0 && bands[index - 1] == bands[index] && lines[index - 1] - lines[index] <= size * MAX_CELL_PITCH_RATIO;
        self.row_starts = (0..lines.len()).filter(|index| !is_second_line(*index)).map(|index| lines[index]).collect();
        self
    }

    /// The row of a text: the last one whose name stands at its height or above.
    fn row_of(&self, run: &TextRun) -> Option<usize> {
        self.row_starts.iter().rposition(|start| *start >= run.baseline - run.font_size * DESCENT_RATIO)
    }

    fn cells(&self) -> Option<Vec<Vec<Vec<&TextRun>>>> {
        let mut cells = vec![vec![Vec::new(); self.columns]; self.row_starts.len()];
        for (run, column) in &self.fragments {
            cells[self.row_of(run)?][*column].push(run);
        }
        Some(cells)
    }

    fn is_table(&self, min_rows: usize) -> bool {
        let Some(cells) = self.cells() else { return false };
        let is_full = |row: &Vec<Vec<&TextRun>>| row.iter().filter(|cell| !cell.is_empty()).count() >= 2;
        let full = cells.iter().filter(|row| is_full(row)).count();
        // Two lists side by side, the second shorter: full rows first, then rows of the first column alone.
        let first_full_rows = cells.iter().take_while(|row| is_full(row)).count();
        let shorter_list = first_full_rows == full && cells[full..].iter().all(|row| !row[0].is_empty());
        cells.len() >= min_rows && full >= min_rows && (full as f32 >= cells.len() as f32 * MIN_FULL_ROW_SHARE || shorter_list)
    }

    /// The first column holds names and no bullets, numbers of a list or clause (`2.3`) or running text.
    fn has_names(&self) -> bool {
        let Some(cells) = self.cells() else { return false };
        let names: Vec<String> = cells.iter().map(|row| row[0].iter().map(|run| run.text.trim()).collect::<Vec<_>>().join(" ")).collect();
        let share = |test: &dyn Fn(&str) -> bool| names.iter().filter(|name| test(name)).count() as f32 / names.len().max(1) as f32;
        let is_marker = |text: &str| {
            !text.contains(char::is_alphanumeric)
                || text.ends_with(['.', ')']) && text.chars().count() <= 4
                || self.columns == 2 && CLAUSE_NUMBER.is_match(text)
        };
        let runs_on = |text: &str| text.split_whitespace().count() >= MIN_PROSE_WORDS && starts_lowercase(text);
        let is_long = |text: &str| text.split_whitespace().count() > MAX_NAME_WORDS;
        // `1`, `2`, `3`, each with a sentence right after it and no header: a numbered list or the notes of the page.
        let numbers: Vec<Option<u32>> = names.iter().map(|name| item_number(name)).collect();
        let counts_up = numbers.windows(2).all(|pair| pair[0].is_some_and(|number| pair[1] == number.checked_add(1)));
        let is_note = |row: &Vec<Vec<&TextRun>>| {
            let (Some(name), Some(first), Some(last)) = (row[0].first(), row[1].first(), row[1].last()) else { return false };
            first.bbox.left - name.bbox.left <= first.font_size * MAX_LIST_INDENT_RATIO && ends_sentence(&last.text)
        };
        if self.columns == 2 && counts_up && cells.iter().all(is_note) {
            return false;
        }
        share(&is_marker) < MIN_LISTED_SHARE && share(&is_long) < MIN_LISTED_SHARE && share(&runs_on) < MAX_PROSE_SHARE
    }

    fn rows(&self, zone: Option<BoundingBox>) -> Option<GridTable> {
        let text_box = self.fragments.iter().map(|(run, _)| run.bbox).reduce(BoundingBox::union)?;
        let bbox = zone.map_or(text_box, |zone| zone.union(text_box));
        let row_run = |cells: &Vec<Vec<&TextRun>>| {
            let first = cells.iter().flatten().max_by(|one, other| one.baseline.total_cmp(&other.baseline))?;
            let height = cells.iter().flatten().map(|run| run.bbox).reduce(BoundingBox::union)?;
            let text = cells.iter().map(|cell| cell_text(first.pdf_page, cell)).collect::<Vec<_>>().join(CELL_SEPARATOR);
            let text = text.trim_end_matches([' ', '|']).to_string();
            Some(TextRun { text, bbox: BoundingBox { left: bbox.left, right: bbox.right, ..height }, line_end_hyphen: false, ..(*first).clone() })
        };
        Some(GridTable { bbox, text_left: text_box.left, rows: self.cells()?.iter().filter_map(row_run).collect() })
    }
}

/// Where each column after the first starts: after white space that no text of the stretch crosses. A heading over the columns
/// often stands closer to the next one than its cells do, so the first row doesn't count when all others leave the space.
fn gutters(runs: &[&TextRun]) -> Option<Vec<f32>> {
    let top = runs.iter().map(|run| run.baseline).fold(f32::NEG_INFINITY, f32::max);
    let found = |runs: &mut dyn Iterator<Item = &&TextRun>| {
        let mut extents: Vec<(f32, f32, f32)> =
            runs.filter(|run| !run.text.trim().is_empty()).map(|run| (run.bbox.left, text_end(run), run.font_size)).collect();
        extents.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut until = extents.first()?.1;
        let mut gutters = Vec::new();
        for (left, right, size) in extents {
            if left - until >= size * MIN_GUTTER_RATIO {
                gutters.push(left);
            }
            until = until.max(right);
        }
        (!gutters.is_empty()).then_some(gutters)
    };
    found(&mut runs.iter()).or_else(|| found(&mut runs.iter().filter(|run| top - run.baseline > run.font_size)))
}

/// Where most rows start a cell, when a few texts run on over the border without a visible gap (`Lamp Copper, with a foot`).
fn starts_of_cells(runs: &[&TextRun]) -> Option<Vec<f32>> {
    let mut baselines: Vec<i32> = runs.iter().map(|run| run.baseline.round() as i32).collect();
    baselines.sort_unstable();
    baselines.dedup();
    let mut lefts: Vec<f32> = runs.iter().map(|run| run.bbox.left).collect();
    lefts.sort_by(f32::total_cmp);
    let columns: Vec<f32> = lefts
        .chunk_by(|one, other| other - one <= 1.0)
        .filter(|column| column.len() as f32 >= baselines.len() as f32 * MIN_START_SHARE)
        .map(|column| column[0])
        .collect();
    let crossing = |left: f32| runs.iter().filter(|run| run.bbox.left < left - SAME_LEFT && text_end(run) > left + SAME_LEFT).count() as f32;
    // Words in italics start at one place on many lines too, but without white space before them.
    let stands_clear = |left: f32| {
        let starts: Vec<&&TextRun> = runs.iter().filter(|run| (run.bbox.left - left).abs() <= 1.0).collect();
        let has_space_before = |run: &&&&TextRun| {
            let before = runs.iter().filter(|other| (other.baseline - run.baseline).abs() <= 1.0 && other.bbox.left < left - 1.0);
            before.map(|other| text_end(other)).reduce(f32::max).is_none_or(|end| left - end >= run.font_size * MIN_GUTTER_RATIO)
        };
        starts.iter().filter(has_space_before).count() * 2 >= starts.len()
    };
    let is_border = |left: &f32| crossing(*left) <= baselines.len() as f32 * MAX_CROSSING_SHARE && stands_clear(*left);
    let borders: Vec<f32> = columns.into_iter().skip(1).filter(is_border).collect();
    (!borders.is_empty()).then_some(borders)
}

/// A run's box can hold the space after its last word.
fn text_end(run: &TextRun) -> f32 {
    let chars = run.text.chars().count().max(1) as f32;
    let spaces = run.text.chars().rev().take_while(|character| character.is_whitespace()).count() as f32;
    run.bbox.right - run.bbox.width() / chars * spaces
}

/// `fragments` from the top. A name of two lines is one row: its second line follows closely, in a table whose rows stand further
/// apart, and beside it no other cell starts: those that have a line there go on from the one above, one of them in lowercase.
fn row_starts(fragments: &[(TextRun, usize)]) -> Vec<f32> {
    let mut names: Vec<(f32, f32)> = Vec::new();
    for (run, _) in fragments.iter().filter(|(_, column)| *column == 0) {
        if names.last().is_none_or(|(baseline, size)| baseline - run.baseline > size * DESCENT_RATIO) {
            names.push((run.baseline, run.font_size));
        }
    }
    let is_close = |pair: &[(f32, f32)]| pair[0].0 - pair[1].0 <= pair[1].1 * MAX_CELL_PITCH_RATIO;
    let has_wide_rows = names.windows(2).any(|pair| !is_close(pair));
    let starts_beside = |baseline: f32, size: f32| fragments.iter().any(|(run, column)| *column > 0 && (run.baseline - baseline).abs() <= size * DESCENT_RATIO);
    let cells_go_on = |(upper, _): (f32, f32), (baseline, size): (f32, f32)| {
        let level = |run: &TextRun, at: f32| (run.baseline - at).abs() <= size * DESCENT_RATIO;
        let beside = || fragments.iter().filter(|(run, column)| *column > 0 && level(run, baseline));
        let has_line_above = |column: usize| fragments.iter().any(|(run, other)| *other == column && level(run, upper));
        beside().all(|(_, column)| has_line_above(*column)) && beside().any(|(run, _)| starts_lowercase(&run.text))
    };
    let words_at = |(baseline, size): (f32, f32)| -> usize {
        let level = fragments.iter().filter(|(run, column)| *column == 0 && (run.baseline - baseline).abs() <= size * DESCENT_RATIO);
        level.map(|(run, _)| run.text.split_whitespace().count()).sum()
    };
    let is_second_line = |index: usize| {
        let follows = index > 0 && has_wide_rows && is_close(&names[index - 1..=index]);
        // A text of more lines and words is no name, but a column of a layout.
        let is_name = || {
            words_at(names[index - 1]) + words_at(names[index]) <= MAX_LONG_NAME_WORDS
                && !names.get(index + 1).is_some_and(|_| is_close(&names[index..=index + 1]))
        };
        follows && (!starts_beside(names[index].0, names[index].1) || is_name() && cells_go_on(names[index - 1], names[index]))
    };
    let mut starts: Vec<f32> = (0..names.len()).filter(|index| !is_second_line(*index)).map(|index| names[index].0).collect();
    // So can those of any other row: a cell that starts there, under no line of its own and beside no other name.
    let mut upper_lines: HashMap<usize, f32> = HashMap::new();
    let mut raised = starts.clone();
    for (run, column) in fragments.iter().filter(|(_, column)| *column > 0) {
        let above = upper_lines.insert(*column, run.baseline);
        let goes_on = above.is_some_and(|above| above - run.baseline <= run.font_size * MAX_CELL_PITCH_RATIO);
        let next_name = starts.partition_point(|start| *start >= run.baseline - run.font_size * DESCENT_RATIO);
        let Some(upper_name) = next_name.checked_sub(1).map(|name| starts[name]) else { continue };
        let beside_a_name = upper_name - run.baseline <= run.font_size * DESCENT_RATIO;
        let close_to_the_next = starts.get(next_name).is_some_and(|name| run.baseline - name <= run.font_size * MAX_CELL_PITCH_RATIO);
        if close_to_the_next && !goes_on && !beside_a_name {
            raised[next_name] = raised[next_name].max(run.baseline);
        }
    }
    starts = raised;
    // The other cells of a row can start a little above its name.
    if let (Some(first), Some((highest, _))) = (starts.first_mut(), fragments.first())
        && highest.baseline - *first <= highest.font_size * (ASCENT_RATIO + DESCENT_RATIO) * 2.0
    {
        *first = first.max(highest.baseline);
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn rows(runs: &[TextRun], graphics: &[PageGraphic]) -> (Vec<Vec<String>>, usize) {
        let (tables, left) = take_open_tables(runs.iter().collect(), &graphics.iter().collect::<Vec<_>>());
        (tables.into_iter().map(|table| table.rows.into_iter().map(|row| row.text).collect()).collect(), left.len())
    }

    fn at(text: &str, left: f32, baseline: f32) -> TextRun {
        run(text, left, baseline, 10.0, "Body")
    }

    #[test]
    fn rows_of_a_table_without_any_lines_are_read_cell_by_cell() {
        let runs = [
            at("The lamps of the harbor are listed below, one after the other.", 54.0, 700.0),
            at("Lamp", 54.0, 670.0),
            at("Where it hangs", 150.0, 670.0),
            at("Copper", 54.0, 645.0),
            at("over the door of the old mill by", 150.0, 645.0),
            at("the river", 150.0, 633.0),
            at("Silver", 54.0, 608.0),
            at("in the hall", 150.0, 608.0),
            at("Then the story goes on without any lamps for a long time.", 54.0, 570.0),
        ];
        let (found, left) = rows(&runs, &[]);
        assert_eq!(found, [["Lamp | Where it hangs", "Copper | over the door of the old mill by the river", "Silver | in the hall"]]);
        assert_eq!(left, 2);
    }

    #[test]
    fn cells_that_sit_lower_than_their_name_stay_in_its_row() {
        let runs = [at("-t", 54.0, 650.0), at("Until stopped", 150.0, 646.0), at("-a", 54.0, 620.0), at("Names the", 150.0, 612.0), at("hosts", 150.0, 600.0)];
        let rule = |y: f32| PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox: BoundingBox { left: 50.0, bottom: y, right: 400.0, top: y + 0.5 } };
        assert_eq!(rows(&runs, &[rule(670.0), rule(590.0)]).0, [["-t | Until stopped", "-a | Names the hosts"]]);
    }

    #[test]
    fn the_joints_of_the_rules_are_the_borders_between_the_columns() {
        let rule = |left: f32, right: f32, y: f32| PageGraphic {
            pdf_page: 1,
            kind: GraphicKind::Straight,
            bbox: BoundingBox { left, bottom: y, right, top: y + 0.7 },
        };
        let rules: Vec<PageGraphic> = [640.0, 610.0, 580.0].iter().flat_map(|y| [rule(50.0, 100.0, *y), rule(100.0, 400.0, *y)]).collect();
        let runs = [at("Copper shines by the river", 54.0, 620.0), at("Silver hangs in the hall", 54.0, 590.0)];
        assert_eq!(rows(&runs, &rules).0, [["Copper | shines by the river", "Silver | hangs in the hall"]]);
    }

    #[test]
    fn a_name_that_runs_into_its_cell_and_a_header_over_the_first_rule() {
        let rule = |y: f32| PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox: BoundingBox { left: 50.0, bottom: y, right: 400.0, top: y + 1.0 } };
        let runs = [
            at("Duty", 54.0, 660.0),
            at("Morning", 92.0, 660.0),
            at("Gate", 54.0, 630.0),
            at("Opens with the", 92.0, 630.0),
            at("first boat", 92.0, 616.0),
            at("Lantern Is lit at five", 54.0, 595.0),
            at("Mill", 54.0, 570.0),
            at("Starts late", 92.0, 570.0),
        ];
        let expected = [["Duty | Morning", "Gate | Opens with the first boat", "Lantern | Is lit at five", "Mill | Starts late"]];
        assert_eq!(rows(&runs, &[rule(675.0), rule(555.0)]).0, expected);
        assert_eq!(rows(&runs, &[rule(650.0), rule(555.0)]).0, expected);
    }

    /// The header's page number stands as far right as a second column would, and parts in italics look like short cells.
    #[test]
    fn a_header_and_the_prose_under_it_are_no_table() {
        let mut runs = vec![at("Lamps of the river", 54.0, 660.0), at("12", 430.0, 660.0)];
        for row in 0..4 {
            let baseline = 634.0 - row as f32 * 12.0;
            runs.extend([at("lamps", 54.0, baseline), at(" burn all night long beside the old mill of the river", 80.0, baseline)]);
        }
        assert!(rows(&runs, &[]).0.is_empty());
    }

    #[test]
    fn a_header_of_several_lines_between_rules_is_read_as_one_row_and_a_heading_ends_the_table_above() {
        let rule = |y: f32| PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox: BoundingBox { left: 50.0, bottom: y, right: 460.0, top: y + 1.0 } };
        let runs = [
            at("Number of", 250.0, 524.0),
            at("Mooring", 250.0, 512.0),
            at("Boat Name", 54.0, 501.0),
            at("Harbour", 170.0, 501.0),
            at("and Buoy", 250.0, 501.0),
            at("Length (m)", 330.0, 501.0),
            at("Kestrel", 54.0, 462.0),
            at("Heron", 54.0, 440.0),
            run("Answers to the Harbour Lab", 54.0, 400.0, 20.0, "Body"),
            at("Tern", 54.0, 360.0),
            at("Gull", 170.0, 360.0),
        ];
        let (found, _) = rows(&runs, &[rule(537.0), rule(488.0), rule(430.0), rule(380.0)]);
        assert_eq!(found[0], ["Boat Name | Harbour | Number of Mooring and Buoy | Length (m)", "Kestrel", "Heron"], "{found:?}");
        assert!(found.iter().flatten().all(|row| !row.contains("Answers")), "{found:?}");
    }

    #[test]
    fn framed_prose_is_no_table() {
        let rule = |y: f32| PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox: BoundingBox { left: 50.0, bottom: y, right: 400.0, top: y + 1.0 } };
        let lines = ["The lamp of the river is", "lit in the evening and it", "burns until the morning comes"];
        let runs: Vec<TextRun> =
            (0..3).flat_map(|row| [at(lines[row], 54.0, 620.0 - row as f32 * 12.0), at("often", 220.0, 620.0 - row as f32 * 12.0)]).collect();
        assert!(rows(&runs, &[rule(640.0), rule(585.0)]).0.is_empty());
    }

    #[test]
    fn lists_columns_of_text_and_listings_are_no_tables() {
        let list: Vec<TextRun> = (0..4)
            .flat_map(|row| [at(&format!("{row}."), 54.0, 600.0 - row as f32 * 20.0), at("A lamp by the river", 80.0, 600.0 - row as f32 * 20.0)])
            .collect();
        assert!(rows(&list, &[]).0.is_empty());
        let column = |left: f32| (0..6).map(move |row| at("words of one column that go on", left, 600.0 - row as f32 * 12.0));
        let columns: Vec<TextRun> = column(54.0).chain(column(300.0)).collect();
        assert!(rows(&columns, &[]).0.is_empty());
        let code: Vec<TextRun> = (0..4)
            .flat_map(|row| [("let lamp", 54.0), ("= 1;", 150.0)].map(|(text, left)| run(text, left, 600.0 - row as f32 * 12.0, 10.0, "CourierNew")))
            .collect();
        assert!(rows(&code, &[]).0.is_empty());
    }
}
