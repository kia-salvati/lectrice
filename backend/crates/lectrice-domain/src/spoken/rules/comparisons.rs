use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{char_before, starts_with_capital, word_after, word_before};

static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d[\d,]*(?:\.\d+)?").expect("valid regex"));

/// `n < 10` is read "n less than 10", and `a > b` "a greater than b". The voice passes over the signs without a word. In a menu
/// (`File > Open`), a prompt, a tag or an arrow they mean something else.
pub(in super::super) fn comparisons(text: &str) -> Vec<Edit> {
    // `A > B > C`.
    let has_arrows = text.matches('>').nth(1).is_some();
    text.match_indices(['<', '>']).filter(|(at, sign)| compares(text, *at, sign, has_arrows)).map(|(at, sign)| edit(text, at, sign)).collect()
}

/// An amount (`>90 ms`, `> 90%`) is "more than" its number.
fn edit(text: &str, at: usize, sign: &str) -> Edit {
    let after = &text[at + 1..];
    let has_space = after.starts_with(' ');
    let is_amount = || NUMBER.find(after.trim_start()).is_some_and(|number| !has_space || after.trim_start()[number.end()..].trim_start().starts_with('%'));
    let words = match sign {
        "<" => "less than",
        _ if is_amount() => "more than",
        _ => "greater than",
    };
    Edit { range: at..at + 1, spoken: if has_space { words.to_string() } else { format!("{words} ") } }
}

fn compares(text: &str, at: usize, sign: &str, has_arrows: bool) -> bool {
    let stands_free = char_before(text, at).is_none_or(|before| before.is_whitespace() || before == '(');
    let (left, after) = (word_before(text, at), &text[at + 1..]);
    let right = after.strip_prefix(' ').unwrap_or(after);
    let right_at = text.len() - right.len();
    if !stands_free {
        return false;
    }
    if let Some(number) = NUMBER.find(right) {
        return ends_here(text, right_at + number.end()) && compares_with_number(text, at, sign, left, number.as_str());
    }
    let is_letter = |word: &str| word.trim_start_matches('(').trim_end_matches([')', ',', '.', ';', ':', '?', '!']).chars().map(char::is_alphabetic).eq([true]);
    let is_arrow = sign == ">" && has_arrows;
    !is_arrow && after.starts_with(' ') && is_letter(word_after(text, at + 1)) && (is_letter(left) || value(left).is_some())
}

fn value(number: &str) -> Option<f64> {
    number.trim_start_matches('(').replace(',', "").parse().ok()
}

/// `from 2 > 5` is an arrow. A comparison of two numbers is a true one, and at the start of a line `>` marks a quotation or a prompt.
fn compares_with_number(text: &str, at: usize, sign: &str, left: &str, right: &str) -> bool {
    if left.is_empty() {
        return sign == "<" || !text[..at].trim_end().is_empty();
    }
    let (Some(left_value), Some(right_value)) = (value(left), value(right)) else {
        return !left.ends_with(['<', '>', '=', '|', '$', '#']);
    };
    let is_true = if sign == "<" { left_value < right_value } else { left_value > right_value };
    is_true && !matches!(text[..at].split_whitespace().rev().nth(1), Some("from" | "From"))
}

/// Not `<3>`, `> 3D` or `> 2 Columns`.
fn ends_here(text: &str, end: usize) -> bool {
    !text[end..].starts_with(|next: char| matches!(next, '<' | '>' | '/' | '-') || next.is_uppercase()) && !starts_with_capital(word_after(text, end))
}
