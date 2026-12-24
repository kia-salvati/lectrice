//! Rule 17: line-end hyphens. U+2010 (book B) is always a syllable break. A plain hyphen, which
//! PDFium marks at a line end, is removed only when something proves the break: the book spells the joined word without one
//! somewhere, neither half is a word of the book, the second half is an ending, or English always writes the two as one word.
//! In doubt it stays.

use std::collections::HashSet;

use super::lines::Line;

pub const UNICODE_HYPHEN: char = '\u{2010}';
/// With fewer different words than this, a missing word says nothing.
const MIN_BOOK_VOCABULARY: usize = 2_000;
const ASCII_HYPHEN: char = '-';
/// Word endings that are no words of their own, so a hyphen before them is a syllable break also in a short text.
const BARE_ENDINGS: [&str; 18] =
    ["ally", "ation", "ations", "eous", "ibly", "ing", "ings", "ious", "ity", "ly", "ment", "ments", "ness", "ously", "sion", "sions", "tion", "tions"];

/// English words of two words that are never written with a hyphen: both halves are words, so nothing else tells.
#[rustfmt::skip]
const CLOSED_COMPOUNDS: [&str; 64] = [
    "without", "within", "into", "onto", "upon", "another", "however", "whatever", "whenever", "wherever", "whoever", "whichever",
    "although", "altogether", "already", "almost", "always", "also", "anyone", "anything", "anybody", "anywhere", "anyway",
    "everyone", "everything", "everybody", "everywhere", "someone", "something", "somebody", "somewhere", "sometimes", "somehow",
    "nobody", "nothing", "nowhere", "cannot", "become", "became", "because", "before", "behind", "therefore", "throughout",
    "together", "toward", "towards", "itself", "himself", "herself", "myself", "yourself", "themselves", "inside", "outside",
    "instead", "indeed", "maybe", "meanwhile", "otherwise", "nevertheless", "understand", "understood", "whereas",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineJoin {
    /// Join with a space (no hyphen at the line end).
    Space,
    /// Remove the line-end hyphen and join without a space (`Unfortu-` + `nately`).
    RemoveHyphen,
    /// Keep the hyphen and join without a space (`first-` + `choice`).
    KeepHyphen,
}

/// The words of a book as it spells them inside lines.
#[derive(Debug, Default)]
pub struct Vocabulary {
    words: HashSet<String>,
    hyphenated: HashSet<String>,
}

impl Vocabulary {
    pub fn from_lines<'a>(lines: impl Iterator<Item = &'a Line>) -> Self {
        let mut vocabulary = Self::default();
        let mut after_break = false;
        for line in lines {
            let tokens: Vec<&str> = line.text.split_whitespace().collect();
            let last = tokens.len().saturating_sub(1);
            for (position, token) in tokens.iter().enumerate() {
                let breaks_here = position == last && token.ends_with([ASCII_HYPHEN, UNICODE_HYPHEN]);
                // Half a word is no word of the book.
                if !breaks_here && !(after_break && position == 0) {
                    vocabulary.add(token);
                }
            }
            after_break = line.text.ends_with([ASCII_HYPHEN, UNICODE_HYPHEN]);
        }
        vocabulary
    }

    fn add(&mut self, token: &str) {
        let word = token.trim_matches(|character: char| !character.is_alphanumeric()).to_lowercase();
        if word.is_empty() {
            return;
        }
        if word.contains(ASCII_HYPHEN) {
            self.hyphenated.insert(word);
        } else {
            self.words.insert(word);
        }
    }

    /// How `upper` (ending in a hyphen) joins `lower`, the next line of the same block.
    pub fn join(&self, upper: &str, upper_marked: bool, lower: &str) -> LineJoin {
        if upper.ends_with(UNICODE_HYPHEN) {
            return LineJoin::RemoveHyphen;
        }
        let Some(before_hyphen) = upper.strip_suffix(ASCII_HYPHEN) else { return LineJoin::Space };
        let left = trailing_letters(before_hyphen);
        let right = leading_letters(lower);
        if left.is_empty() || right.is_empty() {
            let number_range =
                before_hyphen.ends_with(|character: char| character.is_ascii_digit()) && lower.starts_with(|character: char| character.is_ascii_digit());
            if number_range {
                return LineJoin::KeepHyphen;
            }
            return if upper_marked { LineJoin::KeepHyphen } else { LineJoin::Space };
        }
        // `images/lamp-` goes on as a file name or an address.
        let is_name = before_hyphen.split_whitespace().next_back().is_some_and(|token| token.contains(['/', '.', '_', '@', ':']));
        if right.starts_with(char::is_uppercase) {
            return LineJoin::KeepHyphen;
        }
        let joined = format!("{left}{right}").to_lowercase();
        let hyphenated = format!("{left}-{right}").to_lowercase();
        if self.hyphenated.contains(&hyphenated) || (is_name && !self.words.contains(&joined)) {
            return LineJoin::KeepHyphen;
        }
        // In a whole book, two halves that are never words of their own (`PodSecuri`, `tyContext`) are one broken word. One such half
        // alone proves nothing: `tamper-proof`, `pre-pulling`.
        let is_fragment = |half: &str| self.words.len() >= MIN_BOOK_VOCABULARY && !self.words.contains(&half.to_lowercase());
        let is_one_word = self.words.contains(&joined) || CLOSED_COMPOUNDS.contains(&joined.as_str());
        if is_one_word || BARE_ENDINGS.contains(&right) || (is_fragment(left) && is_fragment(right)) { LineJoin::RemoveHyphen } else { LineJoin::KeepHyphen }
    }
}

fn trailing_letters(text: &str) -> &str {
    let start = text.char_indices().rev().take_while(|(_, character)| character.is_alphabetic()).last().map_or(text.len(), |(index, _)| index);
    &text[start..]
}

fn leading_letters(text: &str) -> &str {
    let end = text.char_indices().find(|(_, character)| !character.is_alphabetic()).map_or(text.len(), |(index, _)| index);
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocabulary(words: &[&str]) -> Vocabulary {
        let mut vocabulary = Vocabulary::default();
        for word in words {
            vocabulary.add(word);
        }
        vocabulary
    }

    #[test]
    fn unicode_hyphen_is_always_a_syllable_break() {
        assert_eq!(Vocabulary::default().join("a quiet net‐", false, "work zone"), LineJoin::RemoveHyphen);
    }

    #[test]
    fn known_words_join_and_unknown_compounds_keep_the_hyphen() {
        let book = vocabulary(&["fortunately,", "windows", "baskets", "red-box", "first"]);
        assert_eq!(book.join("Fortu-", true, "nately, a ten-year-old map"), LineJoin::RemoveHyphen);
        assert_eq!(book.join("is the first-", true, "rate pick"), LineJoin::KeepHyphen);
        assert_eq!(book.join("the red-", true, "box Box"), LineJoin::KeepHyphen);
        assert_eq!(book.join("Smith-", true, "Jones"), LineJoin::KeepHyphen);
    }

    #[test]
    fn a_word_also_seen_hyphenated_keeps_its_hyphen() {
        let book = vocabulary(&["preexisting", "pre-existing"]);
        assert_eq!(book.join("Some pre-", true, "existing tools"), LineJoin::KeepHyphen);
    }

    #[test]
    fn a_real_hyphen_stays_when_one_half_is_rare_and_in_file_names() {
        let mut book = vocabulary(&["proof", "images", "lamp"]);
        book.words.extend((0..MIN_BOOK_VOCABULARY).map(|index| format!("filler{index}")));
        assert_eq!(book.join("a tamper-", true, "proof lock"), LineJoin::KeepHyphen);
        assert_eq!(book.join("from harbor.io/lampen-", true, "zubehoer today"), LineJoin::KeepHyphen);
        assert_eq!(book.join("they se-", true, "curely close"), LineJoin::RemoveHyphen);
    }

    #[test]
    fn a_bare_ending_is_half_a_word_also_in_a_short_text() {
        let short = vocabulary(&["the", "river"]);
        assert_eq!(short.join("the river moved slow-", true, "ly toward"), LineJoin::RemoveHyphen);
        assert_eq!(short.join("such a well-", true, "known lamp"), LineJoin::KeepHyphen);
        assert_eq!(short.join("a harbour with-", true, "out lamps"), LineJoin::RemoveHyphen);
    }

    #[test]
    fn lines_without_a_hyphen_join_with_a_space() {
        assert_eq!(Vocabulary::default().join("and much", false, "lighter."), LineJoin::Space);
        assert_eq!(Vocabulary::default().join("a dash -", false, "here"), LineJoin::Space);
    }

    #[test]
    fn the_last_token_of_a_hyphen_line_is_not_learned() {
        let lines = [crate::cleaning::lines::tests::line_with_text("it was fortu-")];
        let book = Vocabulary::from_lines(lines.iter());
        assert!(book.words.contains("it") && !book.words.contains("fortu"));
    }
}
