use std::ops::Range;

use lectrice_domain::SentenceSplitter;

const LANGUAGE: &str = "en";
/// Abbreviations that sentencex may split after; a sentence ending in one of them is joined to the next.
/// Compared case-insensitively against the sentence's last word.
const EXTRA_ABBREVIATIONS: [&str; 14] = ["e.g.", "i.e.", "dr.", "fig.", "figs.", "al.", "eq.", "eqs.", "u.s.", "u.k.", "vs.", "cf.", "approx.", "ch."];
/// `(12)`, `(b)` and `(viii)` mark items, `(words)` are text.
const MAX_MARKER_CHARS: usize = 4;
/// Footnote marks as the cleaner shows them.
const SUPERSCRIPT_DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

/// English sentence splitting with sentencex plus the cases technical books need.
#[derive(Debug, Default, Clone, Copy)]
pub struct SentencexSplitter;

impl SentenceSplitter for SentencexSplitter {
    fn split(&self, text: &str) -> Vec<Range<usize>> {
        // sentencex keeps an item with a number in brackets whole, however many sentences it has.
        let marker = leading_marker(text);
        let boundaries = sentencex::get_sentence_boundaries(LANGUAGE, &text[marker..]);
        let raw = boundaries.into_iter().map(|boundary| marker + boundary.start_byte..marker + boundary.end_byte);
        let mut sentences: Vec<Range<usize>> = Vec::new();
        for range in raw {
            let Some(mut range) = trim(text, range) else { continue };
            if let Some(previous) = sentences.last_mut() {
                let Some(rest) = give_back_footnote_mark(text, previous, range) else { continue };
                range = rest;
            }
            match sentences.last_mut() {
                Some(previous) if should_join(text, previous, &range) => previous.end = range.end,
                _ => sentences.push(range),
            }
        }
        // The marker belongs to the first sentence of its item.
        if let Some(first) = sentences.first_mut().filter(|_| marker > 0) {
            first.start = text.len() - text.trim_start().len();
        }
        sentences
    }
}

/// The length of the numbers or letters in brackets that the text starts with (`(1) `, `(b) `, `(2) (iv) `).
fn leading_marker(text: &str) -> usize {
    let mut rest = text.trim_start();
    while let Some((marker, after)) = rest.strip_prefix('(').and_then(|inside| inside.split_once(')')) {
        let is_marker = (1..=MAX_MARKER_CHARS).contains(&marker.len()) && marker.bytes().all(|byte| byte.is_ascii_alphanumeric());
        let text_after = after.trim_start();
        if !is_marker || text_after.len() == after.len() || text_after.is_empty() {
            break;
        }
        rest = text_after;
    }
    if rest.len() == text.trim_start().len() { 0 } else { text.len() - rest.len() }
}

fn trim(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let slice = text.get(range.clone())?;
    let start = range.start + (slice.len() - slice.trim_start().len());
    let end = range.start + slice.trim_end().len();
    (start < end).then_some(start..end)
}

/// A footnote mark after a sentence's full stop (`below.¹ Next`) belongs to that sentence, not the next one.
/// Returns what is left of `next`, or `None` when the mark was all of it.
fn give_back_footnote_mark(text: &str, previous: &mut Range<usize>, next: Range<usize>) -> Option<Range<usize>> {
    let slice = &text[next.clone()];
    let mark_len = slice.len() - slice.trim_start_matches(SUPERSCRIPT_DIGITS).len();
    if mark_len == 0 {
        return Some(next);
    }
    previous.end = next.start + mark_len;
    trim(text, previous.end..next.end)
}

fn should_join(text: &str, previous: &Range<usize>, next: &Range<usize>) -> bool {
    let before = &text[previous.clone()];
    let after = &text[next.clone()];
    let last_word = before.rsplit(char::is_whitespace).next().unwrap_or_default().to_lowercase();
    let ends_with_abbreviation = EXTRA_ABBREVIATIONS.contains(&last_word.as_str());
    let splits_a_decimal = before.ends_with('.')
        && before[..before.len() - 1].ends_with(|character: char| character.is_ascii_digit())
        && next.start == previous.end
        && after.starts_with(|character: char| character.is_ascii_digit());
    // sentencex takes the end of `(kind 2)` for the number of a list item.
    let is_in_brackets = |text: &str| text.rfind('(').is_some_and(|open| !text[open..].contains(')'));
    let splits_a_bracket =
        !before.ends_with(['.', '?', '!', ':']) && is_in_brackets(before) && after.contains(')') && !text[previous.end..next.start].contains('\n');
    ends_with_abbreviation || splits_a_decimal || splits_a_bracket
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sentences(text: &str) -> Vec<&str> {
        SentencexSplitter.split(text).into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn plain_sentences_split_and_are_trimmed() {
        assert_eq!(sentences("Hello world.  This is a test. "), ["Hello world.", "This is a test."]);
        assert_eq!(sentences("Is it? Yes! Done."), ["Is it?", "Yes!", "Done."]);
    }

    #[test]
    fn abbreviations_do_not_end_sentences() {
        assert_eq!(sentences("Use a cache, e.g. Redis, for this. Then go."), ["Use a cache, e.g. Redis, for this.", "Then go."]);
        assert_eq!(sentences("It works, i.e. It runs. Next."), ["It works, i.e. It runs.", "Next."]);
        assert_eq!(sentences("Ask Dr. Smith about it. He knows."), ["Ask Dr. Smith about it.", "He knows."]);
        assert_eq!(sentences("See Fig. 3 for details. It helps."), ["See Fig. 3 for details.", "It helps."]);
        assert_eq!(sentences("As Gamma et al. Showed in 1994. True."), ["As Gamma et al. Showed in 1994.", "True."]);
        assert_eq!(sentences("Apply Eq. 2 here. Done."), ["Apply Eq. 2 here.", "Done."]);
        assert_eq!(sentences("Made in the U.S. Army labs. Yes."), ["Made in the U.S. Army labs.", "Yes."]);
    }

    #[test]
    fn an_item_with_a_number_in_brackets_has_its_sentences() {
        assert_eq!(sentences("(1) The lamp burns. Who fills it? The keeper."), ["(1) The lamp burns.", "Who fills it?", "The keeper."]);
        assert_eq!(sentences(" (b) (iv) It rains. We wait."), ["(b) (iv) It rains.", "We wait."]);
        assert_eq!(sentences("(2) One sentence."), ["(2) One sentence."]);
        assert_eq!(sentences("(Tuesday) It rains. We wait."), ["(Tuesday) It rains.", "We wait."]);
        assert_eq!(sentences("(1)"), ["(1)"]);
    }

    #[test]
    fn decimals_and_quotes_stay_whole() {
        assert_eq!(sentences("Pi is 3.14 roughly. Next."), ["Pi is 3.14 roughly.", "Next."]);
        assert_eq!(sentences("Version 1.29 shipped. Then 2.0 came."), ["Version 1.29 shipped.", "Then 2.0 came."]);
        assert_eq!(sentences("He said “Stop.” Then he left."), ["He said “Stop.”", "Then he left."]);
    }

    #[test]
    fn a_footnote_mark_stays_with_the_sentence_it_follows() {
        assert_eq!(sentences("The note is below. ¹ Then a new one."), ["The note is below. ¹", "Then a new one."]);
        assert_eq!(sentences("Read on.² Next."), ["Read on.²", "Next."]);
        assert_eq!(sentences("Only this. ³"), ["Only this. ³"]);
    }

    #[test]
    fn a_number_that_closes_a_bracket_starts_no_sentence() {
        assert_eq!(sentences("Lamp (kind 0) | Burns oil. It is old."), ["Lamp (kind 0) | Burns oil.", "It is old."]);
        assert_eq!(sentences("He has two (or 3) lamps. They burn."), ["He has two (or 3) lamps.", "They burn."]);
    }

    #[test]
    fn ranges_index_the_original_text() {
        let text = "  One. Two.";
        assert_eq!(SentencexSplitter.split(text), [2..6, 7..11]);
        assert!(SentencexSplitter.split("   ").is_empty());
    }
}
