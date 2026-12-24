//! The header of a table often stands apart from its rows: above the first rule, set right-aligned over a column of numbers, or
//! over two lines (`Maximum` over `Speed`). A row of short texts right above a table, all within its width, is its header.

use super::fonts::FontStyle;
use super::grids::{GridTable, cell_text};
use super::line_kinds::{ends_sentence, is_figure_caption, is_table_caption};
use super::open_tables::{SAME_LEFT, stands_in};
use super::tables::CELL_SEPARATOR;
use crate::pdf::{BoundingBox, TextRun};

/// A header line stands at most this many sizes above the row under it…
const MAX_HEADER_PITCH_RATIO: f32 = 2.6;
/// The upper line of a header of two stands at most this many sizes above the lower one.
const MAX_STACKED_PITCH_RATIO: f32 = 1.6;
/// A header has at least this many texts, none longer than this.
const MIN_HEADER_CELLS: usize = 2;
const MAX_HEADER_WORDS: usize = 6;
/// Texts this close in height are on one line, in sizes.
const SAME_LINE_RATIO: f32 = 0.3;
const SAME_EDGE: f32 = 4.0;
/// The first rule of a table is at most this many sizes under the row above it.
const MAX_RULE_GAP_RATIO: f32 = 1.5;
const MIN_ROWS_ALIKE: usize = 2;

/// Many tables have their first rule under the header. A row right above it, of at least two texts that start where those of two rows of the
/// table do, is one of them. `zone`: the place between the rules.
pub fn row_over(zone: &BoundingBox, runs: &[&TextRun]) -> Option<OuterRow> {
    let starts: Vec<f32> = runs.iter().filter(|run| stands_in(zone, run)).map(|run| run.bbox.left).collect();
    let shares_width = |run: &TextRun| run.bbox.left < zone.right && run.bbox.right > zone.left;
    let is_near = |run: &&&TextRun| shares_width(run) && run.baseline > zone.top && run.baseline - zone.top <= run.font_size * MAX_RULE_GAP_RATIO;
    let near: Vec<&TextRun> = runs.iter().filter(is_near).copied().collect();
    let baseline = near.iter().map(|run| run.baseline).reduce(f32::min)?;
    let row: Vec<&TextRun> = near.into_iter().filter(|run| (run.baseline - baseline).abs() <= run.font_size * SAME_LINE_RATIO).collect();
    let starts_a_column = |run: &&TextRun| starts.iter().filter(|start| (*start - run.bbox.left).abs() <= SAME_LEFT).count() >= MIN_ROWS_ALIKE;
    (row.len() >= 2 && row.iter().all(starts_a_column)).then(|| OuterRow { baseline, size: row[0].font_size })
}

pub struct OuterRow {
    pub baseline: f32,
    pub size: f32,
}

/// Gives each table the header lines right above it, and the runs that are left.
pub fn take_header_rows<'a>(tables: &mut [GridTable], mut text: Vec<&'a TextRun>) -> Vec<&'a TextRun> {
    for table in tables.iter_mut() {
        let Some(first_row) = table.rows.first().map(|row| row.baseline) else { continue };
        let Some(lower) = line_above(table, first_row, &text, MAX_HEADER_PITCH_RATIO) else { continue };
        // Type as high as several lines stands on all of them.
        let others: Vec<&TextRun> = text.iter().copied().filter(|run| !lower.iter().any(|taken| std::ptr::eq(*taken, *run))).collect();
        let upper = line_above(table, lower[0].baseline, &others, MAX_STACKED_PITCH_RATIO).filter(|upper| are_stacked(upper, &lower));
        let header: Vec<&TextRun> = lower.into_iter().chain(upper.into_iter().flatten()).collect();
        let Some((row, columns)) = header_row(table, &header) else { continue };
        if columns < MIN_HEADER_CELLS {
            continue;
        }
        text.retain(|run| !header.iter().any(|taken| std::ptr::eq(*taken, *run)));
        table.bbox = table.bbox.union(row.bbox);
        table.rows.insert(0, row);
    }
    text
}

/// The nearest line above `top`, within `pitch` sizes, when it can be a header line of the table: short texts set apart from the
/// rows, all over the table.
fn line_above<'a>(table: &GridTable, top: f32, text: &[&'a TextRun], pitch: f32) -> Option<Vec<&'a TextRun>> {
    let above = text.iter().filter(|run| run.baseline > top + run.font_size * SAME_LINE_RATIO);
    let nearest = above.min_by(|one, other| one.baseline.total_cmp(&other.baseline))?;
    if nearest.baseline - top > nearest.font_size * pitch {
        return None;
    }
    let line: Vec<&TextRun> =
        text.iter().copied().filter(|run| (run.baseline - nearest.baseline).abs() <= run.font_size * SAME_LINE_RATIO && !run.text.trim().is_empty()).collect();
    // A header over right-aligned numbers can reach past them.
    let is_over_table = |run: &&TextRun| run.bbox.left >= table.bbox.left - SAME_EDGE && run.bbox.left < table.bbox.right;
    // A header is set apart from the rows under it; a line like them is a row the table search left out.
    let rows_font = table.rows.first().map(|row| row.font_name.as_str());
    let is_set_apart = |run: &&TextRun| FontStyle::parse(&run.font_name).bold || rows_font.is_some_and(|font| font != run.font_name);
    let is_short = |run: &&TextRun| {
        let text = run.text.trim();
        text.split_whitespace().count() <= MAX_HEADER_WORDS && !ends_sentence(text) && !is_table_caption(text) && !is_figure_caption(text)
    };
    line.iter().all(|run| is_over_table(run) && is_short(run) && is_set_apart(run)).then_some(line)
}

/// Two lines of one header: each text of the line with fewer stands over or under one of the other's.
fn are_stacked(upper: &[&TextRun], lower: &[&TextRun]) -> bool {
    let (fewer, more) = if upper.len() <= lower.len() { (upper, lower) } else { (lower, upper) };
    fewer.iter().all(|run| more.iter().any(|other| overlaps(&other.bbox, &run.bbox)))
}

/// The header's texts as one row, with its number of columns: texts of the upper line join the one under them.
fn header_row(table: &GridTable, header: &[&TextRun]) -> Option<(TextRun, usize)> {
    let first = header.iter().max_by(|one, other| one.baseline.total_cmp(&other.baseline))?;
    let mut columns: Vec<Vec<&TextRun>> = Vec::new();
    let mut by_left = header.to_vec();
    by_left.sort_by(|one, other| one.bbox.left.total_cmp(&other.bbox.left));
    for run in by_left {
        match columns.iter_mut().find(|column| column.iter().any(|other| overlaps(&other.bbox, &run.bbox))) {
            Some(column) => column.push(run),
            None => columns.push(vec![run]),
        }
    }
    let text = columns.iter().map(|column| cell_text(first.pdf_page, column)).collect::<Vec<_>>().join(CELL_SEPARATOR);
    let height = header.iter().map(|run| run.bbox).reduce(BoundingBox::union)?;
    let row = TextRun { text, bbox: BoundingBox { left: table.bbox.left, right: table.bbox.right, ..height }, line_end_hyphen: false, ..(*first).clone() };
    Some((row, columns.len()))
}

fn overlaps(one: &BoundingBox, other: &BoundingBox) -> bool {
    one.left < other.right && other.left < one.right
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn table(rows: &[(&str, f32)]) -> GridTable {
        let rows: Vec<TextRun> = rows.iter().map(|(text, baseline)| run(text, 54.0, *baseline, 10.0, "Body")).collect();
        let mut bbox = rows.iter().map(|row| row.bbox).reduce(BoundingBox::union).unwrap();
        bbox.right = 300.0;
        GridTable { bbox, text_left: 54.0, rows: rows.into_iter().map(|row| TextRun { bbox: BoundingBox { right: 300.0, ..row.bbox }, ..row }).collect() }
    }

    #[test]
    fn a_header_of_two_lines_above_the_rows_joins_the_table() {
        let mut tables = [table(&[("Lamp | 12", 600.0), ("Mill | 7", 586.0)])];
        let runs = [
            run("The lamps are listed below.", 54.0, 650.0, 10.0, "Body"),
            run("Highest", 200.0, 628.0, 10.0, "Body-Bold"),
            run("Name", 54.0, 616.0, 10.0, "Body-Bold"),
            run("Count", 200.0, 616.0, 10.0, "Body-Bold"),
        ];
        let left = take_header_rows(&mut tables, runs.iter().collect());
        assert_eq!(left.len(), 1, "the sentence stays text");
        assert_eq!(tables[0].rows[0].text, "Name | Highest Count");
    }

    #[test]
    fn huge_type_over_two_lines_of_a_header_comes_out_once() {
        let mut tables = [table(&[("Lamp | 12", 600.0), ("Mill | 7", 586.0)])];
        let huge = TextRun { font_size: 900.0, ..run("Count", 200.0, 628.0, 10.0, "Body-Bold") };
        let runs = [run("Name", 54.0, 616.0, 10.0, "Body-Bold"), huge];
        assert!(take_header_rows(&mut tables, runs.iter().collect()).is_empty());
        assert_eq!(tables[0].rows[0].text, "Name | Count");
    }

    #[test]
    fn a_line_of_text_or_a_caption_above_a_table_stays() {
        let mut tables = [table(&[("Lamp | 12", 600.0), ("Mill | 7", 586.0)])];
        let runs = [run("Table 2 The lamps", 54.0, 616.0, 10.0, "Body-Bold"), run("of the mill", 200.0, 616.0, 10.0, "Body-Bold")];
        assert_eq!(take_header_rows(&mut tables, runs.iter().collect()).len(), 2);
        let wide = [run("Lamp", 54.0, 616.0, 10.0, "Body-Bold"), run("Count", 420.0, 616.0, 10.0, "Body-Bold")];
        assert_eq!(take_header_rows(&mut tables, wide.iter().collect()).len(), 2, "a text beyond the table");
        let row = [run("Pier", 54.0, 614.0, 10.0, "Body"), run("3", 200.0, 614.0, 10.0, "Body")];
        assert_eq!(take_header_rows(&mut tables, row.iter().collect()).len(), 2, "a row like the others");
        assert_eq!(tables[0].rows.len(), 2);
    }
}
