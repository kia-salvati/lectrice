use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{can_be_name, char_after, starts_with_capital, word_after, word_before};

/// Names after a `St.` that belongs to them also when a name stands before it: `Mount St. Helens`, but `Baker St. London`.
const SAINTS: &[&str] = &[
    "Agnes",
    "Alban",
    "Andrew",
    "Anne",
    "Anthony",
    "Augustine",
    "Barbara",
    "Bartholomew",
    "Basil",
    "Benedict",
    "Bernard",
    "Brendan",
    "Catharine",
    "Catherine",
    "Cecilia",
    "Charles",
    "Christopher",
    "Clair",
    "Clare",
    "Clement",
    "Cloud",
    "Croix",
    "Cuthbert",
    "David",
    "Denis",
    "Dominic",
    "Edmund",
    "Elizabeth",
    "Elmo",
    "Eustatius",
    "Francis",
    "Gallen",
    "George",
    "Germain",
    "Giles",
    "Gregory",
    "Helen",
    "Helena",
    "Helier",
    "Hubert",
    "Ignatius",
    "Ives",
    "James",
    "Jerome",
    "Joan",
    "John",
    "Joseph",
    "Jude",
    "Kilda",
    "Kitts",
    "Lawrence",
    "Leonard",
    "Louis",
    "Lucia",
    "Luke",
    "Maarten",
    "Margaret",
    "Mark",
    "Martin",
    "Mary",
    "Matthew",
    "Michael",
    "Monica",
    "Moritz",
    "Nicholas",
    "Olaf",
    "Pancras",
    "Patrick",
    "Paul",
    "Peter",
    "Petersburg",
    "Philip",
    "Pierre",
    "Regis",
    "Sebastian",
    "Simon",
    "Stephen",
    "Swithin",
    "Teresa",
    "Theresa",
    "Thomas",
    "Tropez",
    "Ursula",
    "Valentine",
    "Vincent",
];

const ORDINAL_ENDINGS: [&str; 4] = ["st", "nd", "rd", "th"];

static ST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bSt\.").expect("valid regex"));

/// `St. Paul` is read "Saint Paul", and `Baker St.` "Baker Street".
pub(in super::super) fn saints_and_streets(text: &str) -> Vec<Edit> {
    let saint_or_street = |found: regex::Match<'_>| {
        let after = word_after(text, found.end());
        let spoken = if is_saint(after) || (can_be_name(after) && !is_street(text, found)) {
            "Saint"
        } else if !is_street(text, found) || starts_with_capital(after) {
            return None;
        } else {
            match char_after(text, found.end()) {
                Some(',' | ';' | ':') => "Street",
                _ if text[found.end()..].chars().all(is_closing) => "Street.",
                Some(' ') => "Street",
                _ => return None,
            }
        };
        Some(Edit { range: found.range(), spoken: spoken.to_string() })
    };
    ST.find_iter(text).filter_map(saint_or_street).collect()
}

/// `Louis`, `Paul’s`, `Albans` and `Petersburg,`.
fn is_saint(word: &str) -> bool {
    let name = word.split(|character: char| !character.is_alphanumeric()).next().unwrap_or_default();
    SAINTS.iter().any(|saint| name.strip_prefix(saint).is_some_and(|rest| rest.is_empty() || rest == "s"))
}

/// Streets have a name or a number: `Baker St.`, `42nd St.`
fn is_street(text: &str, found: regex::Match<'_>) -> bool {
    let name = word_before(text, found.start());
    let is_ordinal = name.starts_with(|first: char| first.is_ascii_digit()) && ORDINAL_ENDINGS.iter().any(|ending| name.ends_with(ending));
    is_ordinal || (can_be_name(name) && name.ends_with(char::is_alphanumeric))
}

/// Between the end of a sentence, which the dot is then, too, and the end of the text.
fn is_closing(character: char) -> bool {
    matches!(character, '”' | '"' | '’' | '\'' | ')' | ']' | '?' | '!') || character.is_whitespace()
}
