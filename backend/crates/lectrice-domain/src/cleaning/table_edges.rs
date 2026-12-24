//! Rows of a table without lines that the white space between its columns leaves out: their text runs over a border, or starts a
//! little off its column. A short line set like the rows, at their left edge and in their pitch, is one of them.

use super::grids::{GridTable, cell_text};
use super::line_kinds::{ends_sentence, is_figure_caption, is_table_caption, starts_lowercase};
use super::tables::CELL_SEPARATOR;
use crate::pdf::{BoundingBox, TextRun};

/// Rows left out stand in the pitch of the others, give or take this share of it, and start where they do.
const SAME_PITCH_SHARE: f32 = 0.08;
const SAME_START: f32 = 1.5;
const MAX_ROW_WORDS: usize = 8;
/// Words further apart than this share of their size stand in two cells.
const MAX_WORD_GAP_RATIO: f32 = 2.0;
/// So many rows, most of them the same pitch apart, tell the pitch.
const MIN_PITCH_ROWS: usize = 3;

/// Gives the table the lines over and under it that are set like its rows. `text`: what is in no table; returns what is left of it.
pub fn take_rows_like_theirs<'a>(table: &mut GridTable, mut text: Vec<&'a TextRun>) -> Vec<&'a TextRun> {
    let Some(pitch) = row_pitch(table) else { return text };
    for up in [true, false] {
        for line in lines_like_rows(table, pitch, up, &text) {
            text.retain(|run| !line.iter().any(|taken| std::ptr::eq(*taken, *run)));
            let height = line.iter().map(|run| run.bbox).fold(line[0].bbox, BoundingBox::union);
            let bbox = BoundingBox { left: table.bbox.left, right: table.bbox.right.max(height.right), ..height };
            let row = TextRun { text: row_text(&line), bbox, line_end_hyphen: false, ..line[0].clone() };
            table.bbox = table.bbox.union(row.bbox);
            let at = if up { 0 } else { table.rows.len() };
            table.rows.insert(at, row);
        }
    }
    text
}

/// The lines over or under the table that are set like its rows, away from it. None when they are lines of running text: a paragraph can
/// end right over a table, in the type and pitch of its rows, or start right under it.
fn lines_like_rows<'a>(table: &GridTable, pitch: f32, up: bool, text: &[&'a TextRun]) -> Vec<Vec<&'a TextRun>> {
    let Some(edge) = (if up { table.rows.first() } else { table.rows.last() }) else { return Vec::new() };
    let is_same_type = |run: &TextRun| run.font_name == edge.font_name && (run.font_size - edge.font_size).abs() < f32::EPSILON;
    let mut lines: Vec<Vec<&TextRun>> = Vec::new();
    loop {
        let baseline = lines.last().map_or(edge.baseline, |line| line[0].baseline);
        let next = next_line(baseline, pitch, up, text).filter(|line| line.iter().all(|run| is_same_type(run)));
        if let (Some(line), Some(next)) = (lines.last(), &next)
            && (if up { reads_on(next, line) } else { reads_on(line, next) })
        {
            return Vec::new();
        }
        match next.filter(|line| is_like_a_row(line, table.text_left)) {
            Some(line) => lines.push(line),
            None => return lines,
        }
    }
}

/// The sentence of the upper line goes on in the lower one: that starts with a word, in lowercase or in a line too long for a row, or
/// under one.
fn reads_on(upper: &[&TextRun], lower: &[&TextRun]) -> bool {
    let (Some(last), Some(first)) = (upper.last(), lower.first()) else { return false };
    let is_long = |line: &[&TextRun]| word_count(line) > MAX_ROW_WORDS;
    let starts_with_a_word = first.text.trim_start().starts_with(char::is_alphabetic);
    starts_with_a_word && !ends_sentence(&last.text) && (starts_lowercase(&first.text) || is_long(upper) || is_long(lower))
}

/// The texts of a line, those far apart as cells.
fn row_text(line: &[&TextRun]) -> String {
    let cells = line.chunk_by(|one, other| other.bbox.left - one.bbox.right <= one.font_size * MAX_WORD_GAP_RATIO);
    cells.map(|cell| cell_text(cell[0].pdf_page, cell)).collect::<Vec<_>>().join(CELL_SEPARATOR)
}

/// The distance between two rows of the table, when most have the same.
fn row_pitch(table: &GridTable) -> Option<f32> {
    let mut pitches: Vec<f32> = table.rows.windows(2).map(|pair| pair[0].baseline - pair[1].baseline).collect();
    pitches.sort_by(f32::total_cmp);
    let usual = pitches.get(pitches.len() / 2).copied().filter(|usual| *usual > 0.0)?;
    let same = pitches.iter().filter(|pitch| is_pitch(**pitch, usual)).count();
    (table.rows.len() >= MIN_PITCH_ROWS && same * 2 > pitches.len()).then_some(usual)
}

fn is_pitch(distance: f32, pitch: f32) -> bool {
    (distance - pitch).abs() <= pitch * SAME_PITCH_SHARE
}

/// The line of text one pitch over or under the `baseline`, from the left.
fn next_line<'a>(baseline: f32, pitch: f32, up: bool, text: &[&'a TextRun]) -> Option<Vec<&'a TextRun>> {
    let distance = |run: &TextRun| if up { run.baseline - baseline } else { baseline - run.baseline };
    let mut line: Vec<&TextRun> = text.iter().copied().filter(|run| is_pitch(distance(run), pitch) && !run.text.trim().is_empty()).collect();
    line.sort_by(|one, other| one.bbox.left.total_cmp(&other.bbox.left));
    Some(line).filter(|line| !line.is_empty())
}

fn is_like_a_row(line: &[&TextRun], text_left: f32) -> bool {
    let (Some(first), Some(last)) = (line.first(), line.last()) else { return false };
    let starts_there = (first.bbox.left - text_left).abs() <= SAME_START;
    let is_caption = is_table_caption(&first.text) || is_figure_caption(&first.text);
    // The second line of a cell can end its sentence.
    let is_sentence = ends_sentence(&last.text) && !starts_lowercase(&first.text);
    starts_there && word_count(line) <= MAX_ROW_WORDS && !is_caption && !is_sentence
}

fn word_count(line: &[&TextRun]) -> usize {
    line.iter().map(|run| run.text.split_whitespace().count()).sum()
}
