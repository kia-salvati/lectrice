use std::fmt::Write as _;

/// More than any ruler or chapter has.
const LARGEST: u32 = 39;
const TENS: [&str; 4] = ["", "X", "XX", "XXX"];
const UNITS: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];

const ORDINALS: [&str; 20] = [
    "",
    "First",
    "Second",
    "Third",
    "Fourth",
    "Fifth",
    "Sixth",
    "Seventh",
    "Eighth",
    "Ninth",
    "Tenth",
    "Eleventh",
    "Twelfth",
    "Thirteenth",
    "Fourteenth",
    "Fifteenth",
    "Sixteenth",
    "Seventeenth",
    "Eighteenth",
    "Nineteenth",
];

/// The number of a well-formed numeral up to XXXIX: not `IIII`, and not `MIX`.
pub(super) fn number(numeral: &str) -> Option<u32> {
    (1..=LARGEST).find(|number| {
        let (tens, units) = (TENS[*number as usize / 10], UNITS[*number as usize % 10]);
        numeral.strip_prefix(tens) == Some(units)
    })
}

/// `VIII` is "Eighth".
pub(super) fn ordinal(number: u32) -> String {
    let mut ordinal = String::new();
    match number {
        0..20 => ordinal.push_str(ORDINALS[number as usize]),
        20 => ordinal.push_str("Twentieth"),
        21..30 => {
            let _ = write!(ordinal, "Twenty-{}", ORDINALS[number as usize - 20].to_lowercase());
        }
        30 => ordinal.push_str("Thirtieth"),
        _ => {
            let _ = write!(ordinal, "Thirty-{}", ORDINALS[number as usize - 30].to_lowercase());
        }
    }
    ordinal
}
