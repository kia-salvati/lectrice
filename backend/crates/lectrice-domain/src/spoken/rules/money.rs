use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{char_after, char_before, word_after, word_before};

struct Currency {
    sign: &'static str,
    one: &'static str,
    many: &'static str,
    one_hundredth: &'static str,
    hundredths: &'static str,
}

const CURRENCIES: [Currency; 3] = [
    Currency { sign: "$", one: "dollar", many: "dollars", one_hundredth: "cent", hundredths: "cents" },
    Currency { sign: "€", one: "euro", many: "euros", one_hundredth: "cent", hundredths: "cents" },
    Currency { sign: "£", one: "pound", many: "pounds", one_hundredth: "penny", hundredths: "pence" },
];
/// `$5M`.
const SCALES: [(&str, &str); 7] =
    [("k", "thousand"), ("K", "thousand"), ("m", "million"), ("M", "million"), ("bn", "billion"), ("b", "billion"), ("B", "billion")];
/// `a $5 million project`: the money describes what comes next, and is said without an s.
const ARTICLES: [&str; 4] = ["a", "an", "another", "A"];
/// `$1` alone can also be a name in a program. Beside these words it is money.
const BEFORE_MONEY: &[&str] = &[
    "a", "about", "an", "another", "around", "charge", "charged", "charges", "cost", "costing", "costs", "earn", "earned", "extra", "just", "only", "over",
    "paid", "pay", "paying", "pays", "save", "saved", "saves", "spend", "spending", "spent", "than", "under", "worth",
];
const AFTER_MONEY: &[&str] = &["a", "an", "apiece", "bill", "bills", "coin", "coins", "discount", "each", "every", "fee", "note", "notes", "per"];

static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([$€£])(\d{1,3}(?:,\d{3})+|\d+)(\.\d+)?(?: (thousand|million|billion|trillion)\b|(k|K|m|M|bn|b|B)\b)?( USD\b)?").expect("valid regex")
});

/// `$3.5 million` is read "3.5 million dollars".
pub(in super::super) fn money(text: &str) -> Vec<Edit> {
    AMOUNT.captures_iter(text).filter_map(|captures| amount(text, &captures)).collect()
}

fn amount(text: &str, captures: &regex::Captures<'_>) -> Option<Edit> {
    let part = |index: usize| captures.get(index).map(|part| part.as_str());
    let whole = captures.get(0)?;
    let currency = CURRENCIES.iter().find(|currency| Some(currency.sign) == part(1))?;
    let (units, fraction) = (part(2)?, part(3));
    let scale = part(4).or_else(|| part(5).and_then(|short| SCALES.iter().find(|(written, _)| *written == short)).map(|(_, scale)| *scale));
    if !stands_free(text, whole.start(), whole.end()) || (scale.is_none() && fraction.is_none() && units.len() == 1 && !is_beside_money_words(text, &whole)) {
        return None;
    }
    let describes = ARTICLES.contains(&word_before(text, whole.start())) && word_after(text, whole.end()).starts_with(char::is_lowercase);
    let us = if part(6).is_some() { "US " } else { "" };
    let name = |is_one: bool| if is_one || describes { currency.one } else { currency.many };
    let hundredths = fraction.filter(|fraction| scale.is_none() && !describes && fraction.len() == 3).and_then(|fraction| fraction[1..].parse::<u32>().ok());
    let spoken = match (scale, hundredths) {
        (Some(scale), _) => format!("{units}{} {scale} {us}{}", fraction.unwrap_or_default(), name(false)),
        (None, Some(0)) => format!("{units} {us}{}", name(units == "1")),
        (None, Some(hundredths)) => {
            let small = format!("{hundredths} {}", if hundredths == 1 { currency.one_hundredth } else { currency.hundredths });
            if units == "0" { small } else { format!("{units} {us}{} and {small}", name(units == "1")) }
        }
        (None, None) => format!("{units}{} {us}{}", fraction.unwrap_or_default(), name(units == "1" && fraction.is_none())),
    };
    Some(Edit { range: whole.range(), spoken })
}

/// Not `US$5`, `-$5`, `$5kg`, `$5–10` or `$3.5-million`.
fn stands_free(text: &str, start: usize, end: usize) -> bool {
    let is_free_before = char_before(text, start).is_none_or(|before| !before.is_alphanumeric() && !matches!(before, '-' | '−' | '$' | '\\' | '`' | '=' | '{'));
    let mut after = text[end..].chars();
    let is_free_after = match (after.next(), after.next()) {
        (Some(next), _) if next.is_alphanumeric() => false,
        (Some('-' | '–' | '.' | ','), Some(second)) => !second.is_alphanumeric(),
        (Some('`' | '}' | '+'), _) => false,
        _ => true,
    };
    is_free_before && is_free_after
}

fn is_beside_money_words(text: &str, amount: &regex::Match<'_>) -> bool {
    BEFORE_MONEY.contains(&word_before(text, amount.start()).to_lowercase().as_str())
        || AFTER_MONEY.contains(&word_after(text, amount.end()))
        || char_after(text, amount.end()) == Some('/')
}
