//! A font's `/ToUnicode` map: which letters a character code stands for.

use std::collections::BTreeMap;
use std::fmt::Write as _;

const MAX_CODE: u32 = 0xFFFF;
/// One code stands for a letter or a ligature's few. A longer text is left out.
const MAX_TEXT_UNITS: usize = 64;
/// A map has at most 65 536 codes. One that names more than a few times as many is read no further.
const MAX_READ_CODES: usize = 4 * 65_536;
/// The PDF reference allows this many entries in one section.
const SECTION_SIZE: usize = 100;

#[derive(Debug, Default, PartialEq)]
pub struct ToUnicode {
    entries: BTreeMap<u32, Vec<u16>>,
    /// A code has a usable and an unusable reading. PDFium picks the lower one, which is the unusable zero.
    pub is_ambiguous: bool,
    /// Part of the map is in a predefined one that isn't in the PDF.
    pub has_base_map: bool,
    /// A code had a text too long to be letters, which was left out. PDFium would read it as it is.
    pub has_long_text: bool,
}

impl ToUnicode {
    pub fn parse(data: &[u8]) -> Self {
        let mut map = Self::default();
        let mut words = Words { rest: data };
        let mut room = MAX_READ_CODES;
        while let Some(word) = words.next() {
            match word {
                Word::Other(b"beginbfchar") => map.read_chars(&mut words, &mut room),
                Word::Other(b"beginbfrange") => map.read_ranges(&mut words, &mut room),
                Word::Other(b"usecmap") => map.has_base_map = true,
                Word::Other(name) if name.starts_with(b"/Adobe-") && name.ends_with(b"-UCS2") => map.has_base_map = true,
                _ => {}
            }
        }
        map
    }

    pub fn set(&mut self, code: u32, text: &str) {
        self.entries.insert(code, text.encode_utf16().collect());
    }

    /// The text of a code, unless the map says nothing usable about it.
    pub fn text(&self, code: u32) -> Option<String> {
        self.entries.get(&code).filter(|units| is_usable(units)).map(|units| String::from_utf16_lossy(units))
    }

    pub fn codes(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.keys().copied()
    }

    /// The map as a PDF stream's content. `code_bytes` is the length of one character code.
    pub fn write(&self, code_bytes: usize) -> String {
        let digits = code_bytes * 2;
        let mut text = format!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapType 2 def\n1 begincodespacerange\n<{:0digits$X}> <{}>\nendcodespacerange\n",
            0,
            "F".repeat(digits)
        );
        let entries: Vec<_> = self.entries.iter().collect();
        for section in entries.chunks(SECTION_SIZE) {
            let _ = writeln!(text, "{} beginbfchar", section.len());
            for (code, units) in section {
                let hex: String = units.iter().map(|unit| format!("{unit:04X}")).collect();
                let _ = writeln!(text, "<{code:0digits$X}> <{hex}>");
            }
            text.push_str("endbfchar\n");
        }
        text.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        text
    }

    /// `room` is how many more codes the map may name.
    fn read_chars(&mut self, words: &mut Words<'_>, room: &mut usize) {
        while let (Some(Word::Hex(code)), Some(Word::Hex(text))) = (words.next(), words.next()) {
            self.add(code_of(&code), units_of(&text), room);
        }
    }

    fn read_ranges(&mut self, words: &mut Words<'_>, room: &mut usize) {
        while let (Some(Word::Hex(first)), Some(Word::Hex(last))) = (words.next(), words.next()) {
            let first = code_of(&first);
            // As in PDFium: a range stays within one value of the high byte.
            let last = (first & !0xFF) | (code_of(&last) & 0xFF);
            match words.next() {
                Some(Word::Hex(text)) => {
                    let mut units = units_of(&text);
                    if units.len() > MAX_TEXT_UNITS {
                        self.has_long_text = true;
                        continue;
                    }
                    for code in (first..=last).take(*room) {
                        self.add(code, units.clone(), room);
                        if let Some(unit) = units.last_mut() {
                            *unit = unit.wrapping_add(1);
                        }
                    }
                }
                Some(Word::Open) => {
                    let mut code = first;
                    while let Some(Word::Hex(text)) = words.next() {
                        if code <= last {
                            self.add(code, units_of(&text), room);
                            code += 1;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    /// Of two readings the usable one counts, then the first.
    fn add(&mut self, code: u32, units: Vec<u16>, room: &mut usize) {
        if units.len() > MAX_TEXT_UNITS {
            self.has_long_text = true;
            return;
        }
        if code > MAX_CODE || units.is_empty() || *room == 0 {
            return;
        }
        *room -= 1;
        match self.entries.get(&code).map(|known| is_usable(known)) {
            None => {
                self.entries.insert(code, units);
            }
            Some(known_is_usable) if known_is_usable != is_usable(&units) => {
                self.is_ambiguous = true;
                if !known_is_usable {
                    self.entries.insert(code, units);
                }
            }
            Some(_) => {}
        }
    }
}

/// Zero, other control codes and the replacement character stand for no letter.
fn is_usable(units: &[u16]) -> bool {
    let is_letterless = |unit: &u16| matches!(unit, 0..=8 | 0x0B | 0x0C | 0x0E..=0x1F | 0xFFFD..=0xFFFF);
    !units.is_empty() && !units.iter().any(is_letterless)
}

/// Codes too long to be real end up above `MAX_CODE`.
fn code_of(digits: &[u8]) -> u32 {
    digits.iter().fold(0_u32, |code, digit| code.saturating_mul(16).saturating_add(u32::from(*digit)))
}

fn units_of(digits: &[u8]) -> Vec<u16> {
    digits.as_chunks::<4>().0.iter().map(|unit| unit.iter().fold(0, |value, digit| value * 16 + u16::from(*digit))).collect()
}

enum Word<'a> {
    /// The digits of `<0041>`, as numbers.
    Hex(Vec<u8>),
    Open,
    Other(&'a [u8]),
}

struct Words<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for Words<'a> {
    type Item = Word<'a>;

    fn next(&mut self) -> Option<Word<'a>> {
        self.rest = self.rest.trim_ascii_start();
        while self.rest.first() == Some(&b'%') {
            let end = self.rest.iter().position(|byte| matches!(byte, b'\r' | b'\n')).unwrap_or(self.rest.len());
            self.rest = self.rest[end..].trim_ascii_start();
        }
        let (first, after) = self.rest.split_first()?;
        match first {
            b'[' => {
                self.rest = after;
                Some(Word::Open)
            }
            b'<' if after.first() != Some(&b'<') => {
                let end = after.iter().position(|byte| *byte == b'>').unwrap_or(after.len());
                self.rest = after.get(end + 1..).unwrap_or_default();
                Some(Word::Hex(after[..end].iter().filter_map(|byte| char::from(*byte).to_digit(16)).map(|digit| digit as u8).collect()))
            }
            _ => {
                let is_end = |byte: &u8| byte.is_ascii_whitespace() || matches!(byte, b'<' | b'>' | b'[' | b']' | b'/');
                let length = 1 + after.iter().position(is_end).unwrap_or(after.len());
                let (word, rest) = self.rest.split_at(length);
                self.rest = rest;
                Some(Word::Other(word))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chars_ranges_and_lists_are_read() {
        let map =
            ToUnicode::parse(b"2 beginbfchar <01> <0041> <02> <006600660069> endbfchar 2 beginbfrange <10><12><0061> <20> <21> [<0031> <0032>] endbfrange");
        let texts: Vec<_> = [1, 2, 0x10, 0x12, 0x20, 0x21, 0x22].map(|code| map.text(code)).into();
        assert_eq!(texts, ["A", "ffi", "a", "c", "1", "2", ""].map(|text| Some(text.to_string()).filter(|text| !text.is_empty())));
        assert!(!map.is_ambiguous);
    }

    #[test]
    fn a_zero_never_hides_the_letters() {
        for content in ["2 beginbfchar <01> <0000> <01> <FB03> endbfchar", "2 beginbfchar <01> <FB03> <01> <0000> endbfchar"] {
            let map = ToUnicode::parse(content.as_bytes());
            assert_eq!(map.text(1).as_deref(), Some("\u{FB03}"));
            assert!(map.is_ambiguous);
        }
        assert_eq!(ToUnicode::parse(b"1 beginbfchar <01> <0000> endbfchar").text(1), None);
    }

    #[test]
    fn a_written_map_reads_back_the_same() {
        let mut map = ToUnicode::default();
        for code in 0..250 {
            map.set(code, "ffi");
        }
        map.set(7, "𝐬");
        assert_eq!(ToUnicode::parse(map.write(1).as_bytes()), map);
        assert_eq!(ToUnicode::parse(map.write(2).as_bytes()), map);
    }

    #[test]
    fn a_text_of_megabytes_for_one_code_is_left_out() {
        let content = format!("1 beginbfrange <00> <FF> <{}> endbfrange 1 beginbfchar <41> <0041> endbfchar", "0041".repeat(1_000_000));
        let map = ToUnicode::parse(content.as_bytes());
        assert_eq!(map.codes().collect::<Vec<_>>(), [0x41]);
        assert!(map.write(1).len() < 1024);
        assert!(map.has_long_text);
        assert!(!ToUnicode::parse(b"1 beginbfchar <41> <0041> endbfchar").has_long_text);
    }

    #[test]
    fn a_map_that_names_its_codes_over_and_over_is_read_no_further() {
        let ranges = "<00><FF><0041>".repeat(MAX_READ_CODES / 256);
        let spent = ToUnicode::parse(format!("1 beginbfrange {ranges} endbfrange 1 beginbfchar <0100> <0058> endbfchar").as_bytes());
        assert_eq!((spent.text(1).as_deref(), spent.text(0x100).as_deref(), spent.codes().count()), (Some("B"), None, 256));
        let with_room = ToUnicode::parse(format!("1 beginbfrange {} endbfrange 1 beginbfchar <0100> <0058> endbfchar", &ranges[14..]).as_bytes());
        assert_eq!(with_room.text(0x100).as_deref(), Some("X"));
    }

    #[test]
    fn broken_maps_end_quietly() {
        for content in ["1 beginbfchar <01>", "1 beginbfrange <00> <FFFFFFFFFF> <", "1 beginbfrange <01> <02> [", "<", "%"] {
            ToUnicode::parse(content.as_bytes());
        }
    }
}
