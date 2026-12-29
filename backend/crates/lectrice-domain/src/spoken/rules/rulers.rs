use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::{AFTER_THE_SPEAKER, char_after, starts_with_capital, word_after};
use super::roman;

/// Names that rulers and popes share with few numbered things. Not `Mark`, `Martin` or `Victoria`: those are tanks, people with an initial and
/// trains.
const NAMES: &[&str] = &[
    "Adrian",
    "Albert",
    "Alexander",
    "Alexios",
    "Alfonso",
    "Amenhotep",
    "Antiochus",
    "Artaxerxes",
    "Baldwin",
    "Benedict",
    "Boniface",
    "Carlos",
    "Casimir",
    "Catherine",
    "Celestine",
    "Charles",
    "Christian",
    "Clement",
    "Cleopatra",
    "Constantine",
    "Darius",
    "David",
    "Edward",
    "Elizabeth",
    "Emanuel",
    "Emmanuel",
    "Eugene",
    "Ferdinand",
    "Francis",
    "Franz",
    "Frederick",
    "Friedrich",
    "George",
    "Gregory",
    "Gustav",
    "Haakon",
    "Harald",
    "Henry",
    "Honorius",
    "Innocent",
    "Isabella",
    "Ivan",
    "James",
    "Joao",
    "John",
    "Joseph",
    "Juan",
    "Julius",
    "Justinian",
    "Karl",
    "Leo",
    "Leopold",
    "Louis",
    "Ludwig",
    "Margrethe",
    "Mary",
    "Maximilian",
    "Mehmed",
    "Murad",
    "Napoleon",
    "Nicholas",
    "Olav",
    "Oscar",
    "Otto",
    "Paul",
    "Pedro",
    "Peter",
    "Philip",
    "Philippe",
    "Pius",
    "Ptolemy",
    "Ramesses",
    "Ramses",
    "Richard",
    "Robert",
    "Rudolf",
    "Selim",
    "Seti",
    "Sigismund",
    "Sixtus",
    "Stephen",
    "Suleiman",
    "Theodosius",
    "Thutmose",
    "Umberto",
    "Urban",
    "Wilhelm",
    "William",
    "Xerxes",
];
/// There was a John XXIII. `XXX` is something else.
const LARGEST_NUMBER: u32 = 25;
const RANKS: &[&str] = &[
    "Archduke", "Caliph", "Czar", "Duke", "Elector", "Emperor", "Empress", "Kaiser", "King", "Pharaoh", "Pope", "Prince", "Princess", "Queen", "Shah",
    "Sultan", "Tsar",
];

static RULER: LazyLock<Regex> = LazyLock::new(|| {
    let names = NAMES.join("|");
    Regex::new(&format!(r"\b(?:{names}|{})(?: the)? ([IVX]+)\b", names.to_uppercase())).expect("valid regex")
});

/// `Henry VIII` is read "Henry the Eighth".
pub(in super::super) fn rulers(text: &str) -> Vec<Edit> {
    let ruler = |captures: regex::Captures<'_>| {
        let (whole, numeral) = (captures.get(0)?, captures.get(1)?);
        let number = roman::number(numeral.as_str()).filter(|number| *number <= LARGEST_NUMBER)?;
        let has_dot = has_dot(text, numeral.end());
        if numeral.len() == 1 && !has_dot && !is_numeral(text, whole.start(), numeral.as_str(), numeral.end()) {
            return None;
        }
        let has_article = whole.as_str().contains(" the ");
        let article = if has_article { "" } else { "the " };
        let end = numeral.end() + usize::from(has_dot);
        Some(Edit { range: numeral.start()..end, spoken: format!("{article}{}", roman::ordinal(number)) })
    };
    RULER.captures_iter(text).filter_map(ruler).collect()
}

/// Older books write `Louis XVI., King of France` and `under Louis XVI. they`. The voice takes the dot for the end of the sentence. In
/// `Louis XVI. Then` it can be that.
fn has_dot(text: &str, end: usize) -> bool {
    let Some(after) = text[end..].strip_prefix('.') else { return false };
    after.starts_with([',', ';', ':', ')']) || word_after(text, end + 1).starts_with(char::is_lowercase)
}

/// One letter can also be an initial (`George V. Higgins`), a part of a word (`V-shaped`), or the one who speaks.
fn is_numeral(text: &str, name_at: usize, letter: &str, end: usize) -> bool {
    let next = word_after(text, end);
    let is_free = match char_after(text, end) {
        None => true,
        Some('.') => !starts_with_capital(word_after(text, end + 1)),
        Some(' ') => !starts_with_capital(next),
        Some(sign) => sign != '-' && sign != '/',
    };
    is_free && (letter != "I" || (has_rank(text, name_at) && !AFTER_THE_SPEAKER.contains(&next) && !matches!(char_after(text, end), Some('\'' | '’'))))
}

/// `King Charles` or `King Juan Carlos`.
fn has_rank(text: &str, name_at: usize) -> bool {
    let is_rank = |word: &str| RANKS.iter().any(|rank| *rank == word || rank.to_uppercase() == word);
    let mut before = text[..name_at].split_whitespace().rev();
    before.next().is_some_and(|word| is_rank(word) || (starts_with_capital(word) && before.next().is_some_and(is_rank)))
}
