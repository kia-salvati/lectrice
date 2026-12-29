use super::super::Edit;
use super::context::{char_after, char_before};

/// Every place where exactly `written` stands as a word of its own.
pub(in super::super) fn word(text: &str, written: &str, spoken: &str) -> Vec<Edit> {
    let is_free = |start: usize, end: usize| {
        let joins = |character: Option<char>| character.is_some_and(|character| character.is_alphanumeric() || character == '_');
        !joins(char_before(text, start)) && !joins(char_after(text, end))
    };
    text.match_indices(written)
        .map(|(start, found)| start..start + found.len())
        .filter(|range| is_free(range.start, range.end))
        .map(|range| Edit { range, spoken: spoken.to_string() })
        .collect()
}
