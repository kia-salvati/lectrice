use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{can_be_name, starts_with_capital, word_after, word_before};

/// What is written, and what is said. The voice takes the dot for the end of a sentence; `Mrs` without one it says well.
const TITLES: [(&str, &str); 5] = [("Dr.", "Doctor"), ("Mr.", "Mister"), ("Mrs.", "Mrs"), ("Ms.", "Miz"), ("Prof.", "Professor")];

static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:Dr|Mr|Mrs|Ms|Prof)\.").expect("valid regex"));

/// `Dr. Smith` is read "Doctor Smith".
pub(in super::super) fn titles(text: &str) -> Vec<Edit> {
    let title = |found: regex::Match<'_>| {
        let (_, spoken) = TITLES.iter().find(|(written, _)| *written == found.as_str())?;
        let stands_before_name = is_name(word_after(text, found.end())) || is_first_of_two(text, found.end());
        (stands_before_name && !is_drive(text, found)).then(|| Edit { range: found.range(), spoken: spoken.to_string() })
    };
    TITLE.find_iter(text).filter_map(title).collect()
}

fn is_name(word: &str) -> bool {
    can_be_name(word) || TITLES.iter().any(|(written, _)| *written == word)
}

/// `Mr. and Mrs. Brown`.
fn is_first_of_two(text: &str, end: usize) -> bool {
    let mut after = text[end..].split_whitespace();
    matches!(after.next(), Some("and" | "or" | "&")) && after.next().is_some_and(|word| TITLES.iter().any(|(written, _)| *written == word))
}

/// `Elm Dr. London`: after the name of a street it can be a Drive.
fn is_drive(text: &str, found: regex::Match<'_>) -> bool {
    let before = word_before(text, found.start());
    let begins_the_sentence = text[..found.start()].trim_end() == before;
    found.as_str() == "Dr."
        && !begins_the_sentence
        && starts_with_capital(before)
        && can_be_name(before)
        && !TITLES.iter().any(|(written, _)| *written == before)
}
