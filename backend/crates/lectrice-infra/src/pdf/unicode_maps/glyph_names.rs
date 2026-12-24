//! What the name of a glyph says about its letters (`f_f_i`, `ffi`, `uniFB03`), after Adobe's glyph naming rules.

use std::collections::HashMap;
use std::sync::LazyLock;

static GLYPH_LIST: LazyLock<HashMap<&'static str, char>> = LazyLock::new(|| {
    let lines = include_str!("glyphlist.txt").lines().filter(|line| !line.starts_with('#'));
    lines.filter_map(|line| line.split_once(';')).filter_map(|(name, code)| Some((name, char_from_hex(code)?))).collect()
});

/// Ligatures that many fonts name by their letters alone. The glyph list only has ff, fi, fl, ffi and ffl.
const PLAIN_LIGATURES: [&str; 15] = ["Th", "ct", "fb", "ffb", "ffh", "ffj", "ffk", "fft", "fh", "fj", "fk", "ft", "ti", "tt", "tti"];
/// TeX names a bigger bracket or sign after the normal one.
const TEX_SIZES: [&str; 5] = ["Bigg", "bigg", "Big", "big", "display"];
const SMALL_CAPITAL: &str = "small";
const OLD_STYLE_DIGIT: &str = "oldstyle";
pub const NOTDEF: &str = ".notdef";

/// The text of a glyph, or `None` when its name doesn't tell.
pub fn text_of(name: &str) -> Option<String> {
    // A suffix is a variant of the same letter: `a.sc`, `f_i.alt`.
    let base = name.split('.').next().filter(|base| !base.is_empty())?;
    base.split('_').map(part_text).collect()
}

/// Whether PDFium reads this name by itself: the glyph list, `uniXXXX`, and variants of those.
pub fn is_known_to_pdfium(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or_default();
    GLYPH_LIST.get(base).copied().or_else(|| single_unicode_name(base)).is_some_and(|character| !is_private_use(character))
}

pub fn is_private_use(character: char) -> bool {
    matches!(character, '\u{E000}'..='\u{F8FF}')
}

fn part_text(part: &str) -> Option<String> {
    if let Some(character) = GLYPH_LIST.get(part).filter(|character| !is_private_use(**character)) {
        return Some(character.to_string());
    }
    if PLAIN_LIGATURES.contains(&part) {
        return Some(part.to_string());
    }
    if let Some(letter) = part.strip_suffix(SMALL_CAPITAL) {
        return Some(plain(letter)?.to_lowercase().collect());
    }
    if let Some(digit) = part.strip_suffix(OLD_STYLE_DIGIT) {
        return Some(plain(digit)?.to_string());
    }
    if let Some(sign) = TEX_SIZES.iter().find_map(|size| part.strip_suffix(size)) {
        return Some(plain(sign)?.to_string());
    }
    unicode_name(part)
}

fn plain(name: &str) -> Option<char> {
    GLYPH_LIST.get(name).copied().filter(|character| !is_private_use(*character))
}

/// `uni` with one or more UTF-16 units, or `u` with one code point.
fn unicode_name(name: &str) -> Option<String> {
    if let Some(hex) = name.strip_prefix("uni").filter(|hex| is_upper_hex(hex) && hex.len().is_multiple_of(4)) {
        return hex.as_bytes().chunks(4).map(|unit| char_from_hex(std::str::from_utf8(unit).ok()?)).collect();
    }
    name.strip_prefix('u').filter(|hex| is_upper_hex(hex) && (4..=6).contains(&hex.len())).and_then(char_from_hex).map(String::from)
}

fn single_unicode_name(name: &str) -> Option<char> {
    let mut characters = unicode_name(name)?.chars().collect::<Vec<_>>().into_iter();
    characters.next().filter(|_| characters.next().is_none())
}

fn is_upper_hex(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'A'..=b'F'))
}

fn char_from_hex(hex: &str) -> Option<char> {
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).filter(|character| !character.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_name_a_ligature_gives_its_letters() {
        assert_eq!(text_of("f_f_i").as_deref(), Some("ffi"));
        assert_eq!(text_of("T_h").as_deref(), Some("Th"));
        assert_eq!(text_of("ffi").as_deref(), Some("\u{FB03}"));
        assert_eq!(text_of("uniFB03").as_deref(), Some("\u{FB03}"));
        assert_eq!(text_of("uni006600660069").as_deref(), Some("ffi"));
        assert_eq!(text_of("f_f.alt").as_deref(), Some("ff"));
        assert_eq!(text_of("tt").as_deref(), Some("tt"));
    }

    #[test]
    fn variants_keep_their_letter() {
        assert_eq!(text_of("Asmall").as_deref(), Some("a"));
        assert_eq!(text_of("oneoldstyle").as_deref(), Some("1"));
        assert_eq!(text_of("parenleftbig").as_deref(), Some("("));
        assert_eq!(text_of("a.sc").as_deref(), Some("a"));
    }

    #[test]
    fn a_name_that_says_nothing_is_not_guessed() {
        for name in ["g14", "a14", "glyph12", ".notdef", "", "cid_7", "uni12", "u110000", "f_g12"] {
            assert_eq!(text_of(name), None, "{name}");
        }
    }

    #[test]
    fn only_names_pdfium_misses_need_help() {
        assert!(is_known_to_pdfium("ffi") && is_known_to_pdfium("uniFB03") && is_known_to_pdfium("a.alt"));
        assert!(!is_known_to_pdfium("f_f_i") && !is_known_to_pdfium("Asmall") && !is_known_to_pdfium("g14"));
    }
}
