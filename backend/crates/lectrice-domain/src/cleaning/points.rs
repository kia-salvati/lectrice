//! The points of a question, set at the right edge of the page beside its last line (`[3]`, `(4 marks)`). They are the end of that
//! line, but say nothing about where the text ends, and make no table of the questions: they are kept apart until the lines are built.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::line_kinds::ends_sentence;
use super::lines::{Line, SAME_BASELINE_RATIO, build_lines};
use super::reading_order::{Fragment, fragments_from_the_top};
use crate::pdf::TextRun;

static POINTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:[\[(]\s*\d{1,3}(?:\s*(?:marks?|points?|pts?\.?|p\.?))?\s*[\])]|\d{1,3}\s*(?:marks?|points?|pts\.?))$").expect("valid regex")
});

/// More text than this on a page is no exam paper.
const MAX_RUNS: usize = 3_000;
/// The white space between a question and its points, in sizes.
const MIN_GAP_RATIO: f32 = 1.5;
/// The points of all questions end at one edge…
const SAME_EDGE: f32 = 3.0;
/// …and so many of them show it.
const MIN_QUESTIONS: usize = 2;

/// The runs that are points, and all others.
pub fn take_points<'a>(runs: &[&'a TextRun]) -> (Vec<&'a TextRun>, Vec<&'a TextRun>) {
    let is_points = |run: &TextRun| POINTS.is_match(run.text.trim());
    if runs.len() > MAX_RUNS || runs.iter().filter(|run| is_points(run)).take(MIN_QUESTIONS).count() < MIN_QUESTIONS {
        return (Vec::new(), runs.to_vec());
    }
    let pieces = fragments_from_the_top(runs);
    let of_row = |row: &[Fragment]| {
        let last = row.iter().max_by(|one, other| one.left.total_cmp(&other.left))?;
        let question = row.iter().filter(|piece| piece.left < last.left).max_by(|one, other| one.right.total_cmp(&other.right))?;
        let [points] = last.runs[..] else { return None };
        let ends_question = question.runs.last().is_some_and(|run| ends_sentence(&runs[*run].text));
        (is_points(runs[points]) && ends_question && last.left - question.right >= last.size * MIN_GAP_RATIO).then_some(points)
    };
    let found: Vec<usize> = pieces.chunk_by(|one, other| (one.baseline - other.baseline).abs() <= one.size * SAME_BASELINE_RATIO).filter_map(of_row).collect();
    let ends_there = |index: &usize| {
        let edge = runs[*index].bbox.right;
        found.iter().filter(|other| (runs[**other].bbox.right - edge).abs() <= SAME_EDGE).take(MIN_QUESTIONS).count() >= MIN_QUESTIONS
    };
    let points: HashSet<*const TextRun> = found.iter().filter(|index| ends_there(index)).map(|index| std::ptr::from_ref(runs[*index])).collect();
    runs.iter().copied().partition(|run| points.contains(&std::ptr::from_ref(*run)))
}

/// Whether the line is the end of a question with its points beside it.
pub fn ends_with_points(line: &Line) -> bool {
    let [.., before, last] = &line.pieces[..] else { return false };
    POINTS.is_match(last.text.trim()) && last.left - before.right >= last.size * MIN_GAP_RATIO
}

/// Puts each of the `points` at the end of its line, whose text still ends where it did.
pub fn put_points_back(page: u32, lines: &mut Vec<Line>, points: &[&TextRun]) {
    for run in points {
        let is_left_of_it = |line: &&mut Line| (line.baseline - run.baseline).abs() <= run.font_size * SAME_BASELINE_RATIO && line.right <= run.bbox.left;
        let question = lines.iter_mut().filter(is_left_of_it).max_by(|one, other| one.right.total_cmp(&other.right));
        let region = question.as_ref().map_or(0, |line| line.region);
        let own = build_lines(page, region, &[run]);
        match question {
            Some(line) => {
                for part in own {
                    line.text = format!("{} {}", line.text.trim_end(), part.text);
                    line.pieces.extend(part.pieces);
                }
            }
            None => lines.extend(own),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn points_of(runs: &[TextRun]) -> Vec<&str> {
        take_points(&runs.iter().collect::<Vec<_>>()).0.into_iter().map(|run| run.text.as_str()).collect()
    }

    fn question(baseline: f32, end: &str, points: &str) -> [TextRun; 2] {
        [run(&format!("How far does the light reach on a clear night{end}"), 90.0, baseline, 10.0, "Body"), run(points, 500.0, baseline, 10.0, "Bold")]
    }

    #[test]
    fn numbers_at_one_edge_beside_the_ends_of_questions_are_points() {
        for (one, other) in [("[3]", "[5]"), ("(4 marks)", "(2 marks)"), ("6 points", "1 point ")] {
            let right = |points: &str| 500.0 - run(points, 500.0, 0.0, 10.0, "Bold").bbox.width();
            let runs: Vec<TextRun> = [(600.0, one), (540.0, other)]
                .into_iter()
                .flat_map(|(baseline, points)| {
                    let [text, _] = question(baseline, "?", points);
                    [text, run(points, right(points), baseline, 10.0, "Bold")]
                })
                .collect();
            assert_eq!(points_of(&runs), [one, other]);
        }
    }

    #[test]
    fn one_number_or_numbers_after_no_sentence_are_none() {
        assert!(points_of(&question(600.0, "?", "[3]")).is_empty());
        let rows: Vec<TextRun> = [question(600.0, "", "(3)"), question(585.0, "", "(4)")].into_iter().flatten().collect();
        assert!(points_of(&rows).is_empty());
        let prices: Vec<TextRun> = [question(600.0, ".", "12"), question(585.0, ".", "14")].into_iter().flatten().collect();
        assert!(points_of(&prices).is_empty());
    }
}
