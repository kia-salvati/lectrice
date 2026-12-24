//! Marks that only point somewhere else: raised footnote marks (`¹`, `ⁱⁱ`, `*`) and citations (`[12]`, `[3, 4]`). A mark with a note
//! stays, unspoken, so the reader can match the two. Marks without one and citations are taken out and reported. Numbers in
//! brackets that cite nothing stay, and so do exponents, which are read aloud (`10⁶`, `m²`) when no note has their mark.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::footnote_places::{mark_of, marks_in};
use crate::cleaned::{CleanedBlock, RemovalRule, RemovedLine, TextSpan};
use crate::document::BlockKind;

static NOTE_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[⁰¹²³⁴⁵⁶⁷⁸⁹ᵃ-ᶻⁱⁿʰʲʳˡʷʸˢˣivx*†‡§¶,–\- ]+$").expect("valid regex"));
static CITATION_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[[A-Za-z+\d,–\- ]+\]\s*$").expect("valid regex"));
/// What stands between two citations in a row.
const CITATION_SEPARATORS: [char; 3] = [',', ';', ' '];
/// `m²`, `x³` and `10²²` are exponents; a footnote mark follows a word or punctuation. So is the power of `(a + b)²`, but not the mark after `(GWA)`.
const MAX_EXPONENT_BASE_LETTERS: usize = 2;
/// Units that are raised to a power.
const UNITS: [&str; 6] = ["mm", "cm", "dm", "km", "nm", "ft"];
const MAX_UNIT_LETTERS: usize = 2;

/// `cites_list`: the document has a reference list, so `[12]` is a citation and not just a number in brackets.
pub fn take_marks(blocks: &mut [CleanedBlock], cites_list: bool) -> Vec<RemovedLine> {
    let mut removed = Vec::new();
    let notes: HashSet<String> = blocks.iter().filter_map(mark_of).collect();
    let is_marked_text = |block: &&mut CleanedBlock| !matches!(block.kind, BlockKind::Code | BlockKind::Table | BlockKind::Figure | BlockKind::Footnote);
    for block in blocks.iter_mut().filter(is_marked_text) {
        // A wholly silent block (a footnote, a copyright page) is shown as it is.
        if block.spans.iter().any(|span| span.spoken) {
            take_from(&mut block.spans, &notes, cites_list, &mut removed);
        }
    }
    removed
}

/// Whether the span at `index` is a raised mark and no exponent.
pub fn is_note_mark(spans: &[TextSpan], index: usize) -> bool {
    let span = &spans[index];
    !span.spoken && !span.text.trim().is_empty() && NOTE_MARK.is_match(&span.text) && !is_exponent(&spans[..index])
}

fn take_from(spans: &mut Vec<TextSpan>, notes: &HashSet<String>, cites_list: bool, removed: &mut Vec<RemovedLine>) {
    let mut kept: Vec<TextSpan> = Vec::with_capacity(spans.len());
    let mut after_citation = false;
    let mut rest = std::mem::take(spans).into_iter().peekable();
    while let Some(mut span) = rest.next() {
        let rule = match () {
            () if span.spoken => None,
            () if NOTE_MARK.is_match(&span.text) && !is_exponent(&kept) => {
                (!marks_in(&span.text).any(|mark| notes.contains(&mark))).then_some(RemovalRule::NoteMark)
            }
            () if cites_list && CITATION_MARK.is_match(&span.text) => Some(RemovalRule::CitationMarker),
            () => None,
        };
        let next_is_citation = rest.peek().is_some_and(|next| !next.spoken && cites_list && CITATION_MARK.is_match(&next.text));
        let separates_citations = after_citation && next_is_citation && span.text.chars().all(|character| CITATION_SEPARATORS.contains(&character));
        match rule {
            Some(rule) => removed.push(RemovedLine { page_index: span.page_index, rule, text: span.text }),
            None if separates_citations => continue,
            None => {
                span.spoken |= NOTE_MARK.is_match(&span.text) && is_power(&kept) && !marks_in(&span.text).any(|mark| notes.contains(&mark));
                kept.push(span);
            }
        }
        after_citation = rule == Some(RemovalRule::CitationMarker);
    }
    *spans = kept;
}

fn is_exponent(before: &[TextSpan]) -> bool {
    let Some(text) = before.last().map(|span| span.text.trim_end()) else { return false };
    let letters = last_letters(text, MAX_EXPONENT_BASE_LETTERS + 1).chars().count();
    text.ends_with(|character: char| character.is_ascii_digit()) || ends_with_formula(text) || (1..=MAX_EXPONENT_BASE_LETTERS).contains(&letters)
}

/// A number, a formula, one letter (`x²`) or a unit of length (`km²`) before a raised number: a power to read aloud. Two letters
/// may be a word with a mark (`is¹`).
fn is_power(before: &[TextSpan]) -> bool {
    let Some(text) = before.last().map(|span| span.text.trim_end()) else { return false };
    let word = last_letters(text, MAX_UNIT_LETTERS + 1);
    text.ends_with(|character: char| character.is_ascii_digit()) || ends_with_formula(text) || word.chars().count() == 1 || UNITS.contains(&word.as_str())
}

/// The letters `text` ends with, at most `limit` of them: a span can be a whole paragraph of letters, and a paragraph can
/// hold thousands of marks.
fn last_letters(text: &str, limit: usize) -> String {
    let letters: Vec<char> = text.chars().rev().take(limit).take_while(|character| character.is_alphabetic()).collect();
    letters.into_iter().rev().collect()
}

/// Whether the bracket that closes here holds a formula: an operator, or only short names and numbers.
fn ends_with_formula(text: &str) -> bool {
    let Some((_, inside)) = text.strip_suffix(')').and_then(|text| text.rsplit_once('(')) else { return false };
    let has_operator = inside.contains(['+', '−', '*', '/', '=', '×', '·']);
    has_operator || inside.split(|character: char| !character.is_alphanumeric()).all(|name| name.len() <= MAX_EXPONENT_BASE_LETTERS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(parts: &[(&str, bool)]) -> CleanedBlock {
        let spans = parts.iter().map(|(text, spoken)| TextSpan { text: (*text).into(), page_index: 1, spoken: *spoken }).collect();
        CleanedBlock { kind: BlockKind::Paragraph, level: None, page_index: 1, spans, figure: None }
    }

    fn after(parts: &[(&str, bool)], cites_list: bool) -> (String, usize) {
        let mut blocks = [block(parts)];
        let removed = take_marks(&mut blocks, cites_list);
        (blocks[0].spans.iter().map(|span| span.text.as_str()).collect(), removed.len())
    }

    #[test]
    fn note_marks_go_and_exponents_stay() {
        assert_eq!(after(&[("the lamp", true), ("³", false), (" burned.", true), ("ii", false)], false), ("the lamp burned.".into(), 2));
        assert_eq!(after(&[("5 m", true), ("²", false), (" and 10", true), ("²²", false)], false), ("5 m² and 10²²".into(), 0));
        assert_eq!(after(&[("(a + b)", true), ("²", false), (" of the club (GWA)", true), ("²", false)], false), ("(a + b)² of the club (GWA)".into(), 1));
    }

    #[test]
    fn powers_are_spoken_unless_a_note_has_their_mark() {
        let spoken_after = |parts: &[(&str, bool)], with_note: bool| {
            let mut blocks = vec![block(parts)];
            if with_note {
                blocks.push(CleanedBlock { kind: BlockKind::Footnote, ..block(&[("² ", false), ("A note.", true)]) });
            }
            take_marks(&mut blocks, false);
            blocks[0].spans.iter().filter(|span| span.spoken).map(|span| span.text.as_str()).collect::<String>()
        };
        assert_eq!(spoken_after(&[("about 10", true), ("⁶", false), (" bytes in 40 m", true), ("²", false)], false), "about 10⁶ bytes in 40 m²");
        assert_eq!(spoken_after(&[("in 1990", true), ("²", false), (" it ended", true)], true), "in 1990 it ended", "a note's mark");
        assert_eq!(spoken_after(&[("it is", true), ("²", false), (" late", true)], true), "it is late");
    }

    #[test]
    fn only_the_last_letters_before_a_mark_are_read() {
        assert_eq!(
            (last_letters("5 km", 3), last_letters("the lamp", 3), last_letters("x", 3), last_letters("10", 3)),
            ("km".into(), "amp".into(), "x".into(), String::new())
        );
        let word = "a".repeat(200_000);
        let spans = |text: &str| [TextSpan { text: text.into(), page_index: 1, spoken: true }];
        assert!(!is_power(&spans(&word)) && !is_exponent(&spans(&word)), "a long word is no base");
        assert!(is_power(&spans("5 km")) && is_exponent(&spans("is")) && !is_power(&spans("is")));
    }

    #[test]
    fn a_mark_with_a_note_stays_unspoken() {
        let mut blocks = [block(&[("the lamp", true), ("¹", false), (" burned", true), ("²", false)]), block(&[("¹ ", false), ("A note.", true)])];
        blocks[1].kind = BlockKind::Footnote;
        assert_eq!(take_marks(&mut blocks, false).len(), 1);
        assert_eq!(blocks[0].spans.iter().map(|span| span.text.as_str()).collect::<String>(), "the lamp¹ burned");
        assert!(!blocks[0].spans[1].spoken);
    }

    #[test]
    fn citations_go_only_when_there_is_a_list_to_cite() {
        let cited = [("It burned", true), (" [1]", false), (",", true), (" [2]", false), (".", true)];
        assert_eq!(after(&cited, true), ("It burned.".into(), 2));
        assert_eq!(after(&cited, false), ("It burned [1], [2].".into(), 0));
        assert_eq!(after(&[("See ", true), ("www.example.com", false)], true), ("See www.example.com".into(), 0));
    }
}
