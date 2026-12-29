use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{AFTER_THE_SPEAKER, char_after, word_after};

/// The one of fiction, too.
const NUMBERS: [(&str, &str); 3] = [("I", "One"), ("II", "Two"), ("III", "Three")];
/// What a person does and a war doesn't: `the World War I fought in`.
const DONE_BY_PEOPLE: &[&str] = &["fought", "grew", "learned", "lived", "read", "served", "studied", "taught", "wrote"];

static WORLD_WAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:World Wars?|WORLD WARS?) (I{1,3})\b(?: and (I{2,3})\b)?").expect("valid regex"));

/// `World War I` is read "World War One".
pub(super) fn world_wars(text: &str) -> Vec<Edit> {
    let numbers = WORLD_WAR.captures_iter(text).flat_map(|captures| [captures.get(1), captures.get(2)]).flatten();
    let number = |numeral: regex::Match<'_>| {
        let (_, spoken) = NUMBERS.iter().find(|(written, _)| *written == numeral.as_str())?;
        let is_number = numeral.len() > 1 || !is_speaker(text, numeral.end());
        (is_number && char_after(text, numeral.end()) != Some('/')).then(|| Edit { range: numeral.range(), spoken: spoken.to_string() })
    };
    numbers.filter_map(number).collect()
}

/// The `I` before `end` is the one who speaks.
fn is_speaker(text: &str, end: usize) -> bool {
    let next = word_after(text, end).to_lowercase();
    let mut after = text[end..].chars();
    let is_shortened = matches!(after.next(), Some('\'' | '’')) && after.next().is_some_and(|letter| letter.is_alphabetic() && letter != 's');
    is_shortened || AFTER_THE_SPEAKER.contains(&next.as_str()) || DONE_BY_PEOPLE.contains(&next.as_str())
}
