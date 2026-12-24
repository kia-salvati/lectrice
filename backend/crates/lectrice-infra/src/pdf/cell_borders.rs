//! The drawn borders between the cells of a table. PDFium gives two short cells beside each other as one text (`Lamps 2 22`), because the
//! space between them is no wider than one between words. Only the line drawn in that space tells.

use std::collections::BTreeMap;

use lectrice_domain::{BoundingBox, GraphicKind, PageGraphic};

/// Lines are looked up by places this many points wide.
const PLACE: f32 = 0.5;
/// Letters may reach over a border by so much.
const MAX_OVERHANG: f32 = 0.5;
/// A border runs beside the letters from their baseline up to this share of their size.
const LETTER_HEIGHT_RATIO: f32 = 0.5;
/// A rule is this thin. A table without lines between its columns can still have a rule of its own under each cell: where two of them meet
/// is a border of the row over them. Under the last ones the text can go on.
const MAX_RULE_HEIGHT: f32 = 2.5;
const MIN_CELL_WIDTH: f32 = 8.0;
const MAX_JOINT_GAP: f32 = 2.0;
/// A row is at most this high. A border goes on over one that draws none (every second row of a table can be shaded).
const MAX_ROW_HEIGHT: f32 = 30.0;
/// So many lines are looked at to see whether one of them stands on a rule.
const MAX_LINES_OVER_A_RULE: usize = 500;
/// A space between two words holds one line, or the two sides of a double one. A page can draw thousands there.
const MAX_LINES_IN_A_SPACE: usize = 50;

/// From which height to which a border runs.
type Span = (f32, f32);

#[derive(Default)]
pub struct CellBorders {
    /// By place from the left: spans that don't overlap, from the bottom.
    spans: BTreeMap<i32, Vec<Span>>,
}

impl CellBorders {
    pub fn of(graphics: &[PageGraphic]) -> Self {
        let straight: Vec<BoundingBox> = graphics.iter().filter(|graphic| graphic.kind == GraphicKind::Straight).map(|graphic| graphic.bbox).collect();
        let (rules, upright): (Vec<BoundingBox>, Vec<BoundingBox>) = straight.into_iter().partition(|bbox| bbox.height() <= MAX_RULE_HEIGHT);
        let sides = upright.into_iter().flat_map(|bbox| [(bbox.left, (bbox.bottom, bbox.top)), (bbox.right, (bbox.bottom, bbox.top))]);
        let mut borders = Self::default();
        borders.add(sides);
        let joints: Vec<(f32, Span)> = rows_of_rules(rules).into_iter().filter(|rules| !borders.stand_on(rules)).flat_map(|rules| joints(&rules)).collect();
        borders.add(joints.into_iter());
        borders
    }

    fn add(&mut self, borders: impl Iterator<Item = (f32, Span)>) {
        for (left, span) in borders {
            self.spans.entry(place_of(left)).or_default().push(span);
        }
        for spans in self.spans.values_mut() {
            *spans = joined(std::mem::take(spans));
        }
    }

    /// Whether the table of these rules draws lines between its columns, and not only around itself: then the ends of its rules say nothing.
    fn stand_on(&self, rules: &[BoundingBox]) -> bool {
        let Some(row) = rules.iter().copied().reduce(BoundingBox::union) else { return false };
        let touches = |spans: &Vec<Span>| last_from(spans, row.top + MAX_JOINT_GAP).is_some_and(|(_, top)| top >= row.bottom - MAX_JOINT_GAP);
        let mut lines = self.spans.range(place_of(row.left + MAX_RULE_HEIGHT)..=place_of(row.right - MAX_RULE_HEIGHT));
        lines.by_ref().take(MAX_LINES_OVER_A_RULE).any(|(_, spans)| touches(spans)) || lines.next().is_some()
    }

    /// Whether a border stands between `left` and `right` beside letters of this size on this baseline.
    pub fn stand_between(&self, left: f32, right: f32, baseline: f32, size: f32) -> bool {
        let (from, to) = (place_of(left - MAX_OVERHANG), place_of(right + MAX_OVERHANG));
        let runs_beside = |spans: &Vec<Span>| last_from(spans, baseline).is_some_and(|(_, top)| top >= baseline + size * LETTER_HEIGHT_RATIO);
        from <= to && self.spans.range(from..=to).take(MAX_LINES_IN_A_SPACE).any(|(_, spans)| runs_beside(spans))
    }
}

fn place_of(edge: f32) -> i32 {
    (edge / PLACE).round() as i32
}

/// The highest of the spans that start at `height` or lower.
fn last_from(spans: &[Span], height: f32) -> Option<Span> {
    let above = spans.partition_point(|(bottom, _)| *bottom <= height);
    above.checked_sub(1).map(|last| spans[last])
}

/// The rules at one height that meet, from the left.
fn rows_of_rules(mut rules: Vec<BoundingBox>) -> Vec<Vec<BoundingBox>> {
    rules.retain(|rule| rule.width() >= MIN_CELL_WIDTH);
    rules.sort_by(|one, other| place_of(one.top).cmp(&place_of(other.top)).then(one.left.total_cmp(&other.left)));
    let meet = |one: &BoundingBox, other: &BoundingBox| place_of(one.top) == place_of(other.top) && (other.left - one.right).abs() <= MAX_JOINT_GAP;
    rules.chunk_by(meet).filter(|row| row.len() > 1).map(<[BoundingBox]>::to_vec).collect()
}

fn joints(rules: &[BoundingBox]) -> Vec<(f32, Span)> {
    rules.windows(2).map(|pair| (pair[1].left, (pair[1].bottom, pair[1].top + MAX_ROW_HEIGHT))).collect()
}

fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut joined: Vec<Span> = Vec::with_capacity(spans.len());
    for (bottom, top) in spans {
        match joined.last_mut() {
            Some(last) if bottom <= last.1 + MAX_ROW_HEIGHT => last.1 = last.1.max(top),
            _ => joined.push((bottom, top)),
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn straight(left: f32, bottom: f32, right: f32, top: f32) -> PageGraphic {
        PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox: BoundingBox { left, bottom, right, top } }
    }

    #[test]
    fn a_line_beside_the_letters_is_a_border_and_one_above_them_is_none() {
        let borders = CellBorders::of(&[straight(99.0, 80.0, 99.7, 95.0), straight(99.0, 95.0, 99.7, 120.0)]);
        assert!(borders.stand_between(94.0, 104.0, 85.0, 12.0));
        assert!(borders.stand_between(94.0, 104.0, 92.0, 12.0), "drawn in two pieces");
        assert!(!borders.stand_between(94.0, 104.0, 60.0, 12.0));
        assert!(!borders.stand_between(94.0, 104.0, 117.0, 12.0), "it ends beside them");
        let every_second_row = CellBorders::of(&[straight(50.0, 80.0, 99.0, 95.0), straight(50.0, 110.0, 99.0, 125.0)]);
        assert!(every_second_row.stand_between(94.0, 104.0, 100.0, 12.0));
        assert!(!borders.stand_between(102.0, 104.0, 85.0, 12.0));
        assert!(!CellBorders::default().stand_between(94.0, 104.0, 85.0, 12.0));
    }

    #[test]
    fn rules_that_meet_under_a_row_are_a_border_and_one_long_rule_is_none() {
        let cells = CellBorders::of(&[straight(50.0, 80.0, 100.0, 80.5), straight(100.0, 80.0, 140.0, 80.5)]);
        assert!(cells.stand_between(94.0, 104.0, 85.0, 12.0));
        assert!(!cells.stand_between(94.0, 104.0, 70.0, 12.0), "the text under the table");
        assert!(!CellBorders::of(&[straight(50.0, 80.0, 140.0, 80.5)]).stand_between(94.0, 104.0, 85.0, 12.0));
        let with_a_line_at = |left: f32| [straight(50.0, 80.0, 100.0, 80.5), straight(100.0, 80.0, 140.0, 80.5), straight(left, 60.0, left + 0.5, 80.0)];
        assert!(CellBorders::of(&with_a_line_at(140.0)).stand_between(94.0, 104.0, 85.0, 12.0), "a line around the table");
        assert!(!CellBorders::of(&with_a_line_at(70.0)).stand_between(94.0, 104.0, 85.0, 12.0), "a table with lines between its columns has them all");
    }

    /// As many lines as a page can have, all in one space or all over the page, and as many spaces between its words.
    #[test]
    fn thousands_of_lines_are_looked_up() {
        const LINES: usize = 14_000;
        for step in [0.0, 0.05] {
            let line = |index: usize| (300.0 + index as f32 * step, (index % 700) as f32);
            let lines = (0..LINES).map(line).map(|(left, bottom)| straight(left, bottom, left + 0.5, bottom + 9.0));
            let rules = (0..LINES).map(line).map(|(left, bottom)| straight(left, bottom, left + 10.0, bottom + 0.5));
            let graphics: Vec<PageGraphic> = lines.chain(rules).collect();
            let started = Instant::now();
            let borders = CellBorders::of(&graphics);
            let found = (0..100_000).filter(|index| borders.stand_between(300.0, 700.0, (index % 800) as f32, 5.0)).count();
            assert!(found > 0 && started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
        }
    }
}
