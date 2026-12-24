//! Tables with a drawn grid: their lines and boxes say which cell each text is in, better than any gap between words does.
//! Each row of the grid becomes one line of text, its cells joined with ` | `.

use super::line_kinds::{ends_sentence, is_figure_caption, is_table_caption, list_glyph_length, starts_lowercase};
use super::lines::build_lines;
use super::table_headers::row_over;
use super::tables::{CELL_SEPARATOR, MAX_COLUMNS};
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, TextRun};

/// More lines and boxes than this on a page are no table.
const MAX_PIECES: usize = 1500;
const MAX_RUNS: usize = 5_000;
/// A box this close around its text, as a share of the text's size, is a highlight and no cell.
const MAX_HUG_RATIO: f32 = 0.3;
/// Pieces of one grid touch, give or take this many points.
const TOUCH: f32 = 3.0;
/// Edges up to this many points apart are one border (a box and its inner frame).
const SAME_EDGE: f32 = 4.0;
/// A row of a ruled table is at most this high.
const MAX_ROW_GAP: f32 = 80.0;
const MAX_COMPARED_BORDERS: usize = 50;
const MIN_COLUMN_WIDTH: f32 = 12.0;
const MIN_ROW_HEIGHT: f32 = 8.0;
/// A page has room for half as many rows. A grid with more is no table, and would take long to look through.
const MAX_ROWS: usize = 200;
/// A border between columns shows in this share of the rows, and one between rows along this share of the width: cells can be
/// merged, but the boxes of a diagram line up nowhere.
const MIN_COLUMN_SUPPORT: f32 = 0.6;
const MIN_ROW_SUPPORT: f32 = 0.4;
/// In a table at most this share of the pieces of text reaches over a border between columns.
const MAX_CROSSING_SHARE: f32 = 0.25;
const MIN_FILLED_CELLS: usize = 4;
/// The caption of a table stands this close to it, in points.
const MAX_CAPTION_GAP: f32 = 40.0;
/// An empty form has at least this many columns and rows, and names for all columns.
const MIN_FORM_LINES: usize = 3;
/// A label in a drawing has at most this many words.
const MAX_LABEL_WORDS: usize = 4;
/// …and one in so many may have up to this many.
const MAX_FIELD_WORDS: usize = 8;
const MIN_SHORT_PER_LONG_LABEL: usize = 5;
/// A table with at least so many rows between rules has a rule for each…
const MIN_RULED_ROWS: usize = 4;
/// …and the lines of one cell are at most this many sizes apart.
const MAX_LINE_PITCH_RATIO: f32 = 1.5;
/// Texts on the same row of a table stand on baselines this close, as a share of their size.
const SAME_ROW_RATIO: f32 = 0.3;
/// The letters of a row reach so far over its baseline, in sizes, whatever their font.
const MAX_ASCENT_RATIO: f32 = 1.2;
/// Rows of one table stand as high over the rule under them, give or take this many points.
const SAME_HEIGHT: f32 = 1.5;
const MIN_ROWS_ALIKE: usize = 2;

pub struct GridTable {
    pub bbox: BoundingBox,
    /// Where the text of its first column starts.
    pub text_left: f32,
    /// One run per row, top to bottom.
    pub rows: Vec<TextRun>,
}

/// The drawn tables of a page, and the runs that are in none of them.
pub fn take_grid_tables<'a>(runs: Vec<&'a TextRun>, graphics: &[&PageGraphic]) -> (Vec<GridTable>, Vec<&'a TextRun>) {
    let straight = graphics.iter().filter(|graphic| graphic.kind == GraphicKind::Straight).map(|graphic| graphic.bbox);
    let mut pieces: Vec<BoundingBox> = straight.take(MAX_PIECES + 1).collect();
    if pieces.len() > MAX_PIECES || runs.len() > MAX_RUNS {
        return (Vec::new(), runs);
    }
    pieces.retain(|piece| !runs.iter().any(|run| hugs(piece, run)));
    let mut left = runs;
    let mut tables = Vec::new();
    for group in join_rows(touching(&pieces), &left) {
        let Some(grid) = Grid::of(&group).map(|grid| grid.with_row_over(&left)) else { continue };
        let (inside, outside): (Vec<&TextRun>, Vec<&TextRun>) = left.iter().copied().partition(|run| grid.cell_of(run).is_some());
        let cut: Vec<TextRun> = inside.iter().flat_map(|run| cut_at(run, &grid.columns[1..grid.columns.len() - 1])).collect();
        // Text that runs on over the borders stands in no cells.
        let crossing = cut.len() - inside.len();
        if crossing as f32 > inside.len() as f32 * MAX_CROSSING_SHARE {
            continue;
        }
        if is_part_of_a_figure(&grid.bbox, &inside, &left) {
            continue;
        }
        if let Some(rows) = grid.rows_of(&cut.iter().collect::<Vec<_>>()) {
            let text_left = inside.iter().map(|run| run.bbox.left).fold(f32::INFINITY, f32::min);
            tables.push(GridTable { bbox: grid.bbox, text_left, rows });
            left = outside;
        }
    }
    (tables, left)
}

/// Boxes with short labels in them, and only other labels between them and the caption of a figure above. A table called a figure
/// has longer cells.
pub(super) fn is_part_of_a_figure(bbox: &BoundingBox, inside: &[&TextRun], runs: &[&TextRun]) -> bool {
    let words = |run: &TextRun| run.text.split_whitespace().count();
    let is_short = |run: &&TextRun| words(run) <= MAX_LABEL_WORDS;
    let above = |run: &&&TextRun| run.baseline > bbox.top;
    let caption = runs.iter().filter(above).filter(|run| is_figure_caption(&run.text)).map(|run| run.baseline).reduce(f32::min);
    let Some(caption) = caption else { return has_figure_caption_below(bbox, inside, runs) };
    let is_captioned_table = |run: &&&TextRun| is_table_caption(&run.text) && run.baseline < caption && run.baseline > bbox.bottom - MAX_CAPTION_GAP;
    if runs.iter().any(|run| is_captioned_table(&run)) {
        return false;
    }
    let caption_row = |run: &TextRun| (run.baseline - caption).abs() <= run.font_size;
    // The fields of a header can have a few longer names (`Notes (none, or one line)`) among the short ones, but no lists.
    let is_name = |run: &&TextRun| is_short(run) || words(run) <= MAX_FIELD_WORDS && !ends_sentence(&run.text) && list_glyph_length(&run.text) == 0;
    let long_names = inside.iter().filter(|run| !is_short(run)).count();
    let are_labels = inside.iter().all(is_name) && long_names * MIN_SHORT_PER_LONG_LABEL <= inside.len();
    are_labels && runs.iter().filter(above).filter(|run| run.baseline < caption && !caption_row(run)).all(is_short)
}

/// Boxes with nothing but short labels, right over the caption of a figure: the rows of a table have a number of cells each, and
/// its header; the fields of a drawing have rows of one wide field too.
fn has_figure_caption_below(bbox: &BoundingBox, inside: &[&TextRun], runs: &[&TextRun]) -> bool {
    let is_label = |run: &&TextRun| run.text.split_whitespace().count() <= MAX_LABEL_WORDS && !ends_sentence(&run.text);
    let is_under = |run: &&&TextRun| run.bbox.top <= bbox.bottom + TOUCH && run.bbox.left < bbox.right && run.bbox.right > bbox.left;
    let Some(next) = runs.iter().filter(is_under).max_by(|one, other| one.baseline.total_cmp(&other.baseline)) else { return false };
    let is_caption = is_figure_caption(&next.text) && bbox.bottom - next.bbox.top <= MAX_CAPTION_GAP;
    let is_alone = |run: &&TextRun| !inside.iter().any(|other| !std::ptr::eq(*run, *other) && (other.baseline - run.baseline).abs() <= run.font_size);
    is_caption && inside.iter().all(is_label) && inside.iter().any(is_alone)
}

/// A word processor's box or rule behind one piece of text: as long as the text, and no higher than its line.
fn hugs(piece: &BoundingBox, run: &TextRun) -> bool {
    let size = run.font_size;
    let on_its_line = piece.bottom >= run.baseline - size && piece.top <= run.baseline + size * 1.5;
    on_its_line && (piece.left - run.bbox.left).abs() <= size * MAX_HUG_RATIO && (piece.right - run.bbox.right).abs() <= size * MAX_HUG_RATIO
}

fn touching(pieces: &[BoundingBox]) -> Vec<Vec<BoundingBox>> {
    let mut groups: Vec<(BoundingBox, Vec<BoundingBox>)> = Vec::new();
    for piece in pieces {
        let mut joined = (*piece, vec![*piece]);
        while let Some(near) = groups.iter().position(|(bbox, _)| touches(bbox, &joined.0)) {
            let (bbox, others) = groups.swap_remove(near);
            joined.0 = joined.0.union(bbox);
            joined.1.extend(others);
        }
        groups.push(joined);
    }
    groups.into_iter().map(|(_, pieces)| pieces).collect()
}

/// A table with rules only between its rows falls apart into them. Stretches with the same outer edges and a common border
/// between columns, one close under the other, are one table, unless text between them runs over that border (a heading
/// between two tables).
fn join_rows(groups: Vec<Vec<BoundingBox>>, runs: &[&TextRun]) -> Vec<Vec<BoundingBox>> {
    let mut sized: Vec<(BoundingBox, Vec<BoundingBox>)> =
        groups.into_iter().filter_map(|pieces| Some((pieces.iter().copied().reduce(BoundingBox::union)?, pieces))).collect();
    sized.sort_by(|one, other| other.0.top.total_cmp(&one.0.top));
    let near = |one: f32, other: f32| (one - other).abs() <= SAME_EDGE;
    let shared_border = |bbox: &BoundingBox, upper: &[BoundingBox], lower: &[BoundingBox]| {
        let is_inner = |edge: f32| !near(edge, bbox.left) && !near(edge, bbox.right);
        let is_shared = |one: &&BoundingBox| is_inner(one.left) && lower.iter().take(MAX_COMPARED_BORDERS).any(|other| near(one.left, other.left));
        upper.iter().take(MAX_COMPARED_BORDERS).find(is_shared).map(|one| one.left)
    };
    let gap_runs_over = |upper: &BoundingBox, lower: &BoundingBox, border: f32| {
        let in_gap = |run: &&&TextRun| run.baseline < upper.bottom && run.baseline > lower.top && run.bbox.left < lower.right && run.bbox.right > lower.left;
        runs.iter().filter(in_gap).take(MAX_RUNS).any(|run| run.bbox.left < border - TOUCH && run.bbox.right > border + TOUCH)
    };
    let mut joined: Vec<(BoundingBox, Vec<BoundingBox>)> = Vec::new();
    for (bbox, pieces) in sized {
        let above = joined.iter_mut().rev().take(MAX_COMPARED_BORDERS).find(|(upper, others)| {
            let border = shared_border(&bbox, others, &pieces);
            near(upper.left, bbox.left)
                && near(upper.right, bbox.right)
                && upper.bottom - bbox.top <= MAX_ROW_GAP
                && border.is_some_and(|border| !gap_runs_over(upper, &bbox, border))
        });
        match above {
            Some((upper, others)) => {
                *upper = upper.union(bbox);
                others.extend(pieces);
            }
            None => joined.push((bbox, pieces)),
        }
    }
    joined.into_iter().map(|(_, pieces)| pieces).collect()
}

fn touches(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.left - b.right <= TOUCH && b.left - a.right <= TOUCH && a.bottom - b.top <= TOUCH && b.bottom - a.top <= TOUCH
}

struct Grid {
    bbox: BoundingBox,
    /// Left to right.
    columns: Vec<f32>,
    /// Bottom to top.
    rows: Vec<f32>,
}

impl Grid {
    fn of(pieces: &[BoundingBox]) -> Option<Self> {
        let bbox = pieces.iter().copied().reduce(BoundingBox::union)?;
        let beside = |edge: f32, at: f32| (edge - at).abs() <= SAME_EDGE;
        let rows = borders(pieces.iter().flat_map(|piece| [piece.bottom, piece.top]), MIN_ROW_HEIGHT, |y| {
            let drawn = pieces.iter().filter(|piece| beside(piece.bottom, y) || beside(piece.top, y)).map(|piece| (piece.left, piece.right));
            covered(drawn) >= bbox.width() * MIN_ROW_SUPPORT
        });
        let bands = rows.len().checked_sub(1).filter(|bands| (2..=MAX_ROWS).contains(bands))?;
        let columns = borders(pieces.iter().flat_map(|piece| [piece.left, piece.right]), MIN_COLUMN_WIDTH, |x| {
            let shows = |edge: fn(&BoundingBox) -> f32| {
                let in_band =
                    |band: &[f32]| pieces.iter().any(|piece| beside(edge(piece), x) && piece.bottom <= band[1] + TOUCH && piece.top >= band[0] - TOUCH);
                rows.windows(2).filter(|band| in_band(band)).count() as f32 >= bands as f32 * MIN_COLUMN_SUPPORT
            };
            // Cells end at a border on one side and start at it on the other. Highlights behind indented text only start there.
            shows(|piece| piece.left) && shows(|piece| piece.right)
        });
        (2..=MAX_COLUMNS).contains(&(columns.len().saturating_sub(1))).then_some(Self { bbox, columns, rows })
    }

    /// Many tables have no rule over their first row. It stands as high over its rule as other rows do, a line of text over the table doesn't.
    fn with_row_over(mut self, runs: &[&TextRun]) -> Self {
        let (Some(row), Some(top)) = (row_over(&self.bbox, runs), self.rows.last()) else { return self };
        let row_height = row.baseline - top;
        let height = |run: &TextRun| self.rows.iter().rev().find(|rule| **rule <= run.baseline).map(|rule| run.baseline - rule);
        let is_alike = |run: &&&TextRun| height(run).is_some_and(|height| (height - row_height).abs() <= SAME_HEIGHT);
        if runs.iter().filter(|run| self.cell_of(run).is_some()).filter(is_alike).take(MIN_ROWS_ALIKE).count() == MIN_ROWS_ALIKE {
            self.bbox.top = row.baseline + row.size * MAX_ASCENT_RATIO;
            self.rows.push(self.bbox.top);
        }
        self
    }

    /// The row (from the top) and column a run starts in.
    fn cell_of(&self, run: &TextRun) -> Option<(usize, usize)> {
        let middle = run.baseline + run.font_size * 0.3;
        let start = run.bbox.left + TOUCH;
        let band = |edges: &[f32], at: f32| edges.windows(2).position(|pair| pair[0] <= at && at < pair[1]);
        Some((self.rows.len() - 2 - band(&self.rows, middle)?, band(&self.columns, start)?))
    }

    /// `None` when the text doesn't fill at least two rows and two columns (the grid of a chart, a form).
    fn rows_of(&self, runs: &[&TextRun]) -> Option<Vec<TextRun>> {
        let column_count = self.columns.len() - 1;
        let mut cells: Vec<Vec<Vec<&TextRun>>> = vec![vec![Vec::new(); column_count]; self.rows.len() - 1];
        for run in runs {
            let (row, column) = self.cell_of(run)?;
            cells[row][column].push(run);
        }
        let filled = cells.iter().flatten().filter(|cell| !cell.is_empty()).count();
        let filled_columns = (0..column_count).filter(|column| cells.iter().filter(|row| !row[*column].is_empty()).count() >= 2).count();
        // The space between the boxes of a diagram is no column.
        let has_empty_column = (0..column_count).any(|column| cells.iter().all(|row| row[column].is_empty()));
        let full_rows = cells.iter().filter(|row| row.iter().filter(|cell| !cell.is_empty()).count() >= 2).count();
        let is_form = cells.len() >= MIN_FORM_LINES && column_count >= MIN_FORM_LINES && cells[0].iter().all(|cell| !cell.is_empty());
        // Most rows have a rule of their own when most of the space between two rules holds one name.
        let one_name = cells.iter().filter(|row| row[0].len() <= 1).count();
        let has_rules_between = cells.len() >= MIN_RULED_ROWS && one_name * 2 >= cells.len();
        let is_table = !has_empty_column && filled >= MIN_FILLED_CELLS && filled_columns >= 2 && full_rows >= 2;
        (is_table || is_form).then(|| cells.iter().flat_map(|row| split_rows(row, has_rules_between)).filter_map(|row| self.row_run(&row)).collect())
    }

    fn row_run(&self, cells: &[Vec<&TextRun>]) -> Option<TextRun> {
        let first = cells.iter().flatten().max_by(|one, other| one.baseline.total_cmp(&other.baseline))?;
        let bbox = cells.iter().flatten().map(|run| run.bbox).reduce(BoundingBox::union)?;
        let texts: Vec<String> = cells.iter().map(|cell| cell_text(first.pdf_page, cell)).collect();
        let text = texts.join(CELL_SEPARATOR).trim_end_matches([' ', '|']).to_string();
        Some(TextRun { text, bbox: BoundingBox { left: self.bbox.left, right: self.bbox.right, ..bbox }, line_end_hyphen: false, ..(*first).clone() })
    }
}

/// A grid with rules only under its header and at its end holds all its rows between two rules. Each name in the first column with
/// a cell beside it on its baseline starts a row of its own; a cell's second line stays with its row.
fn split_rows<'a>(cells: &[Vec<&'a TextRun>], has_rules_between: bool) -> Vec<Vec<Vec<&'a TextRun>>> {
    let Some((first, others)) = cells.split_first() else { return Vec::new() };
    let on_its_baseline = |name: &TextRun| others.iter().flatten().any(|run| (run.baseline - name.baseline).abs() <= name.font_size * SAME_ROW_RATIO);
    // The second line of a name goes on in lowercase.
    let starts_a_name = |name: &&&TextRun| !starts_lowercase(&name.text) && on_its_baseline(name);
    let mut starts: Vec<f32> = first.iter().filter(starts_a_name).map(|name| name.baseline).collect();
    starts.sort_by(|one, other| other.total_cmp(one));
    starts.dedup_by(|lower, upper| (*upper - *lower).abs() <= SAME_EDGE);
    // Where each row has its own rule, a name at line distance under another is its second line (`Beacon (level` over `4)`).
    if has_rules_between {
        let size = first.iter().map(|name| name.font_size).fold(0.0, f32::max);
        let lines = starts.clone();
        starts = lines
            .iter()
            .enumerate()
            .filter(|(index, line)| *index == 0 || lines[index - 1] - **line > size * MAX_LINE_PITCH_RATIO)
            .map(|(_, line)| *line)
            .collect();
    }
    if starts.len() < 2 {
        return vec![cells.to_vec()];
    }
    let mut rows = vec![vec![Vec::new(); cells.len()]; starts.len()];
    for (column, cell) in cells.iter().enumerate() {
        for run in cell {
            let row = starts.iter().rposition(|start| *start >= run.baseline - run.font_size * SAME_ROW_RATIO).unwrap_or_default();
            rows[row][column].push(*run);
        }
    }
    rows
}

/// Two cells can arrive as one piece of text. It is cut at the space nearest to each border it reaches over.
pub(super) fn cut_at(run: &TextRun, borders: &[f32]) -> Vec<TextRun> {
    let mut parts = Vec::new();
    let mut rest = run.clone();
    for border in borders {
        if rest.bbox.left > border - rest.font_size || rest.bbox.right < border + rest.font_size {
            continue;
        }
        let share = (border - rest.bbox.left) / rest.bbox.width();
        let at = (rest.text.len() as f32 * share) as usize;
        let Some(space) = rest.text.trim_end().match_indices(' ').map(|(index, _)| index).min_by_key(|index| index.abs_diff(at)) else { continue };
        let after = rest.text.split_off(space);
        parts.push(TextRun { text: rest.text.clone(), bbox: BoundingBox { right: *border - TOUCH, ..rest.bbox }, ..rest.clone() });
        rest = TextRun { text: after.trim_start().to_string(), bbox: BoundingBox { left: *border, ..rest.bbox }, ..rest };
    }
    parts.push(rest);
    parts
}

pub(super) fn cell_text(page: u32, runs: &[&TextRun]) -> String {
    let mut sorted = runs.to_vec();
    sorted.sort_by(|one, other| other.baseline.total_cmp(&one.baseline).then(one.bbox.left.total_cmp(&other.bbox.left)));
    build_lines(page, 0, &sorted).iter().map(|line| line.text.trim()).collect::<Vec<_>>().join(" ")
}

/// The distinct places among `edges` that are a border, in rising order and at least `distance` apart. The outer two always are.
fn borders(edges: impl Iterator<Item = f32>, distance: f32, is_border: impl Fn(f32) -> bool) -> Vec<f32> {
    let mut sorted: Vec<f32> = edges.filter(|edge| edge.is_finite()).collect();
    sorted.sort_by(f32::total_cmp);
    sorted.dedup_by(|next, kept| *next - *kept <= SAME_EDGE);
    let last = sorted.len().saturating_sub(1);
    let mut found: Vec<f32> = Vec::new();
    for (index, edge) in sorted.into_iter().enumerate() {
        let far_enough = found.last().is_none_or(|previous| edge - previous >= distance);
        if far_enough && (index == 0 || index == last || is_border(edge)) {
            found.push(edge);
        }
    }
    found
}

/// How much of a line these stretches cover together.
fn covered(stretches: impl Iterator<Item = (f32, f32)>) -> f32 {
    let mut sorted: Vec<(f32, f32)> = stretches.collect();
    sorted.sort_by(|one, other| one.0.total_cmp(&other.0));
    let (mut total, mut until) = (0.0, f32::NEG_INFINITY);
    for (left, right) in sorted {
        total += (right - left.max(until)).max(0.0);
        until = until.max(right);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn boxes(columns: &[f32], rows: &[f32]) -> Vec<PageGraphic> {
        let cell = |x: &[f32], y: &[f32]| PageGraphic {
            pdf_page: 1,
            kind: GraphicKind::Straight,
            bbox: BoundingBox { left: x[0], bottom: y[0], right: x[1], top: y[1] },
        };
        columns.windows(2).flat_map(|x| rows.windows(2).map(move |y| cell(x, y))).collect()
    }

    fn tables(runs: &[TextRun], graphics: &[PageGraphic]) -> (Vec<Vec<String>>, usize) {
        let (tables, left) = take_grid_tables(runs.iter().collect(), &graphics.iter().collect::<Vec<_>>());
        (tables.into_iter().map(|table| table.rows.into_iter().map(|row| row.text).collect()).collect(), left.len())
    }

    #[test]
    fn a_grid_of_more_rows_than_a_page_holds_is_no_table_and_takes_no_time() {
        let count = MAX_PIECES - 100;
        let frame = |index: usize| {
            let (left, bottom) = (10.0 + index as f32 * 4.5, 10.0 + index as f32 * 9.0);
            BoundingBox { left, bottom, right: 14_000.0 - (count - index) as f32 * 4.5, top: bottom + 8.5 }
        };
        let graphics: Vec<PageGraphic> = (0..count).map(|index| PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox: frame(index) }).collect();
        let runs = [run("Lamp", 7000.0, 312.0, 6.0, "Body"), run("River", 7200.0, 312.0, 6.0, "Body")];
        let started = std::time::Instant::now();
        let (found, left) = tables(&runs, &graphics);
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "took {:?}", started.elapsed());
        assert_eq!((found.len(), left), (0, 2));
    }

    #[test]
    fn cells_of_several_lines_and_empty_cells_come_from_the_grid() {
        let runs = [
            run("Lamp", 60.0, 586.0, 10.0, "Body"),
            run("Where it hangs", 160.0, 586.0, 10.0, "Body"),
            run("Copper", 60.0, 566.0, 10.0, "Body"),
            run("over the door", 160.0, 566.0, 10.0, "Body"),
            run("of the mill", 160.0, 554.0, 10.0, "Body"),
            run("nobody knows", 160.0, 526.0, 10.0, "Body"),
            run("Text under the table.", 60.0, 480.0, 10.0, "Body"),
        ];
        let (found, left) = tables(&runs, &boxes(&[55.0, 155.0, 300.0], &[520.0, 540.0, 580.0, 600.0]));
        assert_eq!(found, [["Lamp | Where it hangs", "Copper | over the door of the mill", " | nobody knows"]]);
        assert_eq!(left, 1);
    }

    #[test]
    fn two_cells_in_one_piece_of_text_are_cut_at_the_border() {
        let runs = [
            run("Lamp", 60.0, 586.0, 10.0, "Body"),
            run("Place", 130.0, 586.0, 10.0, "Body"),
            run("Copper lamps in harbor", 60.0, 566.0, 10.0, "Body"),
            run("Silver", 60.0, 546.0, 10.0, "Body"),
            run("mill", 130.0, 546.0, 10.0, "Body"),
        ];
        let (found, _) = tables(&runs, &boxes(&[55.0, 125.0, 300.0], &[540.0, 560.0, 580.0, 600.0]));
        assert_eq!(found, [["Lamp | Place", "Copper lamps | in harbor", "Silver | mill"]]);
        let prose: Vec<TextRun> = (0..3).map(|row| run("the lamps of the harbor burn all night long", 60.0, 586.0 - row as f32 * 20.0, 10.0, "Body")).collect();
        assert!(tables(&prose, &boxes(&[55.0, 125.0, 300.0], &[540.0, 560.0, 580.0, 600.0])).0.is_empty());
    }

    #[test]
    fn boxes_under_the_caption_of_a_figure_are_a_drawing_unless_a_table_caption_is_nearer() {
        let cells = || [586.0, 566.0].into_iter().flat_map(|y| [run("Lamp", 60.0, y, 10.0, "Body"), run("Port", 160.0, y, 10.0, "Body")]);
        let with = |text: &str, baseline: f32| cells().chain([run(text, 60.0, baseline, 10.0, "Body")]).collect::<Vec<_>>();
        let grid = boxes(&[55.0, 155.0, 300.0], &[560.0, 580.0, 600.0]);
        assert!(tables(&with("Figure 1.2 Two ports", 620.0), &grid).0.is_empty());
        assert_eq!(tables(&with("Table 1.2 Two ports", 620.0), &grid).0.len(), 1);
        let mut both = with("Figure 1.2 Two ports", 700.0);
        both.push(run("Table 1.3 Lamps and ports", 60.0, 540.0, 10.0, "Body"));
        assert_eq!(tables(&both, &grid).0.len(), 1);
    }

    #[test]
    fn an_empty_form_is_a_table_with_its_first_row() {
        let names = [run("One", 60.0, 586.0, 10.0, "Body"), run("Two", 160.0, 586.0, 10.0, "Body"), run("Three", 260.0, 586.0, 10.0, "Body")];
        let grid = boxes(&[55.0, 155.0, 255.0, 355.0], &[520.0, 540.0, 560.0, 580.0, 600.0]);
        assert_eq!(tables(&names, &grid).0, [["One | Two | Three"]]);
    }

    #[test]
    fn rules_between_the_rows_are_enough() {
        let runs: Vec<TextRun> = (0..3)
            .flat_map(|row| [run("Lamp", 60.0, 586.0 - row as f32 * 30.0, 10.0, "Body"), run("Place", 130.0, 586.0 - row as f32 * 30.0, 10.0, "Body")])
            .collect();
        let rules: Vec<PageGraphic> = (0..4).flat_map(|row| boxes(&[55.0, 125.0, 300.0], &[600.0 - row as f32 * 30.0, 600.5 - row as f32 * 30.0])).collect();
        assert_eq!(tables(&runs, &rules).0, [["Lamp | Place"; 3]]);
    }

    #[test]
    fn a_row_over_the_first_rule_is_of_the_table_and_a_line_of_text_is_not() {
        let row = |name: &str, baseline: f32| [run(name, 60.0, baseline, 10.0, "Body"), run("Place", 130.0, baseline, 10.0, "Body")];
        // The text beside the table says nothing about it.
        let beside = (0..4).map(|row| run("the paragraph beside it", 320.0, 590.0 - row as f32 * 12.0, 10.0, "Body"));
        let runs: Vec<TextRun> = [row("Lamp", 586.0), row("Mill", 566.0), row("Pier", 546.0)].concat().into_iter().chain(beside).collect();
        let rules: Vec<PageGraphic> = [580.0, 560.0, 540.0].into_iter().flat_map(|y| boxes(&[55.0, 125.0, 300.0], &[y, y + 0.5])).collect();
        assert_eq!(tables(&runs, &rules), (vec![["Lamp", "Mill", "Pier"].map(|name| format!("{name} | Place")).to_vec()], 4));
        let higher: Vec<TextRun> = [row("Lamp", 591.0), row("Mill", 566.0), row("Pier", 546.0)].concat();
        assert_eq!(tables(&higher, &rules).0, [["Mill | Place", "Pier | Place"]]);
    }

    #[test]
    fn a_heading_between_two_tables_of_one_width_keeps_them_apart() {
        let rows = |top: f32| {
            (0..2).flat_map(move |row| {
                [run("Lamp", 60.0, top - 14.0 - row as f32 * 20.0, 10.0, "Body"), run("Place", 130.0, top - 14.0 - row as f32 * 20.0, 10.0, "Body")]
            })
        };
        let mut runs: Vec<TextRun> = rows(600.0).chain(rows(500.0)).collect();
        let grids: Vec<PageGraphic> =
            boxes(&[55.0, 125.0, 300.0], &[560.0, 580.0, 600.0]).into_iter().chain(boxes(&[55.0, 125.0, 300.0], &[460.0, 480.0, 500.0])).collect();
        assert_eq!(tables(&runs, &grids).0.len(), 1, "close enough to be one table ruled row by row");
        runs.push(run("Chapter Two: The Mill", 55.0, 525.0, 16.0, "Body"));
        let (found, left) = tables(&runs, &grids);
        assert_eq!((found.len(), left), (2, 1));
    }

    #[test]
    fn highlights_behind_words_are_no_cells() {
        let words: Vec<TextRun> = (0..4)
            .flat_map(|row| [run("lamp ", 60.0, 586.0 - row as f32 * 14.0, 10.0, "Body"), run("of copper", 85.0, 586.0 - row as f32 * 14.0, 10.0, "Body")])
            .collect();
        let highlights: Vec<PageGraphic> = words
            .iter()
            .map(|run| PageGraphic {
                pdf_page: 1,
                kind: GraphicKind::Straight,
                bbox: BoundingBox { bottom: run.baseline - 4.0, top: run.baseline + 10.0, ..run.bbox },
            })
            .collect();
        assert_eq!(tables(&words, &highlights), (Vec::<Vec<String>>::new(), 8));
    }

    #[test]
    fn a_frame_a_chart_and_boxes_that_dont_line_up_are_no_tables() {
        let runs = [run("one", 60.0, 586.0, 10.0, "Body"), run("two", 60.0, 560.0, 10.0, "Body"), run("three", 160.0, 560.0, 10.0, "Body")];
        assert!(tables(&runs, &boxes(&[55.0, 300.0], &[520.0, 600.0])).0.is_empty());
        assert!(tables(&runs[..1], &boxes(&[55.0, 155.0, 300.0], &[520.0, 560.0, 600.0])).0.is_empty());
        let uneven: Vec<PageGraphic> = boxes(&[55.0, 120.0], &[580.0, 600.0])
            .into_iter()
            .chain(boxes(&[100.0, 230.0], &[560.0, 580.0]))
            .chain(boxes(&[190.0, 300.0], &[520.0, 560.0]))
            .collect();
        assert!(tables(&runs, &uneven).0.is_empty());
        let in_a_row: Vec<TextRun> = [586.0, 566.0].iter().flat_map(|y| [60.0, 210.0].map(|x| run("box", x, *y, 10.0, "Body"))).collect();
        let diagram = boxes(&[55.0, 125.0, 200.0, 300.0], &[560.0, 580.0, 600.0]);
        assert!(tables(&in_a_row, &diagram).0.is_empty());
    }

    #[test]
    fn a_grid_with_rules_only_around_its_body_has_a_row_for_each_name() {
        let runs = [
            run("Boat", 60.0, 586.0, 10.0, "Body"),
            run("Berth", 160.0, 586.0, 10.0, "Body"),
            run("Heron", 60.0, 560.0, 10.0, "Body"),
            run("Beside the crane", 160.0, 560.0, 10.0, "Body"),
            run("Old ferry", 60.0, 540.0, 10.0, "Body"),
            run("At the far end of the jetty", 160.0, 540.0, 10.0, "Body"),
            run("by the lamp", 160.0, 528.0, 10.0, "Body"),
            run("Painted rowing", 60.0, 508.0, 10.0, "Body"),
            run("boat", 60.0, 496.0, 10.0, "Body"),
            run("In the shed", 160.0, 508.0, 10.0, "Body"),
        ];
        let (found, _) = tables(&runs, &boxes(&[55.0, 155.0, 330.0], &[490.0, 575.0, 600.0]));
        assert_eq!(
            found,
            [["Boat | Berth", "Heron | Beside the crane", "Old ferry | At the far end of the jetty by the lamp", "Painted rowing boat | In the shed"]]
        );
    }
}
