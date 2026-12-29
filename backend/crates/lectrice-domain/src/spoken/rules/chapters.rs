use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{char_after, starts_with_capital, word_after};
use super::roman;
use super::world_wars::world_wars;

/// After these also one letter is a number.
const PARTS_OF_BOOKS: &str = r"Chapters?|CHAPTERS?|Parts?|PARTS?|Volumes?|VOLUMES?|Vols?\.|Books?|BOOKS?";
/// After these only numbers of two letters and more: `Type I` and `Section V` can be other things to the eye of a rule.
const OTHERS: &str =
    r"[Cc]hapters?|[Pp]arts?|[Vv]olumes?|[Bb]ooks?|[Ss]ections?|[Aa]cts?|[Ss]cenes?|[Pp]hases?|[Tt]ypes?|[Aa]rticles?|[Ll]essons?|[Uu]nits?|[Mm]odules?";
/// What drafts write where a number is missing.
const PLACEHOLDERS: [&str; 2] = ["XX", "XXX"];
/// After `Part I` these can't belong to an `I` who speaks.
const AFTER_A_NUMBER: &[&str] =
    &["contains", "covers", "deals", "describes", "explains", "gives", "has", "introduces", "is", "looks", "of", "presents", "shows"];
const JOINING: &[&str] = &["and", "or", "to", "through"];

static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"\b(?:({PARTS_OF_BOOKS})|(?:{OTHERS})) ([IVX]+)\b")).expect("valid regex"));
/// The next number of a row: `Parts II and III`, `Chapters IV–VI`.
static ANOTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:, | and | or | to | through |, and |–|-)([IVX]+)\b").expect("valid regex"));
static ANOTHER_PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("^(?:{PARTS_OF_BOOKS}) [IVX]")).expect("valid regex"));

/// `Chapter IV` is read "Chapter 4", and `World War I` "World War One".
pub(in super::super) fn chapters(text: &str) -> Vec<Edit> {
    let mut edits = world_wars(text);
    for captures in NUMBERED.captures_iter(text) {
        let (Some(whole), Some(first)) = (captures.get(0), captures.get(2)) else { continue };
        let part = captures.get(1).map(|part| part.as_str());
        let number = roman::number(first.as_str()).filter(|_| match (first.as_str(), part) {
            ("I", Some(part)) => is_numbered_one(text, whole.start(), part, first.end()),
            (numeral, None) => numeral.len() > 1 && !PLACEHOLDERS.contains(&numeral),
            _ => true,
        });
        let Some(mut last) = number.filter(|_| is_whole(text, first.end())) else { continue };
        edits.push(Edit { range: first.range(), spoken: last.to_string() });
        let is_row = whole.as_str()[..whole.len() - first.len()].trim_end_matches(['.', ' ']).ends_with(['s', 'S']);
        let mut end = first.end();
        while let Some((_, numeral)) = another(text, end).filter(|(joint, _)| is_row || matches!(joint, '-' | '–')) {
            let Some(number) = roman::number(&text[numeral.clone()]).filter(|number| *number > last && is_whole(text, numeral.end)) else { break };
            (last, end) = (number, numeral.end);
            edits.push(Edit { range: numeral, spoken: number.to_string() });
        }
    }
    edits
}

/// The sign or space before the next number of a row, and the number.
fn another(text: &str, end: usize) -> Option<(char, std::ops::Range<usize>)> {
    let numeral = ANOTHER.captures(&text[end..])?.get(1)?;
    Some((char_after(text, end)?, end + numeral.start()..end + numeral.end()))
}

/// Not the beginning of `II-1`, `II/B` or `V’s`.
fn is_whole(text: &str, end: usize) -> bool {
    match char_after(text, end) {
        Some('-' | '–') => another(text, end).is_some(),
        Some(sign) => !matches!(sign, '/' | '\'' | '’'),
        None => true,
    }
}

/// `Part I covers`, but not `The Part I Played` or `In the first Part I said`.
fn is_numbered_one(text: &str, at: usize, part: &str, end: usize) -> bool {
    let next = word_after(text, end);
    if char_after(text, end) != Some(' ') || !next.starts_with(char::is_alphanumeric) {
        return true;
    }
    if JOINING.contains(&next) {
        let after = text[end..].trim_start()[next.len()..].trim_start();
        return another(text, end).is_some() || ANOTHER_PART.is_match(after);
    }
    let begins_a_title = at == 0 && starts_with_capital(next) && !part.to_lowercase().starts_with("book");
    begins_a_title || AFTER_A_NUMBER.contains(&next)
}
