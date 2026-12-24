//! Rules 19 and 20: text that stays on screen but is not read aloud: citations (`[12]`, `[ABC+77]`),
//! URLs, long bare domains, e-mail addresses, emoji, page cross-references (`Lantern (page 366)`) and the mark of a glyph
//! that couldn't be read. Also how powers and indexes are read (`10⁶`, `m²`, `2000₈`), which a voice would drop.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::small_forms::{LOWERED_FORMS, RAISED_FORMS};

/// Punctuation that ends a sentence rather than a URL.
const URL_TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', ':', ')', '’', '”', '"', '\'', '!', '?'];

static CITATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|\s)\[(\d+([,–-]\s?\d+)*|[A-Z][A-Za-z+]*\d{2}[a-z]?(,\s*[A-Z][A-Za-z+]*\d{2}[a-z]?)*)\]").expect("valid regex"));
/// Bare domains up to this length (`shop.acme.com`, `example.com/signup`) are read out: a sentence that
/// drops them (`requests for … go to`) is worse to hear than the name. Longer ones are links.
const MAX_SPOKEN_BARE_DOMAIN_CHARS: usize = 30;

static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(https?://|www\.)\S+|@?\b[\w.+-]+@[\w-]+(\.[\w-]+)+").expect("valid regex"));
static BARE_DOMAIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b[a-z0-9][a-z0-9-]*(\.[a-z0-9-]+)*\.(com|org|net|io|dev|ai|gov|edu|co|me|info|ly)(/\S*)?\b").expect("valid regex"));
static EMOJI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{Extended_Pictographic}\s?").expect("valid regex"));
static PAGE_REFERENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Z][A-Za-z]+( \((page )?\d{2,3}\))").expect("valid regex"));

/// A power after its base: the base's last character, maybe a space, a raised minus and the raised characters.
static POWER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\p{Alphabetic}\d)]) ?([⁻\-−]?)([⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸ]+)").expect("valid regex"));
/// A raised fraction, which Unicode can't raise: `e^(x/2)`.
static CARET_POWER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\^\(([^()]{1,12})\)").expect("valid regex"));
/// An index after its base: a number (`2000₈`, read "base 8"), `log` (`log₂`), or another name (`H₂O`, read "H 2 O"; `xᵢ`, "x sub i").
static INDEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d|\blog|[\p{Alphabetic})])([₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ]+)").expect("valid regex"));
/// Raised `ᵗʰ` after a number is an ordinal ending, not a power.
const ORDINAL_ENDINGS: [&str; 4] = ["ˢᵗ", "ⁿᵈ", "ʳᵈ", "ᵗʰ"];

/// A raised or lowered expression in words: `⁻³` is "minus 3", `ⁿ⁻¹` "n minus 1", `x/2` "x over 2".
fn in_words(expression: &str) -> String {
    let plain = |character: char| RAISED_FORMS.iter().chain(&LOWERED_FORMS).find(|(_, form)| *form == character).map_or(character, |(plain, _)| *plain);
    let mut words = String::new();
    for character in expression.chars().map(plain) {
        match character {
            '-' | '−' => words.push_str(" minus "),
            '+' => words.push_str(" plus "),
            '=' => words.push_str(" equals "),
            '/' => words.push_str(" over "),
            '(' | ')' => words.push(' '),
            letter if letter.is_alphabetic() => {
                words.push(' ');
                words.push(letter);
                words.push(' ');
            }
            other => words.push(other),
        }
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text with its powers and indexes in words: `10⁶` is read "10 to the power of 6", `m²` "m squared", `10⁻³` "10 to the power
/// of minus 3", `2ⁿ⁻¹` "2 to the power of n minus 1", `2000₈` "2000 base 8", `xₙ₊₁` "x sub n plus 1".
pub fn say_powers(text: &str) -> String {
    let indexes = INDEX.replace_all(text, |captures: &regex::Captures<'_>| {
        let (base, index) = (&captures[1], in_words(&captures[2]));
        let joint = if base.chars().all(|character| character.is_ascii_digit()) || base == "log" {
            " base "
        } else if index.chars().all(|character| character.is_ascii_digit()) {
            " "
        } else {
            " sub "
        };
        format!("{base}{joint}{index} ")
    });
    let carets = CARET_POWER.replace_all(&indexes, |captures: &regex::Captures<'_>| format!(" to the power of {} ", in_words(&captures[1])));
    let powers = POWER.replace_all(&carets, |captures: &regex::Captures<'_>| {
        if ORDINAL_ENDINGS.contains(&&captures[3]) {
            return captures[0].to_string();
        }
        let exponent = in_words(&format!("{}{}", &captures[2], &captures[3]));
        let words = match exponent.as_str() {
            "2" => " squared".to_string(),
            "3" => " cubed".to_string(),
            _ => format!(" to the power of {exponent}"),
        };
        format!("{}{words}", &captures[1])
    });
    if powers == text { text.to_string() } else { powers.split_whitespace().collect::<Vec<_>>().join(" ") }
}

/// Byte ranges of `text` to leave out of speech, sorted and not overlapping.
/// A piece of text that is one web address or domain, maybe with punctuation after it.
pub fn is_web_address(text: &str) -> bool {
    let text = text.trim().trim_end_matches(['.', ',', ';', ':', ')']);
    !text.is_empty() && [&*URL, &*BARE_DOMAIN].iter().any(|pattern| pattern.find(text).is_some_and(|found| found.len() == text.len()))
}

pub fn silent_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    ranges.extend(CITATION.find_iter(text).filter(|found| !counts_from_zero(found.as_str())).map(|found| found.range()));
    ranges.extend(URL.find_iter(text).map(|found| trim_url(text, found.range())));
    ranges.extend(BARE_DOMAIN.find_iter(text).map(|found| trim_url(text, found.range())).filter(|range| range.len() > MAX_SPOKEN_BARE_DOMAIN_CHARS));
    ranges.extend(EMOJI.find_iter(text).map(|found| found.range()));
    ranges.extend(PAGE_REFERENCE.captures_iter(text).filter_map(|captures| captures.get(1)).map(|found| found.range()));
    ranges.extend(text.match_indices(char::REPLACEMENT_CHARACTER).map(|(start, mark)| start..start + mark.len()));
    merge(ranges)
}

/// `[0, 1]` is a range of numbers; reference lists start at 1.
fn counts_from_zero(citation: &str) -> bool {
    citation.split(|character: char| !character.is_alphanumeric()).any(|number| number == "0")
}

fn trim_url(text: &str, range: Range<usize>) -> Range<usize> {
    let trimmed = text[range.clone()].trim_end_matches(URL_TRAILING_PUNCTUATION);
    range.start..range.start + trimmed.len()
}

pub fn merge(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.retain(|range| !range.is_empty());
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_address_alone_is_known_and_a_sentence_or_a_command_is_not() {
        assert!(is_web_address("www.example.org."));
        assert!(is_web_address("https://example.net/masts/guide.html"));
        assert!(!is_web_address("the guide is at www.example.org"));
        assert!(!is_web_address("tracert"));
    }

    fn spoken(text: &str) -> String {
        let mut kept = String::new();
        let mut cursor = 0;
        for range in silent_ranges(text) {
            kept.push_str(&text[cursor..range.start]);
            cursor = range.end;
        }
        kept.push_str(&text[cursor..]);
        kept
    }

    #[test]
    fn citations_are_not_spoken() {
        assert_eq!(spoken("as the old note says\" [ABC+77]. Still, we"), "as the old note says\". Still, we");
        assert_eq!(spoken("as shown [12, 14] here"), "as shown here");
        assert_eq!(spoken("see [JCJO92, Boo94]."), "see.");
        assert_eq!(spoken("an array a[0] stays"), "an array a[0] stays");
        assert_eq!(spoken("the range [0, 1] stays"), "the range [0, 1] stays");
    }

    #[test]
    fn urls_long_domains_and_emails_are_not_spoken_but_trailing_punctuation_is() {
        assert_eq!(spoken("Visit http://localhost:9000/stats."), "Visit .");
        assert_eq!(spoken("Ping someone@example.com today"), "Ping  today");
        assert_eq!(spoken("Mastodon: @someone@social.example.io"), "Mastodon: ");
        assert_eq!(spoken("see files.example-mirror.com/projects/sample-tool/x.yaml now"), "see  now");
        assert_eq!(spoken("the file shape.h is small"), "the file shape.h is small");
    }

    #[test]
    fn short_bare_domains_are_spoken() {
        assert_eq!(spoken("go to example.com/signup and"), "go to example.com/signup and");
        assert_eq!(spoken("In this example, shop.acme.com is routed"), "In this example, shop.acme.com is routed");
    }

    #[test]
    fn powers_are_read_in_words() {
        assert_eq!(say_powers("about 10⁶ bytes"), "about 10 to the power of 6 bytes");
        assert_eq!(say_powers("2³² addresses and 2ˣ hosts"), "2 to the power of 32 addresses and 2 to the power of x hosts");
        assert_eq!(say_powers("40 m² and 3 cm³"), "40 m squared and 3 cm cubed");
        assert_eq!(say_powers("a rate of 5 × 10⁻³ and (a + b)²"), "a rate of 5 × 10 to the power of minus 3 and (a + b) squared");
        assert_eq!(say_powers("nothing raised here, 10-3"), "nothing raised here, 10-3");
        assert_eq!(say_powers("from 0 to 2 ³² − 1"), "from 0 to 2 to the power of 32 − 1");
        assert_eq!(say_powers("2000₈ is 1024, log₂ of it is 10, and H₂O boils"), "2000 base 8 is 1024, log base 2 of it is 10, and H 2 O boils");
    }

    #[test]
    fn raised_signs_letters_and_fractions_and_letter_indexes_are_read_in_words() {
        assert_eq!(say_powers("1.6 × 10⁻¹⁹ coulombs"), "1.6 × 10 to the power of minus 19 coulombs");
        assert_eq!(say_powers("0.4 m⁻¹ and 9.8 m s⁻²"), "0.4 m to the power of minus 1 and 9.8 m s to the power of minus 2");
        assert_eq!(say_powers("has 2ⁿ⁻¹ leaves"), "has 2 to the power of n minus 1 leaves");
        assert_eq!(say_powers("growth e^(x/2) here"), "growth e to the power of x over 2 here");
        assert_eq!(say_powers("each xᵢ and xₙ₊₁"), "each x sub i and x sub n plus 1");
        assert_eq!(say_powers("the 4ᵗʰ row"), "the 4ᵗʰ row");
    }

    #[test]
    fn emoji_and_page_references_are_not_spoken() {
        assert_eq!(spoken("🔹 What is Drinking Water?"), "What is Drinking Water?");
        assert_eq!(spoken("Lantern (page 366) and Harbour (289) help"), "Lantern and Harbour help");
        assert_eq!(spoken("port (80) stays"), "port (80) stays");
        assert_eq!(spoken("the o\u{FFFD}ce"), "the oce");
    }
}
