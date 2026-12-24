//! Small notes set in the margin beside the text (`Old harbor` next to a paragraph). They stand on the rows of the text, so they
//! would end up in the middle of its sentences: they are kept apart and become silent notes after their page.

use super::footnotes::Footnote;
use super::lines::{Line, LineRole};
use super::page::Page;
use crate::pdf::{BoundingBox, TextRun};

/// Margin notes are at most this share of the text's size.
const MAX_SIZE_RATIO: f32 = 0.85;
/// They stand clear of the text by at least this share of its size.
const MIN_DISTANCE_RATIO: f32 = 0.5;
/// Fewer chars than this in the text's size say nothing about where the text ends.
const MIN_TEXT_CHARS: usize = 200;
/// Lines of one note are at most this many of their sizes apart.
const MAX_LINE_PITCH_RATIO: f32 = 2.0;
/// Longer text beside the body is a sidebar, which is read as text.
const MAX_NOTE_WORDS: usize = 15;

/// The runs of margin notes, and all others. What stands with a picture beside the text (`is_of_picture`) is no note but its caption.
pub fn split_margin_notes(runs: Vec<&TextRun>, is_of_picture: impl Fn(&TextRun) -> bool) -> (Vec<&TextRun>, Vec<&TextRun>) {
    let Some(size) = text_size(&runs) else { return (Vec::new(), runs) };
    let is_text = |run: &TextRun| run.font_size > size * MAX_SIZE_RATIO;
    let text = || runs.iter().filter(|run| is_text(run));
    let left = text().map(|run| run.bbox.left).fold(f32::INFINITY, f32::min) - size * MIN_DISTANCE_RATIO;
    let right = text().map(|run| run.bbox.right).fold(f32::NEG_INFINITY, f32::max) + size * MIN_DISTANCE_RATIO;
    let bottom = text().map(|run| run.baseline).fold(f32::INFINITY, f32::min);
    let top = text().map(|run| run.baseline).fold(f32::NEG_INFINITY, f32::max);
    let is_in_margin = |run: &TextRun| (run.bbox.right < left || run.bbox.left > right) && (bottom - size..=top + size).contains(&run.baseline);
    let is_margin_note = |run: &&TextRun| !is_text(run) && is_in_margin(run) && !is_of_picture(run);
    let (notes, others): (Vec<&TextRun>, Vec<&TextRun>) = runs.iter().copied().partition(is_margin_note);
    if longest_note(&notes) <= MAX_NOTE_WORDS { (notes, others) } else { (Vec::new(), runs) }
}

/// The words of the longest stretch of lines at line distance.
fn longest_note(notes: &[&TextRun]) -> usize {
    let mut sorted = notes.to_vec();
    sorted.sort_by(|one, other| other.baseline.total_cmp(&one.baseline));
    let (mut longest, mut words) = (0, 0);
    let mut previous: Option<&TextRun> = None;
    for run in sorted {
        let goes_on = previous.is_some_and(|upper| upper.baseline - run.baseline <= run.font_size * MAX_LINE_PITCH_RATIO);
        words = if goes_on { words } else { 0 } + run.text.split_whitespace().count();
        longest = longest.max(words);
        previous = Some(run);
    }
    longest
}

/// The size most of the page's chars have.
fn text_size(runs: &[&TextRun]) -> Option<f32> {
    let mut sizes: Vec<(f32, usize)> = runs.iter().map(|run| (run.font_size, run.text.chars().count())).collect();
    sizes.sort_by(|one, other| one.0.total_cmp(&other.0));
    let total: usize = sizes.iter().map(|(_, chars)| chars).sum();
    let mut seen = 0;
    let (size, _) = sizes.into_iter().find(|(_, chars)| {
        seen += chars;
        seen * 2 >= total
    })?;
    (total >= MIN_TEXT_CHARS).then_some(size)
}

/// The page's margin notes from top to bottom, without labels that belong to a figure.
pub fn margin_notes(page: &mut Page, figures: &[BoundingBox]) -> Vec<Footnote> {
    let mut notes: Vec<Footnote> = Vec::new();
    for line in page.lines.iter_mut().filter(|line| line.role == LineRole::MarginNote) {
        let middle = (line.left + line.right) / 2.0;
        if figures.iter().any(|figure| (figure.left..=figure.right).contains(&middle) && (figure.bottom..=figure.top).contains(&line.baseline)) {
            line.role = LineRole::InsideFigure;
            continue;
        }
        match notes.last_mut().filter(|note| note.lines.last().is_some_and(|upper| is_next_line(upper, line))) {
            Some(note) => note.lines.push(line.clone()),
            None => notes.push(Footnote { page: page.index, mark: String::new(), lines: vec![line.clone()] }),
        }
    }
    notes
}

fn is_next_line(upper: &Line, lower: &Line) -> bool {
    let pitch = upper.baseline - lower.baseline;
    pitch > 0.0 && pitch <= lower.size * MAX_LINE_PITCH_RATIO
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn text_beside(note: TextRun) -> Vec<TextRun> {
        let body = (0..8).map(|row| run("the keeper carries the lamp to the river", 72.0, 700.0 - row as f32 * 14.0, 11.0, "Body"));
        body.chain([note]).collect()
    }

    fn notes_of(runs: &[TextRun]) -> Vec<&str> {
        split_margin_notes(runs.iter().collect(), |_| false).0.into_iter().map(|run| run.text.as_str()).collect()
    }

    #[test]
    fn small_text_beside_the_body_is_a_margin_note() {
        assert_eq!(notes_of(&text_beside(run("Old harbor", 440.0, 686.0, 8.0, "Italic"))), ["Old harbor"]);
        assert_eq!(notes_of(&text_beside(run("The lamp", 20.0, 686.0, 8.0, "Italic"))), ["The lamp"]);
    }

    #[test]
    fn a_sidebar_is_text() {
        let mut runs = text_beside(run("a small box beside the text", 440.0, 686.0, 8.0, "Body"));
        runs.extend((1..4).map(|row| run("tells more about the lamp", 440.0, 686.0 - row as f32 * 10.0, 8.0, "Body")));
        assert!(notes_of(&runs).is_empty());
    }

    #[test]
    fn text_of_the_bodys_size_over_it_or_above_it_is_not() {
        for other in [run("Right column", 440.0, 686.0, 11.0, "Body"), run("1", 200.0, 690.0, 7.0, "Body"), run("Chapter 2", 440.0, 760.0, 8.0, "Body")] {
            assert!(notes_of(&text_beside(other)).is_empty());
        }
    }
}
