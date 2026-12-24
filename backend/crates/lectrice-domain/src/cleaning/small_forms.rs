//! Raised and lowered text (`10⁻³`, `2ⁿ⁻¹`, `xᵢ`, `xₙ₊₁`): shown with the raised or lowered characters Unicode has, so it doesn't
//! run into the text before it, and read back in words by the speech rules.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::{Captures, Regex};

/// Plain characters and their raised forms (Unicode has no raised `q`).
pub const RAISED_FORMS: [(char, char); 40] = [
    ('0', '⁰'),
    ('1', '¹'),
    ('2', '²'),
    ('3', '³'),
    ('4', '⁴'),
    ('5', '⁵'),
    ('6', '⁶'),
    ('7', '⁷'),
    ('8', '⁸'),
    ('9', '⁹'),
    ('+', '⁺'),
    ('-', '⁻'),
    ('−', '⁻'),
    ('=', '⁼'),
    ('(', '⁽'),
    (')', '⁾'),
    ('a', 'ᵃ'),
    ('b', 'ᵇ'),
    ('c', 'ᶜ'),
    ('d', 'ᵈ'),
    ('e', 'ᵉ'),
    ('f', 'ᶠ'),
    ('g', 'ᵍ'),
    ('h', 'ʰ'),
    ('i', 'ⁱ'),
    ('j', 'ʲ'),
    ('k', 'ᵏ'),
    ('l', 'ˡ'),
    ('m', 'ᵐ'),
    ('n', 'ⁿ'),
    ('o', 'ᵒ'),
    ('p', 'ᵖ'),
    ('r', 'ʳ'),
    ('s', 'ˢ'),
    ('t', 'ᵗ'),
    ('u', 'ᵘ'),
    ('v', 'ᵛ'),
    ('w', 'ʷ'),
    ('x', 'ˣ'),
    ('y', 'ʸ'),
];

/// Plain characters and their lowered forms (Unicode has lowered forms for only some letters).
pub const LOWERED_FORMS: [(char, char); 33] = [
    ('0', '₀'),
    ('1', '₁'),
    ('2', '₂'),
    ('3', '₃'),
    ('4', '₄'),
    ('5', '₅'),
    ('6', '₆'),
    ('7', '₇'),
    ('8', '₈'),
    ('9', '₉'),
    ('+', '₊'),
    ('-', '₋'),
    ('−', '₋'),
    ('=', '₌'),
    ('(', '₍'),
    (')', '₎'),
    ('a', 'ₐ'),
    ('e', 'ₑ'),
    ('h', 'ₕ'),
    ('i', 'ᵢ'),
    ('j', 'ⱼ'),
    ('k', 'ₖ'),
    ('l', 'ₗ'),
    ('m', 'ₘ'),
    ('n', 'ₙ'),
    ('o', 'ₒ'),
    ('p', 'ₚ'),
    ('r', 'ᵣ'),
    ('s', 'ₛ'),
    ('t', 'ₜ'),
    ('u', 'ᵤ'),
    ('v', 'ᵥ'),
    ('x', 'ₓ'),
];

/// An index or a power longer than this is a word set small, not maths…
const MAX_FORM_CHARS: usize = 4;
/// …and so is one with more letters than this (`xᵢⱼ`, but not `note`).
const MAX_FORM_LETTERS: usize = 2;
/// `1ˢᵗ`, `2ⁿᵈ`: the endings of ordinal numbers stay as they are.
const ORDINAL_ENDINGS: [&str; 4] = ["st", "nd", "rd", "th"];
/// A raised fraction has no raised slash: it is written `e^(x/2)`.
const CARET: char = '^';
/// Every power of 1 is 1: such a sum proves nothing.
const MIN_POWER_BASE: u64 = 2;
/// A base digit and an exponent of one or two digits, `=`, and a value, standing alone (not inside a longer number).
static LOST_POWER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^\d.,])([2-9])(\d{1,2}) ?= ?(\d{1,3}(?:,\d{3})+|\d+)\b").expect("valid regex"));
static VALUE_AFTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*=\s*(\d{1,3}(?:,\d{3})+|\d+)\b").expect("valid regex"));

fn convert(text: &str, forms: &[(char, char)]) -> Option<String> {
    text.chars().map(|character| forms.iter().find(|(plain, _)| *plain == character).map(|(_, form)| *form)).collect()
}

/// The raised text after `before` as a power, when it is one: it holds a sign (`-3`, `n−1`, `x/2`), or it is a letter or two after a
/// number, a single letter or a bracket (`2ⁿ`, `eˣ`). Footnote marks are told apart before this is asked.
pub fn as_power(raised: &str, before: &str) -> Option<String> {
    let raised = raised.trim();
    let has_sign = raised.contains(['-', '−', '+', '=', '/']);
    let has_digit_or_letter = raised.chars().any(char::is_alphanumeric);
    // One letter or more than one: the text before can be a whole line, and a line can hold thousands of raised pieces.
    let base_letters = before.chars().rev().take(2).take_while(|character| character.is_alphabetic()).count();
    let after_base = before.ends_with(|character: char| character.is_ascii_digit() || character == ')') || base_letters == 1;
    let is_letters = raised.chars().all(|character| character.is_ascii_lowercase()) && !ORDINAL_ENDINGS.contains(&raised);
    let is_power = is_short(raised) && has_digit_or_letter && (has_sign || is_letters && after_base);
    if !is_power {
        return None;
    }
    convert(raised, &RAISED_FORMS).or_else(|| raised.contains('/').then(|| format!("{CARET}({raised})")))
}

/// A short lowered run (`8` of `2000₈`, `i` of `xᵢ`, `n+1` of `xₙ₊₁`) in lowered characters, when Unicode has them all.
pub fn as_index(lowered: &str) -> Option<String> {
    let is_maths = lowered.chars().all(|character| character.is_ascii_digit()) || lowered.chars().any(|character| character.is_ascii_lowercase());
    (is_short(lowered) && is_maths).then(|| convert(lowered, &LOWERED_FORMS)).flatten()
}

/// `21 = 2`, `214 = 16,384`: a list of powers whose raise the program that made the PDF lost. A number of one digit and one or two
/// more is a power when the sum works out that way and not as it is written. The exponent is raised again.
pub fn restore_lost_powers(text: &str) -> Cow<'_, str> {
    LOST_POWER.replace_all(text, |found: &Captures<'_>| {
        let (lead, base, exponent, value) = (&found[1], &found[2], &found[3], &found[4]);
        let is_power = proves_power(base, exponent, value) && value.replace(',', "") != format!("{base}{exponent}");
        match convert(exponent, &RAISED_FORMS).filter(|_| is_power) {
            Some(raised) => format!("{lead}{base}{raised} = {value}"),
            None => found[0].to_string(),
        }
    })
}

/// The base of a power printed right after the number before it (`128` then `2⁸ = 256`, read `1282⁸ = 256`): its last digit is the
/// base when that sum works out and the whole number's doesn't.
pub fn base_ran_into_number(before: &str, exponent: &str, after: &str) -> bool {
    let number: String = before.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    let Some(value) = VALUE_AFTER.captures(after).map(|found| found[1].to_string()) else { return false };
    let Some(base) = number.get(number.len().saturating_sub(1)..) else { return false };
    number.len() >= 2 && proves_power(base, exponent, &value) && !proves_power(&number, exponent, &value)
}

fn proves_power(base: &str, exponent: &str, value: &str) -> bool {
    let (Ok(base), Ok(exponent), Ok(value)) = (base.parse::<u64>(), exponent.parse::<u32>(), value.replace(',', "").parse::<u64>()) else { return false };
    base >= MIN_POWER_BASE && base.checked_pow(exponent) == Some(value)
}

fn is_short(text: &str) -> bool {
    let letters = text.chars().filter(char::is_ascii_alphabetic).count();
    !text.is_empty() && text.chars().count() <= MAX_FORM_CHARS && letters <= MAX_FORM_LETTERS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_and_letters_after_a_base_are_powers() {
        assert_eq!(as_power("-3", "5 × 10").as_deref(), Some("⁻³"));
        assert_eq!(as_power("−19", "1.6 × 10").as_deref(), Some("⁻¹⁹"));
        assert_eq!(as_power("-1", "0.4 m").as_deref(), Some("⁻¹"));
        assert_eq!(as_power("n−1", "has 2").as_deref(), Some("ⁿ⁻¹"));
        assert_eq!(as_power("n", "has 2").as_deref(), Some("ⁿ"));
        assert_eq!(as_power("x/2", "growth is e").as_deref(), Some("^(x/2)"));
    }

    #[test]
    fn ordinals_marks_and_words_set_high_are_not_powers() {
        assert_eq!(as_power("st", "the 1"), None);
        assert_eq!(as_power("a", "the table"), None);
        assert_eq!(as_power("TM", "Lectrice"), None);
        assert_eq!(as_power("draft", "a 2"), None);
    }

    #[test]
    fn short_indexes_are_lowered_and_words_are_not() {
        assert_eq!(as_index("8").as_deref(), Some("₈"));
        assert_eq!(as_index("i").as_deref(), Some("ᵢ"));
        assert_eq!(as_index("n+1").as_deref(), Some("ₙ₊₁"));
        assert_eq!(as_index("b"), None, "no lowered b");
        assert_eq!(as_index("note"), None);
        assert_eq!(as_index("+"), None);
    }

    #[test]
    fn a_list_of_powers_that_lost_its_raise_is_raised_again_when_the_sums_work_out() {
        assert_eq!(restore_lost_powers("21 = 2"), "2¹ = 2");
        assert_eq!(restore_lost_powers("214 = 16,384"), "2¹⁴ = 16,384");
        assert_eq!(restore_lost_powers("36 = 729 is three to the sixth"), "3⁶ = 729 is three to the sixth");
        assert_eq!(restore_lost_powers("24 = 24"), "24 = 24", "true as written");
        assert_eq!(restore_lost_powers("Port 21 = FTP, 11 = 1, 1.21 = 2"), "Port 21 = FTP, 11 = 1, 1.21 = 2");
        assert_eq!(restore_lost_powers("25 = 30"), "25 = 30", "no power");
        assert!(base_ran_into_number("27 = 1282", "8", " = 256"));
        assert!(!base_ran_into_number("about 103", "8", " = 256"), "neither 103 nor 3 to the power of 8 is 256");
        assert!(!base_ran_into_number("12", "2", " = 144"), "12 squared is 144: the whole number is the base");
    }
}
