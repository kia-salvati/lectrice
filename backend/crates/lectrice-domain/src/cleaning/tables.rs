//! Rule 13 (low confidence): tables. Two or more consecutive lines split into cells by wide gaps,
//! plus wrapped cell lines that start under a later column (book E's Terminology, book C Table 1.1).

use std::collections::BTreeMap;

use super::line_kinds::{LineKind, starts_lowercase};
use super::lines::{Line, SAME_BASELINE_RATIO};

const MIN_TABLE_ROWS: usize = 2;
pub const CELL_SEPARATOR: &str = " | ";
/// What has more columns is no table; the widest of the real books has 10. A row spells out its empty cells too, so a few texts down a
/// slope would become megabytes: with more columns, empty cells are not counted.
pub const MAX_COLUMNS: usize = 100;
/// A wrapped cell line starts within this distance of a column's left edge.
const COLUMN_ALIGN_TOLERANCE: f32 = 3.0;
/// Lines of neighbouring rows are at most this many sizes apart.
const MAX_ROW_PITCH_RATIO: f32 = 2.2;
const MAX_LONE_CELL_LINES: usize = 8;
/// A cell of that many lines is about this many sizes high.
const MAX_CELL_HEIGHT_RATIO: f32 = 10.0;
const SAME_SIZE_TOLERANCE_RATIO: f32 = 0.05;
/// Kinds a table row may have been given on its own.
const ROW_CANDIDATE_KINDS: [LineKind; 3] = [LineKind::Body, LineKind::NoteBox, LineKind::Heading];

/// Re-marks the table rows among one page's content lines as `TableRow`.
pub fn mark_table_rows(lines: &[&Line], kinds: &mut [LineKind]) {
    let mut start = 0;
    while start < lines.len() {
        let end = table_end(lines, kinds, start);
        let rows = lines[start..end].iter().filter(|line| line.has_cells()).count();
        if rows >= MIN_TABLE_ROWS {
            let first_row = if header_row_above(lines, kinds, start, end) { start - 1 } else { start };
            kinds[first_row..end].fill(LineKind::TableRow);
            start = end;
        } else {
            start += 1;
        }
    }
}

/// A header row whose cell gaps are too narrow to count as cells (three titles in one line in book E)
/// still has a piece on one of the table's later columns.
fn header_row_above(lines: &[&Line], kinds: &[LineKind], start: usize, end: usize) -> bool {
    let Some(above) = start.checked_sub(1) else { return false };
    let line = lines[above];
    let first = lines[start];
    let later_columns: Vec<f32> = lines[start..end].iter().flat_map(|row| row.cell_lefts.iter().skip(1).copied()).collect();
    let same_size = (line.size - first.size).abs() <= first.size * SAME_SIZE_TOLERANCE_RATIO;
    let on_a_later_column = line.pieces.iter().any(|piece| column_of(&later_columns, piece.left).is_some());
    same_size && ROW_CANDIDATE_KINDS.contains(&kinds[above]) && on_a_later_column
}

/// One past the last line of the table that would start at `start` (equal to `start` if none does).
fn table_end(lines: &[&Line], kinds: &[LineKind], start: usize) -> usize {
    let first = lines[start];
    if !first.has_cells() || !ROW_CANDIDATE_KINDS.contains(&kinds[start]) {
        return start;
    }
    let mut columns = first.cell_lefts.clone();
    let mut first_cells_end = first_cell_end(first);
    let mut end = start + 1;
    while end < lines.len() {
        let line = lines[end];
        let same_size = (line.size - first.size).abs() <= first.size * SAME_SIZE_TOLERANCE_RATIO;
        // A table in a box doesn't go on in the text beside it.
        let is_other_box = (line.in_box || first.in_box) && line.region != first.region;
        if !same_size || is_other_box || !ROW_CANDIDATE_KINDS.contains(&kinds[end]) {
            break;
        }
        // A wrapped line of a later cell, also one set a little off its column (centered cells), right under the row above.
        let is_close = (lines[end - 1].baseline - line.baseline).abs() <= line.size * MAX_ROW_PITCH_RATIO;
        let in_a_later_cell = is_close && line.left > first_cells_end + line.size;
        if line.has_cells() {
            columns.extend(line.cell_lefts.iter().skip(1));
            first_cells_end = first_cells_end.max(first_cell_end(line));
        } else if !in_a_later_cell
            && !line.pieces.iter().any(|piece| column_of(&columns, piece.left).is_some_and(|column| column > 0))
            && !is_cell_of_earlier_row(&lines[start..end], line)
            && !is_cell_between_rows(lines, end)
        {
            break;
        }
        end += 1;
    }
    end
}

/// Where the first cell of a row ends.
fn first_cell_end(row: &Line) -> f32 {
    let second = row.cell_lefts.get(1).copied().unwrap_or(f32::INFINITY);
    row.pieces.iter().filter(|piece| piece.left < second).map(|piece| piece.right).fold(f32::NEG_INFINITY, f32::max)
}

/// A row's last cell can be drawn after the second line of the cell before it.
fn is_cell_of_earlier_row(rows: &[&Line], line: &Line) -> bool {
    rows.iter().any(|row| (row.baseline - line.baseline).abs() <= line.size * SAME_BASELINE_RATIO && line.left > row.right)
}

/// A cell of several lines is drawn line by line, so one of its lines can stand alone between two rows (a label set at the
/// middle of its row). It is close to the line above, and a split row of its size follows within a few close lines.
fn is_cell_between_rows(lines: &[&Line], index: usize) -> bool {
    let is_close = |upper: &Line, lower: &Line| {
        let same_size = (upper.size - lower.size).abs() <= lower.size * SAME_SIZE_TOLERANCE_RATIO;
        // After the last line of a cell comes the top of the next cell, right of it and higher.
        let pitch = upper.baseline - lower.baseline;
        let is_next_cell = lower.left > upper.right && (0.0..=lower.size * MAX_CELL_HEIGHT_RATIO).contains(&-pitch);
        same_size && (pitch.abs() <= lower.size * MAX_ROW_PITCH_RATIO || is_next_cell)
    };
    let next_row = lines.iter().enumerate().skip(index + 1).take(MAX_LONE_CELL_LINES).find(|(_, next)| next.has_cells());
    let Some((next_row, _)) = next_row else { return false };
    (index..=next_row).all(|position| is_close(lines[position - 1], lines[position]))
}

/// How the pieces of a table's lines are sorted into columns.
pub enum Columns {
    /// Where each column starts: the gaps between them run down the whole table. A cell may be centered in its column.
    Bands(Vec<f32>),
    /// The left edges of the cells, when a cell reaches over several columns and no such gaps are left.
    Edges(Vec<f32>),
}

impl Columns {
    fn count(&self) -> usize {
        let (Self::Bands(starts) | Self::Edges(starts)) = self;
        starts.len()
    }
}

pub fn table_columns(lines: &[Line]) -> Columns {
    let most_cells = lines.iter().map(|line| line.cell_lefts.len()).max().unwrap_or_default();
    let bands = column_bands(lines);
    if bands.len() >= most_cells { Columns::Bands(bands) } else { Columns::Edges(column_edges(lines)) }
}

/// A column ends where no line of the table has text, and a line has a cell gap or starts after it. A table can go on over all pages
/// of a document, so what the columns ask of its lines is gathered once.
fn column_bands(lines: &[Line]) -> Vec<f32> {
    let mut extents: Vec<(f32, f32)> = lines.iter().flat_map(|line| line.pieces.iter().map(|piece| (piece.left, piece.right))).collect();
    extents.sort_by(|one, other| one.0.total_cmp(&other.0));
    let Some(&(first_left, mut covered)) = extents.first() else { return Vec::new() };
    let last_start = lines.iter().map(|line| line.left).fold(f32::NEG_INFINITY, f32::max);
    let gaps = CellGaps::of(lines);
    let mut bands = vec![first_left];
    for (left, right) in extents {
        if left > covered && (last_start >= left || gaps.has_one_over(covered, left)) {
            bands.push(left);
        }
        covered = covered.max(right);
    }
    join_alternating(bands, lines)
}

/// A centered header can stand beside the short cells under it: two neighbours that no line fills together are one column.
fn join_alternating(bands: Vec<f32>, lines: &[Line]) -> Vec<f32> {
    // For each band, the nearest one on its left that a line fills together with it.
    let mut filled_together: Vec<Option<usize>> = vec![None; bands.len()];
    for line in lines {
        let mut filled: Vec<usize> = line.pieces.iter().filter_map(|piece| band_of(&bands, piece.left)).collect();
        filled.sort_unstable();
        filled.dedup();
        for pair in filled.windows(2) {
            filled_together[pair[1]] = filled_together[pair[1]].max(Some(pair[0]));
        }
    }
    let mut joined: Vec<f32> = Vec::with_capacity(bands.len());
    let mut previous = 0;
    for (index, start) in bands.into_iter().enumerate() {
        if index == 0 || filled_together[index].is_some_and(|neighbour| neighbour >= previous) {
            joined.push(start);
            previous = index;
        }
    }
    joined
}

/// The gaps between the cells of all lines: where the cell before one ends, from the left, and the furthest right that a cell starts
/// after this gap or one before it.
struct CellGaps(Vec<(f32, f32)>);

impl CellGaps {
    fn of(lines: &[Line]) -> Self {
        let gaps_of = |line: &'_ Line| {
            let starts_cell = |left: f32| line.cell_lefts.contains(&left);
            line.pieces.windows(2).filter(|pair| starts_cell(pair[1].left)).map(|pair| (pair[0].right, pair[1].left)).collect::<Vec<_>>()
        };
        let mut gaps: Vec<(f32, f32)> = lines.iter().flat_map(gaps_of).collect();
        gaps.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut furthest = f32::NEG_INFINITY;
        for (_, start) in &mut gaps {
            furthest = furthest.max(*start);
            *start = furthest;
        }
        Self(gaps)
    }

    /// Whether a gap starts at `from` or before it and ends at `to` or after it.
    fn has_one_over(&self, from: f32, to: f32) -> bool {
        let before = self.0.partition_point(|(end, _)| *end <= from);
        before.checked_sub(1).is_some_and(|last| self.0[last].1 >= to)
    }
}

/// The last band that starts at `left` or before it.
fn band_of(bands: &[f32], left: f32) -> Option<usize> {
    bands.partition_point(|start| *start <= left).checked_sub(1)
}

/// The distinct left edges of the cells, left to right.
fn column_edges(lines: &[Line]) -> Vec<f32> {
    let mut columns: Vec<f32> = lines.iter().flat_map(|line| line.cell_lefts.iter().copied()).collect();
    columns.sort_by(f32::total_cmp);
    columns.dedup_by(|right, left| (*right - *left).abs() <= COLUMN_ALIGN_TOLERANCE);
    columns
}

/// The first of the columns, in any order, that starts about there.
fn column_of(columns: &[f32], left: f32) -> Option<usize> {
    columns.iter().position(|column| (column - left).abs() <= COLUMN_ALIGN_TOLERANCE)
}

/// The same for edges from left to right, of which there can be as many as the document has lines.
fn edge_of(edges: &[f32], left: f32) -> Option<usize> {
    let first = edges.partition_point(|edge| left - edge > COLUMN_ALIGN_TOLERANCE);
    edges.get(first).filter(|edge| (*edge - left).abs() <= COLUMN_ALIGN_TOLERANCE).map(|_| first)
}

/// The rows of a table read whole: a line that only goes on with cells of the row above (it leaves the first two columns
/// empty, or its one cell goes on in lowercase) is added to that row, cell by cell. A line with only its second cell
/// filled and a capital letter is a row of its own under a name that spans several rows. So is a line under a drawn row,
/// which came as one text without cells.
/// Each row comes with the index of its first line.
pub fn table_row_texts(lines: &[Line]) -> Vec<(usize, String)> {
    let placed = with_one_left_edge(lines);
    // A drawn row is one text over the whole width of its table, which says nothing about the columns of the lines around it.
    let split: Vec<Line> = placed.iter().filter(|line| !line.is_grid_row).cloned().collect();
    let columns = table_columns(&split);
    let mut rows: Vec<(usize, BTreeMap<usize, String>)> = Vec::new();
    for (index, line) in placed.iter().enumerate() {
        let cells = if line.is_grid_row { vec![(0, line.text.clone())] } else { row_cells(line, &columns) };
        let first_column = cells.first().map_or(0, |(column, _)| *column);
        let goes_on = first_column >= 2 || first_column == 1 && cells.len() == 1 && starts_lowercase(&cells[0].1);
        match rows.last_mut() {
            Some((above, row)) if goes_on && !line.is_grid_row && !lines[*above].is_grid_row => {
                for (column, text) in cells {
                    row.entry(column)
                        .and_modify(|cell| {
                            cell.push(' ');
                            cell.push_str(&text);
                        })
                        .or_insert(text);
                }
            }
            _ => rows.push((index, cells.into_iter().collect())),
        }
    }
    let text = |index: usize, cells: &BTreeMap<usize, String>| {
        if lines[index].is_grid_row { lines[index].text.clone() } else { join_cells(cells.iter().map(|(column, text)| (*column, text.as_str())), &columns) }
    };
    rows.iter().map(|(index, cells)| (*index, text(*index, cells))).collect()
}

/// A table goes on on the next page, whose margins can be others (left and right pages): each page's rows are moved to where
/// those of the first page start.
fn with_one_left_edge(lines: &[Line]) -> Vec<Line> {
    let mut placed = lines.to_vec();
    let mut first_edge = None;
    for page in placed.chunk_by_mut(|one, other| one.page == other.page) {
        let rows = page.iter().filter(|line| line.has_cells() && !line.is_grid_row);
        let Some(edge) = rows.map(|line| line.left).reduce(f32::min) else { continue };
        let shift = edge - *first_edge.get_or_insert(edge);
        if shift.abs() <= COLUMN_ALIGN_TOLERANCE {
            continue;
        }
        for line in page {
            line.left -= shift;
            line.right -= shift;
            line.cell_lefts.iter_mut().for_each(|left| *left -= shift);
            for piece in &mut line.pieces {
                piece.left -= shift;
                piece.right -= shift;
            }
        }
    }
    placed
}

/// One line's shown text: its cells joined with ` | `. An empty cell keeps its place, so a wrapped cell line stays in its
/// column (` | per user. Runs…`). The tests look at lines one by one; tables join them into rows (`table_row_texts`).
#[cfg(test)]
fn row_text(line: &Line, columns: &Columns) -> String {
    if line.is_grid_row {
        return line.text.clone();
    }
    join_cells(row_cells(line, columns).iter().map(|(column, text)| (*column, text.as_str())), columns)
}

/// The cells of a line, each with its column.
fn row_cells(line: &Line, columns: &Columns) -> Vec<(usize, String)> {
    let mut cells: Vec<(usize, String)> = Vec::new();
    let mut cursor = 0;
    for piece in &line.pieces {
        let piece_text = piece.text.trim();
        let Some(found) = line.text[cursor..].find(piece_text) else { continue };
        let end = cursor + found + piece_text.len();
        let column = match columns {
            Columns::Bands(starts) => Some(band_of(starts, piece.left).unwrap_or(0)),
            Columns::Edges(edges) => edge_of(edges, piece.left),
        };
        let starts_cell = column.filter(|column| cells.last().is_none_or(|(last, _)| column > last));
        match (starts_cell, cells.last_mut()) {
            (None, Some((_, text))) => text.push_str(&line.text[cursor..end]),
            (column, _) => cells.push((column.unwrap_or(0), line.text[cursor..end].to_string())),
        }
        cursor = end;
    }
    cells.iter_mut().for_each(|(_, text)| *text = text.trim().to_string());
    cells
}

fn join_cells<'a>(cells: impl Iterator<Item = (usize, &'a str)>, columns: &Columns) -> String {
    let mut row = String::new();
    let mut at = 0;
    for (column, text) in cells {
        // With edges, a column that a wide cell covers is not an empty cell.
        let steps = if matches!(columns, Columns::Bands(_)) || at == 0 { column - at } else { 1 };
        let steps = if columns.count() > MAX_COLUMNS { steps.min(1) } else { steps };
        row.push_str(&CELL_SEPARATOR.repeat(steps));
        row.push_str(text.trim());
        at = column;
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};

    fn row(cells: &[(&str, f32)], baseline: f32) -> Line {
        let runs: Vec<_> = cells.iter().map(|(text, left)| run(text, *left, baseline, 9.0, "Body")).collect();
        lines_of(&runs).remove(0)
    }

    #[test]
    fn rows_and_wrapped_cells_form_one_table() {
        let lines = [
            row(&[("Term", 60.0), ("Definition", 216.0)], 433.0),
            row(&[("Lantern controller", 60.0), ("Code that counts calls", 216.0)], 421.0),
            row(&[("per user. Runs on each node", 216.0)], 410.0),
            row(&[("Annotation", 60.0), ("Object metadata", 216.0)], 379.0),
            row(&[("A normal paragraph after the table.", 54.0)], 350.0),
        ];
        let references: Vec<&Line> = lines.iter().collect();
        let mut kinds = vec![LineKind::Body; lines.len()];
        mark_table_rows(&references, &mut kinds);
        assert_eq!(kinds, [LineKind::TableRow, LineKind::TableRow, LineKind::TableRow, LineKind::TableRow, LineKind::Body]);
        let columns = table_columns(&lines[..4]);
        assert_eq!(row_text(&lines[1], &columns), "Lantern controller | Code that counts calls");
        assert_eq!(row_text(&lines[2], &columns), " | per user. Runs on each node");
    }

    #[test]
    fn a_label_between_two_rows_stays_in_the_table() {
        let lines = [
            row(&[("Copper lamp", 100.0), ("colour of the light in the hall", 240.0)], 500.0),
            row(&[("Garden", 60.0)], 489.0),
            row(&[("Marble lamp", 100.0), ("weight", 240.0)], 478.0),
            row(&[("Then a paragraph goes on below the table as before.", 54.0)], 440.0),
        ];
        let references: Vec<&Line> = lines.iter().collect();
        let mut kinds = vec![LineKind::Body; lines.len()];
        mark_table_rows(&references, &mut kinds);
        assert_eq!(kinds, [LineKind::TableRow, LineKind::TableRow, LineKind::TableRow, LineKind::Body]);
    }

    #[test]
    fn centered_headers_and_empty_cells_keep_their_column() {
        let lines = [
            row(&[("Kind", 118.0), ("Lamp", 195.0), ("What can change", 330.0)], 500.0),
            row(&[("Harbor lamps", 60.0), ("Copper, with a foot", 160.0), ("the colour of its light", 310.0)], 489.0),
            row(&[("Silver", 160.0)], 478.0),
            row(&[("Garden", 60.0), ("the height of the pole", 310.0)], 467.0),
        ];
        let columns = table_columns(&lines);
        let rows: Vec<String> = lines.iter().map(|line| row_text(line, &columns)).collect();
        assert_eq!(
            rows,
            [
                "Kind | Lamp | What can change",
                "Harbor lamps | Copper, with a foot | the colour of its light",
                " | Silver",
                "Garden |  | the height of the pole"
            ]
        );
    }

    #[test]
    fn wrapped_cell_lines_join_their_row_and_rows_under_a_spanning_name_stay_rows() {
        let lines = [
            row(&[("Name", 60.0), ("Kind", 160.0), ("Speed", 260.0), ("Notes", 360.0)], 520.0),
            row(&[("Copper", 60.0), ("Thin", 160.0), ("Slow", 260.0)], 500.0),
            row(&[("One of the oldest", 360.0)], 489.0),
            row(&[("Silver", 160.0), ("Fast", 260.0), ("Kept dry", 360.0)], 478.0),
            row(&[("Garden", 60.0), ("Long wire that runs", 160.0), ("Slow", 260.0)], 456.0),
            row(&[("along the wall", 160.0)], 445.0),
        ];
        let rows: Vec<String> = table_row_texts(&lines).into_iter().map(|(_, text)| text).collect();
        assert_eq!(
            rows,
            [
                "Name | Kind | Speed | Notes",
                "Copper | Thin | Slow | One of the oldest",
                " | Silver | Fast | Kept dry",
                "Garden | Long wire that runs along the wall | Slow"
            ]
        );
    }

    /// A drawn row holds its cells as one text, so there is no cell of it that the line under it could go on.
    #[test]
    fn a_line_under_a_drawn_row_keeps_its_words() {
        let drawn = Line { is_grid_row: true, ..row(&[("Lamp | Copper | 12", 60.0)], 520.0) };
        let lines = [
            drawn,
            row(&[("kept dry", 260.0)], 508.0),
            row(&[("Garden", 60.0), ("Silver", 160.0), ("7", 260.0)], 496.0),
            row(&[("over the winter", 260.0)], 484.0),
        ];
        let rows: Vec<String> = table_row_texts(&lines).into_iter().map(|(_, text)| text).collect();
        assert_eq!(rows, ["Lamp | Copper | 12", " |  | kept dry", "Garden | Silver | 7 over the winter"]);
    }

    #[test]
    fn a_cell_over_several_columns_leaves_the_left_edges_to_decide() {
        let lines = [
            row(&[("All the lamps of the harbor and their prices this year", 60.0)], 500.0),
            row(&[("Copper", 60.0), ("30.50", 200.0)], 489.0),
            row(&[("Silver", 60.0), ("29.50", 200.0)], 478.0),
        ];
        let columns = table_columns(&lines);
        assert!(matches!(columns, Columns::Edges(_)));
        assert_eq!(row_text(&lines[1], &columns), "Copper | 30.50");
    }

    /// The columns found by asking every line about every place, as it is said in words.
    fn bands_by_comparing(lines: &[Line]) -> Vec<f32> {
        let mut extents: Vec<(f32, f32)> = lines.iter().flat_map(|line| line.pieces.iter().map(|piece| (piece.left, piece.right))).collect();
        extents.sort_by(|one, other| one.0.total_cmp(&other.0));
        let has_gap = |line: &Line, from: f32, to: f32| {
            line.pieces.windows(2).any(|pair| pair[0].right <= from && pair[1].left >= to && line.cell_lefts.contains(&pair[1].left))
        };
        let (mut bands, mut covered) = (vec![extents[0].0], extents[0].1);
        for (left, right) in extents {
            if left > covered && lines.iter().any(|line| line.left >= left || has_gap(line, covered, left)) {
                bands.push(left);
            }
            covered = covered.max(right);
        }
        let fills = |line: &Line, from: f32, to: f32| line.pieces.iter().any(|piece| piece.left >= from && piece.left < to);
        let mut joined: Vec<f32> = Vec::new();
        for (index, start) in bands.iter().enumerate() {
            let end = bands.get(index + 1).copied().unwrap_or(f32::INFINITY);
            if joined.last().is_none_or(|previous| lines.iter().any(|line| fills(line, *previous, *start) && fills(line, *start, end))) {
                joined.push(*start);
            }
        }
        joined
    }

    #[test]
    fn columns_are_found_as_by_comparing_every_line() {
        let mut seed = 5_u32;
        let mut next = |range: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % range
        };
        for round in 0..300 {
            let lines: Vec<Line> = (0..2 + next(5))
                .map(|index| {
                    let mut left = 40.0 + next(6) as f32 * 30.0;
                    let cells: Vec<(&str, f32)> = (0..1 + next(4))
                        .map(|_| {
                            let cell = (["ab", "abcdef", "abcdefghij"][next(3) as usize], left);
                            left += 30.0 + next(8) as f32 * 15.0;
                            cell
                        })
                        .collect();
                    row(&cells, 500.0 - index as f32 * 11.0)
                })
                .collect();
            assert_eq!(column_bands(&lines), bands_by_comparing(&lines), "round {round}");
        }
    }

    /// Numbers set flush right start at other places in each row, so the columns of the rows together are in no order.
    #[test]
    fn a_header_with_narrow_gaps_belongs_to_rows_whose_numbers_are_set_flush_right() {
        let lines = [
            row(&[("Month of the whole year", 60.0), ("Boats", 176.0)], 500.0),
            row(&[("January", 60.0), ("41", 180.0), ("1204", 240.0)], 488.0),
            row(&[("February", 60.0), ("112", 175.0), ("904", 247.0)], 476.0),
        ];
        assert!(!lines[0].has_cells());
        let references: Vec<&Line> = lines.iter().collect();
        let mut kinds = vec![LineKind::Body; lines.len()];
        mark_table_rows(&references, &mut kinds);
        assert_eq!(kinds, [LineKind::TableRow; 3]);
    }

    #[test]
    fn edges_from_left_to_right_are_found_as_by_looking_at_each() {
        let edges = [10.0, 14.0, 17.5, 40.0, 43.1, 90.0];
        for left in (0..1_000).map(|step| step as f32 * 0.1) {
            assert_eq!(edge_of(&edges, left), column_of(&edges, left), "{left}");
        }
    }

    #[test]
    fn a_cell_drawn_after_the_next_line_stays_in_its_row() {
        let lines = [
            row(&[("Cellar", 60.0), ("Candles and the blue", 200.0)], 500.0),
            row(&[("ladder of the school", 200.0)], 489.0),
            row(&[("Fridays only", 360.0)], 500.0),
            row(&[("Garden shed", 60.0), ("Seeds", 200.0), ("In spring", 360.0)], 470.0),
        ];
        let references: Vec<&Line> = lines.iter().collect();
        let mut kinds = vec![LineKind::Body; lines.len()];
        mark_table_rows(&references, &mut kinds);
        assert_eq!(kinds, [LineKind::TableRow; 4]);
    }

    #[test]
    fn a_single_split_line_is_not_a_table() {
        let lines = [row(&[("Left", 60.0), ("Right", 300.0)], 400.0), row(&[("Then prose.", 54.0)], 388.0)];
        let references: Vec<&Line> = lines.iter().collect();
        let mut kinds = vec![LineKind::Body; lines.len()];
        mark_table_rows(&references, &mut kinds);
        assert_eq!(kinds, [LineKind::Body, LineKind::Body]);
    }

    #[test]
    fn a_wrapped_line_of_a_later_cell_set_off_its_column_stays_in_the_table() {
        let lines = [
            row(&[("Lamp of the pier", 60.0), ("Burns all night.", 246.0)], 500.0),
            row(&[("Lamp of the gate", 60.0), ("Burns until dawn.", 242.0)], 478.0),
            row(&[("Spare lamp", 60.0), ("Kept in the shed. Lit when the", 248.0)], 456.0),
            row(&[("other two need mending.", 234.0)], 445.0),
            row(&[("Red lamp", 60.0), ("Hangs over the harbour wall.", 235.0)], 423.0),
        ];
        let references: Vec<&Line> = lines.iter().collect();
        let mut kinds = vec![LineKind::Body; lines.len()];
        mark_table_rows(&references, &mut kinds);
        assert_eq!(kinds, [LineKind::TableRow; 5]);
    }
}
