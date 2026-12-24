//! What a person writes at a bookmark. It is theirs alone: no log and no error ever shows it.

use crate::clock::Timestamp;
use crate::names::{is_blank, is_disguising};

/// The most characters of one note, counted as Unicode does.
pub const MAX_NOTE_CHARS: usize = 1_000;
/// Between two paragraphs, where notes are joined.
const EMPTY_LINE: &str = "\n\n";

/// What stands between two characters that can be seen.
#[derive(Clone, Copy)]
enum Between {
    Nothing,
    /// Keeps two letters apart or joins two signs: Persian words and many emoji need it.
    Joiner(char),
    Space,
    LineBreak,
    EmptyLine,
}

impl Between {
    fn is_break(self) -> bool {
        matches!(self, Self::LineBreak | Self::EmptyLine)
    }

    fn characters(self) -> impl Iterator<Item = char> {
        let (first, second) = match self {
            Self::Nothing => (None, None),
            Self::Joiner(joiner) => (Some(joiner), None),
            Self::Space => (Some(' '), None),
            Self::LineBreak => (Some('\n'), None),
            Self::EmptyLine => (Some('\n'), Some('\n')),
        };
        first.into_iter().chain(second)
    }
}

/// A typed or imported note made fit to keep: line breaks stay, but at most one empty line in a row; no spaces at the ends of a line or in a
/// row, no characters that hide or turn text around, cut to `max_chars`. `None` when nothing is left. Doing it twice is the same as once.
pub fn clean_note(raw: &str, max_chars: usize) -> Option<String> {
    let mut note = String::new();
    let mut length = 0;
    let mut between = Between::Nothing;
    let mut before = None;
    for character in raw.chars() {
        let is_second_half = character == '\n' && before == Some('\r');
        before = Some(character);
        if is_second_half {
            continue;
        }
        if is_line_break(character) {
            between = if between.is_break() { Between::EmptyLine } else { Between::LineBreak };
        } else if is_space(character) {
            between = if between.is_break() { between } else { Between::Space };
        } else if is_joiner(character) {
            between = if matches!(between, Between::Nothing) { Between::Joiner(character) } else { between };
        } else if !is_disguising(character) {
            let gap = if note.is_empty() { Between::Nothing } else { between };
            length += gap.characters().count() + 1;
            if length > max_chars {
                break;
            }
            note.extend(gap.characters());
            note.push(character);
            between = Between::Nothing;
        }
    }
    (!note.is_empty()).then_some(note)
}

fn is_line_break(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// Disguising anywhere but between two characters that can be seen.
fn is_joiner(character: char) -> bool {
    matches!(character, '\u{200c}' | '\u{200d}')
}

fn is_space(character: char) -> bool {
    character.is_whitespace() || is_blank(character)
}

/// A note and its time from a file that anyone can have written, as far as they can be believed: nothing is later than `latest`.
pub fn checked_note(note: Option<String>, noted_at: Option<Timestamp>, latest: Timestamp) -> (Option<String>, Option<Timestamp>) {
    let note = note.and_then(|note| clean_note(&note, MAX_NOTE_CHARS));
    let noted_at = noted_at.filter(|_| note.is_some()).map(|at| at.min(latest));
    (note, noted_at)
}

/// Whether `note` is all of `text` or one of the notes it was joined from.
pub(crate) fn says(text: &str, note: &str) -> bool {
    let apart = |text: &str| format!("{EMPTY_LINE}{text}{EMPTY_LINE}");
    note.len() <= text.len() && apart(text).contains(&apart(note))
}

/// Both notes in one, `None` when that is too long for a note.
pub(crate) fn joined(first: &str, second: &str) -> Option<String> {
    let both = format!("{first}{EMPTY_LINE}{second}");
    (both.chars().count() <= MAX_NOTE_CHARS).then_some(both)
}

/// Which of the notes of two copies of one bookmark stays.
pub(crate) struct Choice {
    /// The one that is here has to go. Any note goes before none, else only one that was surely changed later.
    pub takes_other: bool,
    /// The note that doesn't stay is then in neither of the two.
    pub drops_one: bool,
}

pub(crate) fn choose(other: (&Option<String>, Option<Timestamp>), here: (&Option<String>, Option<Timestamp>)) -> Choice {
    let takes_other = match (other, here) {
        ((None, _), _) => false,
        (_, (None, _)) => true,
        ((_, other_at), (_, here_at)) => here_at.is_some() && other_at > here_at,
    };
    let (kept, dropped) = if takes_other { (other.0, here.0) } else { (here.0, other.0) };
    let drops_one = dropped.as_ref().is_some_and(|dropped| !kept.as_ref().is_some_and(|kept| says(kept, dropped)));
    Choice { takes_other, drops_one }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cleaned twice, which must be the same as once.
    fn clean(raw: &str) -> Option<String> {
        let note = clean_note(raw, MAX_NOTE_CHARS);
        assert_eq!(note.as_deref().and_then(|note| clean_note(note, MAX_NOTE_CHARS)), note, "{raw:?}");
        note
    }

    #[test]
    fn a_note_keeps_its_lines_and_loses_what_cannot_be_seen() {
        for (raw, note) in [
            ("Ebb and flood", "Ebb and flood"),
            ("one\ntwo\r\nthree\rfour\u{2028}five\u{2029}six\u{b}seven\u{c}eight\u{85}nine", "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine"),
            ("one\r\n\r\ntwo\n\n\n\nthree\r\rfour", "one\n\ntwo\n\nthree\n\nfour"),
            ("one\n \t\u{200b}\n\u{3164}\n two", "one\n\ntwo"),
            (" \n\n  Tides  \t rise \u{a0} \n  - at  noon\u{2800}\n\n ", "Tides rise\n- at noon"),
            ("evil\u{202e}txt.\u{2067}a\u{200f}b\u{61c}c\u{0}d\u{7}e\u{ad}f\u{feff}", "eviltxt.abcdef"),
            // A family of three, and a Persian word that needs its half space.
            ("👩\u{200d}👧\u{200d}👦 ok", "👩\u{200d}👧\u{200d}👦 ok"),
            ("می\u{200c}روم", "می\u{200c}روم"),
            ("a\u{200d}\u{200c}\u{200d}b", "a\u{200d}b"),
            ("a\u{200d} b\u{200c}\nc \u{200d}d\n\u{200c}e\u{200d}", "a b\nc d\ne"),
            ("a\u{200d}\u{202e}b", "a\u{200d}b"),
            ("Café – “Ærø” e\u{301} 🐦", "Café – “Ærø” e\u{301} 🐦"),
        ] {
            assert_eq!(clean(raw).as_deref(), Some(note), "{raw:?}");
        }
        for empty in ["", " \n\t\r\n ", "\u{200d}", "\u{200b}\u{200c}\n\u{202e}", "\u{3164}\u{2800}", "\u{e0041}"] {
            assert_eq!(clean(empty), None, "{empty:?}");
        }
    }

    #[test]
    fn a_long_note_is_cut_and_never_ends_in_something_unseen() {
        for sign in ["é", "🐦", "م"] {
            assert_eq!(clean(&sign.repeat(1_000)).unwrap(), sign.repeat(1_000));
            assert_eq!(clean(&sign.repeat(1_001)).unwrap(), sign.repeat(1_000));
        }
        let ends = |gap: &str| clean(&format!("{}{gap}bc", "a".repeat(999)));
        assert_eq!(ends(""), Some(format!("{}b", "a".repeat(999))));
        for gap in [" ", "\n", "\n\n", "\u{200d}"] {
            assert_eq!(ends(gap), Some("a".repeat(999)), "{gap:?}");
        }
        assert_eq!(clean(&format!("{}\n\nbc", "a".repeat(997))), Some(format!("{}\n\nb", "a".repeat(997))));
        assert_eq!(clean_note("x", 0), None);
    }

    #[test]
    fn whatever_is_typed_cleaning_twice_is_the_same_as_once() {
        const PIECES: [&str; 14] = ["a", "é", "🐦", " ", "  ", "\t", "\n", "\r", "\r\n", "\u{200d}", "\u{200c}", "\u{202e}", "\u{2028}", "\u{3164}"];
        let mut dice = 20_261_224_u64;
        for _ in 0..20_000 {
            let raw: String = (0..14)
                .map(|_| {
                    dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    PIECES[(dice >> 33) as usize % PIECES.len()]
                })
                .collect();
            for limit in [5, 1_000] {
                let Some(note) = clean_note(&raw, limit) else { continue };
                assert_eq!(clean_note(&note, limit).as_deref(), Some(note.as_str()), "{raw:?}");
                assert!(note.chars().count() <= limit && note.lines().all(|line| line.trim() == line) && !note.contains("\n\n\n"), "{raw:?}");
                assert!(!note.starts_with('\n') && !note.ends_with(['\n', ' ', '\u{200c}', '\u{200d}']), "{raw:?}");
            }
        }
    }

    #[test]
    fn a_joined_note_says_each_of_its_parts_and_nothing_less() {
        let both = joined("Tides\nrise", "Ask Ada").unwrap();
        assert_eq!(both, "Tides\nrise\n\nAsk Ada");
        assert!(says(&both, "Ask Ada") && says(&both, "Tides\nrise") && says(&both, &both));
        assert!(!says(&both, "Ada") && !says(&both, "Tides") && !says("Ada", "Ask Ada"));
        assert!(joined(&"a".repeat(499), &"b".repeat(499)).is_some() && joined(&"a".repeat(499), &"b".repeat(500)).is_none());
    }

    #[test]
    fn a_claimed_note_is_cleaned_and_not_from_the_future() {
        let at = |seconds| Timestamp::from_timestamp(seconds, 0).unwrap();
        assert_eq!(checked_note(Some(" a\u{202e}b ".into()), Some(at(900)), at(100)), (Some("ab".into()), Some(at(100))));
        assert_eq!(checked_note(Some("\u{200b}".into()), Some(at(9)), at(100)), (None, None));
        assert_eq!(checked_note(Some("x".repeat(5_000)), None, at(100)), (Some("x".repeat(1_000)), None));
    }
}
