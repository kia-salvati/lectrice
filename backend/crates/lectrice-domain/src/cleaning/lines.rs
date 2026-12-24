//! Rule 3: build lines from runs. Runs on one baseline join, and so do raised smaller runs
//! (superscripts), even when PDFium put a line break between them.

use std::collections::HashSet;
use std::ops::Range;

use super::fonts::FontStyle;
use super::junk::strip_inline_junk;
use super::normalize::normalize_text;
use super::small_forms::as_index;
use crate::pdf::TextRun;

/// Runs whose baselines differ by less than this share of the line's size are on the same line.
pub(super) const SAME_BASELINE_RATIO: f32 = 0.3;
/// A superscript is at most this share of the line's size…
const SUPERSCRIPT_MAX_SIZE_RATIO: f32 = 0.9;
/// …and its baseline is raised by at least this share (and at most `SUPERSCRIPT_MAX_RAISE_RATIO`).
const SUPERSCRIPT_MIN_RAISE_RATIO: f32 = 0.2;
const SUPERSCRIPT_MAX_RAISE_RATIO: f32 = 0.8;
/// An index is lowered by at most this share…
const SUBSCRIPT_MAX_DROP_RATIO: f32 = 0.5;
/// …and, to be shown as one (`2000₈`), by at least this share.
const SUBSCRIPT_MIN_DROP_RATIO: f32 = 0.1;
/// …and starts at most this share of the size from the end of its base.
const INDEX_MAX_GAP_RATIO: f32 = 0.3;
/// How far a run may start left of the previous run's right edge and still continue the line.
pub(super) const BACKTRACK_RATIO: f32 = 0.5;
/// A gap wider than this share of the size gets a space when no space char is there.
const WORD_GAP_RATIO: f32 = 0.1;
/// A gap wider than this share of the size separates table cells (book C's justified lines have word gaps above 1.2).
const CELL_GAP_RATIO: f32 = 2.0;
/// A letter at least this many times the size of the text beside it is a drop letter.
pub(super) const DROP_LETTER_RATIO: f32 = 2.0;
/// A drop letter may carry an opening quote.
const MAX_DROP_LETTER_CHARS: usize = 2;
/// Book C marks sub-items with a lone `o` instead of a bullet glyph.
const LETTER_BULLET: &str = "o";

/// What a later rule decided about a line. Only `Content` lines become blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRole {
    Content,
    RunningHeader,
    PageNumber,
    Footnote,
    Junk,
    InsideFigure,
    Watermark,
    MarginText,
    MarginNote,
}

/// One run inside a line, after Unicode normalization.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub text: String,
    pub left: f32,
    pub right: f32,
    pub size: f32,
    pub baseline: f32,
    pub font: String,
    pub superscript: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub page: u32,
    /// The reading region (text column) of the page the line is in, in reading order.
    pub region: usize,
    pub pieces: Vec<Piece>,
    /// The shown text; superscripts are included as they are and listed in `superscripts`.
    pub text: String,
    pub superscripts: Vec<Range<usize>>,
    /// Left edges of the cells (pieces separated by a wide gap); one entry for a normal line.
    pub cell_lefts: Vec<f32>,
    pub left: f32,
    pub right: f32,
    pub baseline: f32,
    pub size: f32,
    pub font: String,
    pub style: FontStyle,
    pub all_bold: bool,
    pub line_end_hyphen: bool,
    /// A row of a drawn table, with its cells already joined.
    pub is_grid_row: bool,
    /// Inside a drawn box that is a region of its own (`frames`): the box's own lines give its column.
    pub in_box: bool,
    /// Beside a block that the text wraps around: where the text starts or ends there.
    pub beside_block: Edges,
    pub role: LineRole,
}

/// The edges of a line's column that differ from the column's around it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Edges {
    pub left: Option<f32>,
    pub right: Option<f32>,
}

impl Line {
    pub fn char_count(&self) -> usize {
        self.text.chars().filter(|character| !character.is_whitespace()).count()
    }

    pub fn is_content(&self) -> bool {
        self.role == LineRole::Content
    }

    pub fn word_count(&self) -> usize {
        self.text.split_whitespace().count()
    }

    /// The text without the raised marks at its end: a full stop before a note's mark ends the sentence.
    pub fn text_before_marks(&self) -> &str {
        self.superscripts.iter().rev().fold(self.text.trim_end(), |text, mark| if mark.end >= text.len() { self.text[..mark.start].trim_end() } else { text })
    }

    pub fn has_cells(&self) -> bool {
        self.cell_lefts.len() > 1
    }
}

/// Two captions beside each other (under two pictures in a row) are two lines.
pub fn split_captions(line: Line, starts_caption: impl Fn(&str) -> bool) -> Vec<Line> {
    if !line.has_cells() {
        return vec![line];
    }
    let cells = split_cells(&line);
    if cells.len() < 2 || !cells.iter().all(|cell| starts_caption(&cell.text)) {
        return vec![line];
    }
    cells
}

/// The line's cells, each as a line of its own. A line can have thousands of cells: each piece is looked at and copied once.
pub fn split_cells(line: &Line) -> Vec<Line> {
    // `0.0` and `-0.0` are one edge; no edge is "not a number".
    let edge = |left: f32| (!left.is_nan()).then(|| if left == 0.0 { 0 } else { left.to_bits() });
    let starts: HashSet<u32> = line.cell_lefts.iter().skip(1).filter_map(|left| edge(*left)).collect();
    let cells: Vec<Vec<Piece>> = line.pieces.iter().fold(Vec::new(), |mut cells, piece| {
        match cells.last_mut() {
            Some(cell) if !edge(piece.left).is_some_and(|left| starts.contains(&left)) => cell.push(piece.clone()),
            _ => cells.push(vec![piece.clone()]),
        }
        cells
    });
    let part_of = |pieces: Vec<Piece>| {
        let JoinedPieces { text, superscripts, cell_lefts } = join_pieces(&pieces, false);
        let (size, font) = dominant_size_and_font(&pieces);
        Line {
            page: line.page,
            region: line.region,
            style: FontStyle::parse(&font),
            all_bold: pieces.iter().filter(|piece| !piece.superscript).all(|piece| FontStyle::parse(&piece.font).bold),
            size,
            font,
            left: pieces.iter().map(|piece| piece.left).fold(f32::INFINITY, f32::min),
            right: pieces.iter().map(|piece| piece.right).fold(f32::NEG_INFINITY, f32::max),
            baseline: line.baseline,
            line_end_hyphen: line.line_end_hyphen,
            is_grid_row: line.is_grid_row,
            in_box: line.in_box,
            beside_block: line.beside_block,
            role: line.role,
            pieces,
            text,
            superscripts,
            cell_lefts,
        }
    };
    cells.into_iter().map(part_of).collect()
}

/// Builds the lines of one region of a page from its runs, in reading order.
pub fn build_lines(page: u32, region: usize, runs: &[&TextRun]) -> Vec<Line> {
    let mut groups: Vec<Vec<&TextRun>> = Vec::new();
    // The last group's anchor, kept up as runs join it: a line can have tens of thousands of runs.
    let mut largest: Option<&TextRun> = None;
    for run in runs {
        match groups.last_mut() {
            Some(group) if continues_line(group, largest, run) => {
                group.push(run);
                largest = anchor_after(group, largest, 1);
            }
            _ => {
                groups.push(vec![run]);
                largest = Some(*run);
            }
        }
    }
    let groups = merge_split_lines(groups);
    groups.into_iter().filter_map(|group| make_line(page, region, &group)).collect()
}

/// The line's largest run (a drop letter doesn't count); `None` only for an empty group, which is never built.
fn anchor<'a>(group: &[&'a TextRun]) -> Option<&'a TextRun> {
    let text = if starts_with_drop_letter(group) { &group[1..] } else { group };
    text.iter().copied().max_by(|left, right| left.font_size.total_cmp(&right.font_size))
}

/// [`anchor`] of a group whose last `added` runs have just joined it, from the anchor it had before. Only the first two runs say
/// whether the group starts with a drop letter, so a longer group is not read again.
fn anchor_after<'a>(group: &[&'a TextRun], before: Option<&'a TextRun>, added: usize) -> Option<&'a TextRun> {
    let had = group.len().saturating_sub(added);
    let Some(before) = before.filter(|_| had >= 2) else { return anchor(group) };
    let later_of_the_largest = |largest: &'a TextRun, run: &'a TextRun| if run.font_size.total_cmp(&largest.font_size).is_ge() { run } else { largest };
    Some(group[had..].iter().copied().fold(before, later_of_the_largest))
}

fn starts_with_drop_letter(group: &[&TextRun]) -> bool {
    matches!(group, [first, second, ..] if is_drop_letter(first, second))
}

/// A big first letter whose paragraph starts beside its top.
fn is_drop_letter(letter: &TextRun, text: &TextRun) -> bool {
    let is_letter = letter.text.chars().count() <= MAX_DROP_LETTER_CHARS && letter.text.ends_with(char::is_alphabetic);
    let beside_top =
        text.bbox.left >= letter.bbox.right - text.font_size && text.bbox.left <= letter.bbox.right + text.font_size * 2.0 && text.baseline > letter.baseline;
    is_letter && letter.font_size >= text.font_size * DROP_LETTER_RATIO && beside_top && text.baseline < letter.bbox.top
}

/// `anchor` is [`anchor`] of `group`.
fn continues_line(group: &[&TextRun], anchor: Option<&TextRun>, run: &TextRun) -> bool {
    if let [letter] = group
        && is_drop_letter(letter, run)
    {
        return true;
    }
    let (Some(anchor), Some(previous)) = (anchor, group.last()) else { return false };
    let raise = run.baseline - anchor.baseline;
    let same_baseline = raise.abs() <= anchor.font_size * SAME_BASELINE_RATIO;
    let raised_smaller = is_raised_smaller(run.font_size, raise, anchor.font_size);
    let anchor_was_raised = is_raised_smaller(anchor.font_size, -raise, run.font_size);
    let moves_right = run.bbox.left >= previous.bbox.right - run.font_size.max(previous.font_size) * BACKTRACK_RATIO;
    // A drop letter or overprinted run may start left of the previous right edge but still extends the line.
    let extends_line = same_baseline && run.bbox.right > previous.bbox.right;
    let moves_right = moves_right || extends_line;
    let lowered_smaller = is_lowered_smaller(run.font_size, -raise, anchor.font_size);
    (same_baseline || raised_smaller || anchor_was_raised || lowered_smaller) && moves_right
}

pub(super) fn is_raised_smaller(size: f32, raise: f32, line_size: f32) -> bool {
    size <= line_size * SUPERSCRIPT_MAX_SIZE_RATIO && raise >= line_size * SUPERSCRIPT_MIN_RAISE_RATIO && raise <= line_size * SUPERSCRIPT_MAX_RAISE_RATIO
}

/// An index like the `0` of `b₀`.
pub(super) fn is_lowered_smaller(size: f32, drop: f32, line_size: f32) -> bool {
    size <= line_size * SUPERSCRIPT_MAX_SIZE_RATIO && (0.0..=line_size * SUBSCRIPT_MAX_DROP_RATIO).contains(&drop)
}

/// A short run set lower and smaller than its line is an index (the base of `2000₈`, the `2` of `H₂O`, the `i` of `xᵢ`): shown in
/// lowered characters, so it doesn't run into the text before it.
fn lowered_as_index(text: String, run: &TextRun, previous: Option<&&TextRun>, anchor: &TextRun) -> String {
    let drop = anchor.baseline - run.baseline;
    let is_index = drop >= anchor.font_size * SUBSCRIPT_MIN_DROP_RATIO && is_lowered_smaller(run.font_size, drop, anchor.font_size);
    // An index touches its base; a lower number further away is something else (a page number caught in the line).
    let touches_base = previous.is_some_and(|base| (run.bbox.left - base.bbox.right).abs() <= anchor.font_size * INDEX_MAX_GAP_RATIO);
    if !is_index || !touches_base {
        return text;
    }
    as_index(text.trim()).unwrap_or(text)
}

/// PDFium sometimes splits one visual line into consecutive groups; join them back.
fn merge_split_lines(groups: Vec<Vec<&TextRun>>) -> Vec<Vec<&TextRun>> {
    let mut merged: Vec<Vec<&TextRun>> = Vec::new();
    let mut largest: Option<&TextRun> = None;
    for group in groups {
        match merged.last_mut() {
            Some(previous) if continues_line(previous, largest, group[0]) => {
                let added = group.len();
                previous.extend(group);
                largest = anchor_after(previous, largest, added);
            }
            _ => {
                largest = anchor(&group);
                merged.push(group);
            }
        }
    }
    merged
}

fn make_line(page: u32, region: usize, group: &[&TextRun]) -> Option<Line> {
    let anchor = anchor(group)?;
    let drop_letter = starts_with_drop_letter(group);
    let mut pieces: Vec<Piece> = group
        .iter()
        .enumerate()
        .map(|(index, run)| Piece {
            text: lowered_as_index(
                strip_inline_junk(&normalize_text(&run.text)).into_owned(),
                run,
                index.checked_sub(1).and_then(|previous| group.get(previous)),
                anchor,
            ),
            left: run.bbox.left,
            right: run.bbox.right,
            size: run.font_size,
            baseline: run.baseline,
            font: run.font_name.clone(),
            superscript: is_raised_smaller(run.font_size, run.baseline - anchor.baseline, anchor.font_size),
        })
        .collect();
    pieces.retain(|piece| !piece.text.trim().is_empty());
    if pieces.is_empty() {
        return None;
    }
    let (size, font) = dominant_size_and_font(&pieces);
    let JoinedPieces { text, superscripts, cell_lefts } = join_pieces(&pieces, drop_letter);
    let style = FontStyle::parse(&font);
    let all_bold = pieces.iter().filter(|piece| !piece.superscript).all(|piece| FontStyle::parse(&piece.font).bold);
    let baseline =
        pieces.iter().skip(usize::from(drop_letter && pieces.len() > 1)).find(|piece| !piece.superscript).map_or(anchor.baseline, |piece| piece.baseline);
    Some(Line {
        page,
        region,
        // The lines beside a drop letter are not indented; they start where its first line does.
        left: pieces.iter().skip(usize::from(drop_letter && pieces.len() > 1)).map(|piece| piece.left).fold(f32::INFINITY, f32::min),
        right: pieces.iter().map(|piece| piece.right).fold(f32::NEG_INFINITY, f32::max),
        baseline,
        size,
        font,
        style,
        all_bold,
        line_end_hyphen: group.last().is_some_and(|run| run.line_end_hyphen),
        text,
        superscripts,
        cell_lefts,
        pieces,
        is_grid_row: false,
        in_box: false,
        beside_block: Edges::default(),
        role: LineRole::Content,
    })
}

/// The size and font carrying the most chars (superscripts don't count).
fn dominant_size_and_font(pieces: &[Piece]) -> (f32, String) {
    let mut weights: Vec<(f32, &str, usize)> = Vec::new();
    for piece in pieces.iter().filter(|piece| !piece.superscript) {
        let chars = piece.text.chars().count();
        match weights.iter_mut().find(|(size, font, _)| (*size - piece.size).abs() < f32::EPSILON && *font == piece.font) {
            Some(entry) => entry.2 += chars,
            None => weights.push((piece.size, &piece.font, chars)),
        }
    }
    weights.iter().max_by_key(|(_, _, chars)| *chars).map_or_else(|| (pieces[0].size, pieces[0].font.clone()), |(size, font, _)| (*size, (*font).to_string()))
}

struct JoinedPieces {
    text: String,
    superscripts: Vec<Range<usize>>,
    cell_lefts: Vec<f32>,
}

fn join_pieces(pieces: &[Piece], drop_letter: bool) -> JoinedPieces {
    let mut text = String::new();
    let mut superscripts: Vec<Range<usize>> = Vec::new();
    let mut cell_lefts = vec![pieces[0].left];
    // Whether the text so far holds a letter, noted piece by piece: a line can have tens of thousands of pieces.
    let mut has_letters = false;
    for (index, piece) in pieces.iter().enumerate() {
        if let Some(previous) = index.checked_sub(1).map(|previous| &pieces[previous]) {
            let gap = piece.left - previous.right;
            let size = piece.size.max(previous.size);
            let after_drop_letter = drop_letter && index == 1;
            let needs_space = !after_drop_letter && !piece.superscript && gap > size * WORD_GAP_RATIO && !text.ends_with(' ') && !piece.text.starts_with(' ');
            if needs_space {
                text.push(' ');
            }
            // A gap after a bullet or a list number is a hanging indent, not a cell break.
            let after_words = has_letters && text.trim() != LETTER_BULLET;
            if gap > size * CELL_GAP_RATIO && after_words && !piece.superscript && !previous.superscript {
                cell_lefts.push(piece.left);
            }
        }
        let start = text.len();
        text.push_str(if piece.superscript { piece.text.trim() } else { &piece.text });
        has_letters = has_letters || text[start..].chars().any(char::is_alphabetic);
        if piece.superscript {
            // `-` and `3` drawn apart are one raised `-3`.
            match superscripts.last_mut() {
                Some(last) if last.end == start => last.end = text.len(),
                _ => superscripts.push(start..text.len()),
            }
        }
    }
    let trimmed_end = text.trim_end().len();
    text.truncate(trimmed_end);
    JoinedPieces { text, superscripts, cell_lefts }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pdf::BoundingBox;

    pub fn run(text: &str, left: f32, baseline: f32, size: f32, font: &str) -> TextRun {
        let width = text.chars().count() as f32 * size * 0.5;
        TextRun {
            pdf_page: 1,
            text: text.into(),
            font_name: font.into(),
            font_size: size,
            bbox: BoundingBox { left, bottom: baseline - size * 0.25, right: left + width, top: baseline + size * 0.8 },
            baseline,
            line_end_hyphen: false,
            slanted: false,
        }
    }

    /// A profile whose body is 10 pt `Body` at a 12 pt pitch, like the lines `run` makes.
    pub fn profile_of_body() -> crate::cleaning::profile::Profile {
        use crate::cleaning::page::{Page, PageRole};
        let lines = lines_of(&[run("body text", 54.0, 700.0, 10.0, "Body"), run("body text", 54.0, 688.0, 10.0, "Body")]);
        let page = Page {
            index: 1,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            areas: Vec::new(),
            slanted: Vec::new(),
            lines,
            role: PageRole::Body,
        };
        crate::cleaning::profile::Profile::from_pages(&[&page])
    }

    pub fn line_with_text(text: &str) -> Line {
        lines_of(&[run(text, 54.0, 500.0, 10.0, "Body")]).remove(0)
    }

    pub fn lines_of(runs: &[TextRun]) -> Vec<Line> {
        let references: Vec<&TextRun> = runs.iter().collect();
        build_lines(1, 0, &references)
    }

    #[test]
    fn a_lowered_smaller_number_is_an_index() {
        let lines =
            lines_of(&[run("in octal 2000", 54.0, 391.5, 15.0, "Body"), run("8", 152.0, 387.8, 11.2, "Body"), run(" and H", 158.0, 391.5, 15.0, "Body")]);
        assert_eq!(lines[0].text, "in octal 2000₈ and H");
    }

    #[test]
    fn a_lowered_letter_is_an_index_and_a_lowered_number_away_from_the_text_is_not() {
        let index = lines_of(&[run("each x", 54.0, 391.5, 15.0, "Body")]);
        let base_end = index[0].pieces[0].right;
        let lines = lines_of(&[run("each x", 54.0, 391.5, 15.0, "Body"), run("i", base_end, 387.8, 11.2, "Body")]);
        assert_eq!(lines[0].text, "each xᵢ");
        let lines = lines_of(&[run("each x", 54.0, 391.5, 15.0, "Body"), run("1", base_end + 40.0, 387.8, 11.2, "Body")]);
        assert_eq!(lines[0].text, "each x 1");
    }

    #[test]
    fn a_raised_smaller_run_joins_the_line_as_a_superscript() {
        let lines =
            lines_of(&[run("Foundation (LKFA)", 54.0, 273.3, 10.0, "Body"), run("1", 139.0, 276.9, 6.97, "Body"), run(".", 143.0, 273.3, 10.0, "Body")]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Foundation (LKFA)1.");
        assert_eq!(&lines[0].text[lines[0].superscripts[0].clone()], "1");
    }

    #[test]
    fn a_drop_letter_starts_the_first_line_beside_it() {
        let lines = lines_of(&[
            run("O", 50.0, 576.0, 40.0, "Body"),
            run("nce there was", 72.0, 600.0, 10.0, "Body"),
            run("a lamp by", 72.0, 588.0, 10.0, "Body"),
            run("the river.", 72.0, 576.0, 10.0, "Body"),
        ]);
        let texts: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, ["Once there was", "a lamp by", "the river."]);
        assert_eq!(lines[0].left, 72.0);
        assert!(lines.iter().all(|line| line.superscripts.is_empty()));
    }

    #[test]
    fn a_run_further_down_or_back_to_the_left_starts_a_new_line() {
        let lines =
            lines_of(&[run("first line", 54.0, 500.0, 10.0, "Body"), run("second", 54.0, 488.0, 10.0, "Body"), run("same", 200.0, 488.0, 10.0, "Body")]);
        let texts: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, ["first line", "second same"]);
    }

    #[test]
    fn wide_gaps_make_cells_and_words_get_spaces() {
        let lines = lines_of(&[run("create", 99.0, 420.0, 9.0, "Body"), run("POST", 200.0, 420.0, 9.0, "Body"), run("201", 225.0, 420.0, 9.0, "Body")]);
        assert_eq!(lines[0].text, "create POST 201");
        assert_eq!(lines[0].cell_lefts, [99.0, 200.0]);
    }

    #[test]
    fn dominant_font_and_bold_flags_come_from_the_chars() {
        let lines = lines_of(&[
            run("Use the ", 54.0, 400.0, 10.0, "Crimson-Roman"),
            run("kubectl", 90.0, 400.0, 10.0, "SourceCodePro-Bold"),
            run(" command now", 125.0, 400.0, 10.0, "Crimson-Roman"),
        ]);
        assert_eq!(lines[0].font, "Crimson-Roman");
        assert!(!lines[0].all_bold);
    }

    /// Each cell was a copy of the whole line, and each piece was looked for in the list of all cells.
    #[test]
    fn a_line_of_thousands_of_cells_is_split_with_one_copy_of_each_piece() {
        let count = 20_000;
        let runs: Vec<TextRun> = (0..count).map(|cell| run("ab", 54.0 + cell as f32 * 40.0, 500.0, 10.0, "Body")).collect();
        let started = std::time::Instant::now();

        let line = lines_of(&runs).remove(0);
        let cells = split_cells(&line);

        assert_eq!((line.cell_lefts.len(), cells.len()), (count, count));
        assert!(cells.iter().all(|cell| cell.text == "ab" && cell.pieces.len() == 1 && cell.baseline == 500.0 && !cell.has_cells()));
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "{:?}", started.elapsed());
    }

    #[test]
    fn a_piece_that_starts_where_an_earlier_cell_starts_is_a_cell_too() {
        let mut line =
            lines_of(&[run("Lamp", 54.0, 500.0, 10.0, "Body"), run("Mill", 200.0, 500.0, 10.0, "Body"), run("Gate", 400.0, 500.0, 10.0, "Body")]).remove(0);
        line.pieces[2].left = 200.0;
        let texts: Vec<String> = split_cells(&line).into_iter().map(|cell| cell.text).collect();
        assert_eq!(texts, ["Lamp", "Mill", "Gate"]);
    }

    #[test]
    fn the_anchor_kept_up_run_by_run_is_the_anchor_of_the_whole_group() {
        let mut seed = 0x2545_f491_u32;
        let mut size = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            [7.0, 10.0, 10.0, 12.0, 24.0][seed as usize % 5]
        };
        let drop_letter = [run("T", 54.0, 490.0, 30.0, "Body"), run("he lamp", 70.0, 500.0, 10.0, "Body")];
        let plain = [run("The", 54.0, 500.0, 10.0, "Body"), run(" lamp", 70.0, 500.0, 12.0, "Body")];
        for start in [&drop_letter, &plain] {
            let rest: Vec<TextRun> = (0..200).map(|index| run("ab", 120.0 + index as f32 * 12.0, 500.0, size(), "Body")).collect();
            let group: Vec<&TextRun> = start.iter().chain(&rest).collect();
            let mut kept = None;
            let mut joined = 0;
            for added in [1, 1, 1, 5, 1, 40, 2, 1].into_iter().cycle().take(60) {
                let added = added.min(group.len() - joined);
                joined += added;
                kept = anchor_after(&group[..joined], kept, added);
                let whole = anchor(&group[..joined]);
                assert!(kept.zip(whole).is_some_and(|(kept, whole)| std::ptr::eq(kept, whole)), "after {joined} runs");
            }
            assert_eq!(joined, group.len());
        }
    }
}
