//! Where a figure stands among the lines of its page. The regions of the reading order say which column it is in; inside
//! the column it stands between its neighbours above and below it, after the text on its left and before the text on its right.

use std::collections::HashSet;

use super::lines::Line;
use super::page::Page;
use crate::pdf::BoundingBox;

/// A figure stands in every column that holds at least this share of its width.
const MIN_SHARE_IN_COLUMN: f32 = 0.15;
/// The middle of a line of text, as a share of its size above the baseline.
const LINE_MIDDLE_RATIO: f32 = 0.3;

/// A figure over several columns cuts them: all columns are read down to it before any goes on below it.
pub fn cut_columns_at_wide_figures(page: &mut Page, figures: &[BoundingBox]) {
    for figure in figures {
        let columns = columns_of(&page.areas, &box_regions(page.lines.iter()), figure);
        let cut = middle_of(figure);
        let in_columns = |line: &Line| columns.contains(&line.region);
        let is_lower = |line: &Line| in_columns(line) && height(line) < cut;
        let has_both_parts = page.lines.iter().any(is_lower) && page.lines.iter().any(|line| in_columns(line) && !is_lower(line));
        if columns.len() < 2 || !has_both_parts {
            continue;
        }
        let first_new = page.areas.len();
        for &column in &columns {
            page.areas.push(BoundingBox { top: cut, ..page.areas[column] });
            page.areas[column].bottom = cut;
        }
        let mut lower: Vec<Line> = page.lines.extract_if(.., |line| is_lower(line)).collect();
        for line in &mut lower {
            line.region = first_new + columns.iter().position(|column| *column == line.region).unwrap_or_default();
        }
        let end = page.lines.iter().rposition(|line| columns.contains(&line.region)).map_or(0, |last| last + 1);
        page.lines.splice(end..end, lower);
    }
}

/// The place of a figure among the page's lines, which are in reading order: the index of the line it stands before.
pub fn place_among(lines: &[&Line], areas: &[BoundingBox], figure: &BoundingBox) -> usize {
    let columns = columns_of(areas, &box_regions(lines.iter().copied()), figure);
    let in_columns: Vec<usize> = (0..lines.len()).filter(|index| columns.contains(&lines[*index].region)).collect();
    let (Some(&first), Some(&last)) = (in_columns.first(), in_columns.last()) else {
        let next_column = columns.first().and_then(|column| lines.iter().position(|line| line.region > *column));
        return next_column.unwrap_or(lines.len());
    };
    let place = if columns.len() > 1 {
        in_columns.into_iter().find(|index| height(lines[*index]) < middle_of(figure)).unwrap_or(last + 1)
    } else {
        first + place_in_column(&lines[first..=last], figure)
    };
    // The lines of a box beside the figure's column can stand among those of the column: it stands before the whole box.
    let is_in_a_box_of_its_own = |index: usize| lines[index].in_box && !columns.contains(&lines[index].region);
    let is_inside = |index: usize| index > 0 && index < lines.len() && lines[index - 1].region == lines[index].region && is_in_a_box_of_its_own(index);
    (0..=place).rev().find(|index| !is_inside(*index)).unwrap_or(place)
}

/// The regions that are drawn boxes (`frames`).
fn box_regions<'a>(lines: impl Iterator<Item = &'a Line>) -> HashSet<usize> {
    lines.filter(|line| line.in_box).map(|line| line.region).collect()
}

fn columns_of(areas: &[BoundingBox], boxes: &HashSet<usize>, figure: &BoundingBox) -> Vec<usize> {
    let middle = middle_of(figure);
    let at_this_height: Vec<usize> = (0..areas.len()).filter(|index| areas[*index].bottom <= middle && middle < areas[*index].top).collect();
    let share = |index: usize| areas[index].right.min(figure.right) - areas[index].left.max(figure.left);
    let holds_figure = |index: &usize| share(*index) >= figure.width() * MIN_SHARE_IN_COLUMN && share(*index) > 0.0;
    let holding: Vec<usize> = at_this_height.into_iter().filter(holds_figure).collect();
    // A drawn box is a region inside the region around it: a figure in the box is in the box only.
    let holding_boxes: Vec<&BoundingBox> = holding.iter().filter(|index| boxes.contains(index)).map(|index| &areas[*index]).collect();
    let encloses = |outer: &BoundingBox, inner: &BoundingBox| {
        outer != inner && outer.left <= inner.left && outer.right >= inner.right && outer.bottom <= inner.bottom && outer.top >= inner.top
    };
    holding.into_iter().filter(|outer| !holding_boxes.iter().any(|inner| encloses(&areas[*outer], inner))).collect()
}

fn place_in_column(lines: &[&Line], figure: &BoundingBox) -> usize {
    let overlap = |line: &Line, left: f32, right: f32| line.right.min(right) > line.left.max(left);
    let shares = |line: &Line| overlap(line, figure.left, figure.right);
    let is_above = |line: &Line| height(line) >= middle_of(figure);
    let neighbours = || lines.iter().enumerate().filter(|(_, line)| shares(line));
    let above = neighbours().filter(|(_, line)| is_above(line)).min_by(|(a, one), (b, other)| height(one).total_cmp(&height(other)).then(b.cmp(a)));
    let below = neighbours().filter(|(_, line)| !is_above(line)).max_by(|(a, one), (b, other)| height(one).total_cmp(&height(other)).then(b.cmp(a)));
    let (mut from, mut to) = (above.map_or(0, |(index, _)| index + 1), below.map_or(lines.len(), |(index, _)| index));
    let nearest = |from: usize, to: usize| match (above, below) {
        (Some((_, above)), Some((_, below))) if height(above) - figure.top > figure.bottom - height(below) => to,
        (None, Some(_)) => to,
        _ => from,
    };
    if from > to {
        return nearest(from, to);
    }
    // A short line beside the figure's neighbour is part of the same text, also when it ends before the figure starts.
    let belongs_to = |neighbour: Option<(usize, &&Line)>, line: &Line| neighbour.is_some_and(|(_, other)| overlap(line, other.left, other.right));
    to = (from..to).find(|index| height(lines[*index]) < figure.bottom && belongs_to(below, lines[*index])).unwrap_or(to);
    from = (from..to).rev().find(|index| height(lines[*index]) > figure.top && belongs_to(above, lines[*index])).map_or(from, |last| last + 1);

    let is_beside = |line: &Line| height(line) >= figure.bottom && height(line) <= figure.top + line.size;
    let is_on_the_left = |index: &usize| lines[*index].right <= figure.left;
    let is_on_the_right = |index: &usize| lines[*index].left >= figure.right;
    if let Some(start) = (from..to).find(|index| is_on_the_left(index) && is_beside(lines[*index])) {
        // Text that goes on under the figure or past it (`beside_text`) runs around it; text that doesn't is a column of its own.
        let runs_around = belongs_to(below, lines[start]) || lines[start].beside_block.right.is_some();
        return if runs_around { start } else { (start..to).find(|index| !is_on_the_left(index)).unwrap_or(to) };
    }
    if let Some(start) = (from..to).find(|index| is_on_the_right(index) && is_beside(lines[*index])) {
        return start;
    }
    if above.is_none() && below.is_none() {
        return lines.iter().position(|line| !is_above(line)).unwrap_or(lines.len());
    }
    nearest(from, to)
}

fn height(line: &Line) -> f32 {
    line.baseline + line.size * LINE_MIDDLE_RATIO
}

fn middle_of(figure: &BoundingBox) -> f32 {
    (figure.top + figure.bottom) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;
    use crate::pdf::TextRun;

    fn bbox(left: f32, bottom: f32, right: f32, top: f32) -> BoundingBox {
        BoundingBox { left, bottom, right, top }
    }

    fn prose(baseline: f32) -> TextRun {
        run("one two three four five six seven eight nine ten", 54.0, baseline, 10.0, "Body")
    }

    fn place(runs: &[TextRun], figure: BoundingBox) -> usize {
        let lines = lines_of(runs);
        place_among(&lines.iter().collect::<Vec<_>>(), &[bbox(0.0, 0.0, 612.0, 792.0)], &figure)
    }

    #[test]
    fn a_figure_stands_before_the_short_line_under_it_and_before_the_text_on_its_right() {
        let centered = [prose(700.0), run("Keys:", 54.0, 480.0, 10.0, "Body"), prose(466.0)];
        assert_eq!(place(&centered, bbox(160.0, 500.0, 240.0, 680.0)), 1);
        let beside = [prose(700.0), run("A tip about", 130.0, 640.0, 10.0, "Body"), run("the lamp.", 130.0, 628.0, 10.0, "Body"), prose(560.0)];
        assert_eq!(place(&beside, bbox(60.0, 610.0, 110.0, 655.0)), 1);
        assert_eq!(place(&centered[..1], bbox(160.0, 500.0, 240.0, 680.0)), 1);
    }

    #[test]
    fn the_text_on_the_left_of_a_figure_is_read_before_it() {
        let text = |row: f32| run("a short text", 54.0, 600.0 - row * 12.0, 10.0, "Body");
        let slide = [run("Title", 54.0, 660.0, 20.0, "Body"), text(0.0), text(1.0), text(2.0), run("under it", 310.0, 480.0, 10.0, "Body")];
        assert_eq!(place(&slide, bbox(300.0, 500.0, 500.0, 610.0)), 4);
    }

    #[test]
    fn a_figure_stands_before_the_text_that_runs_around_it() {
        let short = |row: f32| run("a short text", 54.0, 600.0 - row * 12.0, 10.0, "Body");
        assert_eq!(place(&[prose(640.0), short(0.0), short(1.0), short(2.0), prose(480.0)], bbox(150.0, 500.0, 290.0, 610.0)), 1);
    }

    #[test]
    fn of_two_pictures_in_a_row_each_stands_before_its_own_caption() {
        let runs = [prose(700.0), run("left", 60.0, 480.0, 10.0, "Body"), run("right", 220.0, 479.0, 8.0, "Body"), prose(440.0)];
        assert_eq!(lines_of(&runs).len(), 3, "the two captions are one line here");
        let apart = [prose(700.0), run("left", 60.0, 480.0, 10.0, "Body"), run("right", 220.0, 468.0, 10.0, "Body"), prose(440.0)];
        assert_eq!((place(&apart, bbox(60.0, 500.0, 180.0, 660.0)), place(&apart, bbox(220.0, 500.0, 290.0, 660.0))), (1, 2));
    }

    #[test]
    fn a_figure_without_neighbours_goes_by_its_height() {
        let runs = [prose(700.0), prose(400.0), run("right column top", 350.0, 700.0, 10.0, "Body"), run("right column end", 350.0, 688.0, 10.0, "Body")];
        assert_eq!(place(&runs, bbox(60.0, 450.0, 250.0, 600.0)), 1);
        assert_eq!(place(&runs, bbox(350.0, 300.0, 500.0, 600.0)), 4);
        assert_eq!(place(&[], bbox(0.0, 0.0, 10.0, 10.0)), 0);
    }

    /// A title over two columns of four lines each, with a picture at the top of the right one or over both.
    fn page_with_columns() -> Page {
        let mut lines = lines_of(&[run("A title over both columns of the page", 54.0, 700.0, 10.0, "Body")]);
        for (region, left) in [(1, 54.0), (2, 320.0)] {
            let column = (0..4).map(|row| run("words of a column", left, if region == 2 { 500.0 } else { 660.0 } - row as f32 * 60.0, 10.0, "Body"));
            lines.extend(lines_of(&column.collect::<Vec<_>>()).into_iter().map(|line| Line { region, ..line }));
        }
        let areas = vec![bbox(0.0, 690.0, 612.0, 792.0), bbox(0.0, 0.0, 310.0, 690.0), bbox(310.0, 0.0, 612.0, 690.0)];
        Page { index: 1, width: 612.0, height: 792.0, quarter_turns: 0, embedded_label: None, lines, areas, slanted: Vec::new(), role: PageRole::Body }
    }

    #[test]
    fn a_picture_at_the_top_of_the_right_column_comes_after_the_left_column() {
        let page = page_with_columns();
        let lines: Vec<&Line> = page.lines.iter().collect();
        assert_eq!(place_among(&lines, &page.areas, &bbox(320.0, 520.0, 560.0, 680.0)), 5);
    }

    #[test]
    fn a_figure_over_both_columns_is_read_between_their_upper_and_lower_parts() {
        let mut page = page_with_columns();
        let figure = bbox(54.0, 560.0, 560.0, 590.0);
        cut_columns_at_wide_figures(&mut page, &[figure]);
        let regions: Vec<usize> = page.lines.iter().map(|line| line.region).collect();
        assert_eq!(regions, [0, 1, 1, 3, 3, 4, 4, 4, 4]);
        let lines: Vec<&Line> = page.lines.iter().collect();
        assert_eq!(place_among(&lines, &page.areas, &figure), 3);
    }
}
