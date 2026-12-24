//! What an embedded font file says about its glyphs: their names, the characters they stand for, and whether they are blank.

use std::collections::HashMap;

use ttf_parser::cmap::Format;
use ttf_parser::{Face, GlyphId, PlatformId, Tag, cff};

use super::blank_glyph::{is_blank_cff, is_blank_truetype};
use super::glyph_names::{self, NOTDEF, is_private_use};

/// Symbol fonts keep code `c` at U+F000 + `c`.
const SYMBOL_CODE_BASE: u32 = 0xF000;
/// A font file is untrusted input: only its first Unicode character maps are read, and they are asked about the codes
/// of the first three planes, which hold the letters of every script.
const MAX_CHARACTER_MAPS: usize = 4;
const LAST_TWO_BYTE_CODE: u32 = 0xFFFF;
const LAST_CODE: u32 = 0x2_FFFF;

pub enum FontProgram<'a> {
    Sfnt {
        face: Box<Face<'a>>,
        characters: HashMap<u16, char>,
    },
    Cff {
        table: Box<cff::Table<'a>>,
        data: &'a [u8],
    },
    /// Only the names its built-in encoding gives to the codes.
    Type1(HashMap<u8, String>),
}

impl<'a> FontProgram<'a> {
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        if let Ok(face) = Face::parse(data, 0) {
            return Some(Self::Sfnt { characters: characters_by_glyph(&face), face: Box::new(face) });
        }
        cff::Table::parse(data).map(|table| Self::Cff { table: Box::new(table), data }).or_else(|| type1_encoding(data).map(Self::Type1))
    }

    pub fn glyph_count(&self) -> u16 {
        match self {
            Self::Sfnt { face, .. } => face.number_of_glyphs(),
            Self::Cff { table, .. } => table.number_of_glyphs(),
            Self::Type1(_) => 0,
        }
    }

    /// The letters of a glyph, from the font's own character map or the glyph's name.
    pub fn glyph_text(&self, glyph: u16) -> Option<String> {
        match self {
            Self::Sfnt { face, characters } => {
                characters.get(&glyph).map(char::to_string).or_else(|| face.glyph_name(GlyphId(glyph)).and_then(glyph_names::text_of))
            }
            Self::Cff { table, .. } => table.glyph_name(GlyphId(glyph)).and_then(glyph_names::text_of),
            Self::Type1(_) => None,
        }
    }

    /// In doubt a glyph is not blank.
    pub fn is_blank(&self, glyph: u16) -> bool {
        let blank = match self {
            Self::Sfnt { face, .. } => {
                let table = |name: &[u8; 4]| face.raw_face().table(Tag::from_bytes(name));
                match (table(b"head"), table(b"loca"), table(b"glyf")) {
                    (Some(head), Some(loca), Some(glyf)) => is_blank_truetype(head, loca, glyf, glyph),
                    _ => table(b"CFF ").and_then(|cff| is_blank_cff(cff, glyph)),
                }
            }
            Self::Cff { data, .. } => is_blank_cff(data, glyph),
            Self::Type1(_) => None,
        };
        blank.unwrap_or(false)
    }

    /// The name that the font itself gives to a code.
    pub fn built_in_name(&self, code: u8) -> Option<&str> {
        let name = match self {
            Self::Cff { table, .. } => table.glyph_index(code).and_then(|glyph| table.glyph_name(glyph)),
            Self::Type1(names) => names.get(&code).map(String::as_str),
            Self::Sfnt { .. } => None,
        };
        name.filter(|name| *name != NOTDEF)
    }

    /// The glyph that a TrueType font without an encoding shows for a code.
    pub fn built_in_glyph(&self, code: u8) -> Option<u16> {
        let Self::Sfnt { face, .. } = self else { return None };
        let code = u32::from(code);
        let subtables = face.tables().cmap?.subtables;
        let glyph = subtables.into_iter().find_map(|table| match table.platform_id {
            PlatformId::Macintosh => table.glyph_index(code),
            PlatformId::Windows if !table.is_unicode() => table.glyph_index(SYMBOL_CODE_BASE + code).or_else(|| table.glyph_index(code)),
            _ => None,
        });
        glyph.map(|glyph| glyph.0).filter(|glyph| *glyph != 0)
    }

    /// The glyph of a character id: the font's own ids if it has them, else the id is the glyph's number.
    pub fn glyphs_by_cid(&self) -> HashMap<u16, u16> {
        let glyphs = 1..self.glyph_count();
        match self {
            Self::Cff { table, .. } => glyphs.map(|glyph| (table.glyph_cid(GlyphId(glyph)).unwrap_or(glyph), glyph)).collect(),
            _ => glyphs.map(|glyph| (glyph, glyph)).collect(),
        }
    }
}

/// Each map is asked about every code that can be a letter, which takes the same time whatever the map claims to hold.
fn characters_by_glyph(face: &Face<'_>) -> HashMap<u16, char> {
    let mut characters: HashMap<u16, char> = HashMap::new();
    for table in face.tables().cmap.into_iter().flat_map(|cmap| cmap.subtables).filter(|table| table.is_unicode()).take(MAX_CHARACTER_MAPS) {
        let has_long_codes = matches!(table.format, Format::TrimmedArray(_) | Format::SegmentedCoverage(_) | Format::ManyToOneRangeMappings(_));
        let last = if has_long_codes { LAST_CODE } else { LAST_TWO_BYTE_CODE };
        for character in (0..=last).filter_map(char::from_u32).filter(|character| !is_private_use(*character) && !character.is_control()) {
            if let Some(glyph) = table.glyph_index(u32::from(character)) {
                characters.entry(glyph.0).and_modify(|known| *known = character.min(*known)).or_insert(character);
            }
        }
    }
    characters
}

/// The `dup 14 /f_f_i put` lines in the readable part of a Type 1 font.
fn type1_encoding(data: &[u8]) -> Option<HashMap<u8, String>> {
    let readable = &data[..find(data, b"eexec")?];
    let encoding = String::from_utf8_lossy(&readable[find(readable, b"/Encoding")?..]);
    let words: Vec<&str> = encoding.split_ascii_whitespace().take_while(|word| *word != "def").collect();
    let entries = words.windows(4).filter(|entry| entry[0] == "dup" && entry[3] == "put");
    Some(entries.filter_map(|entry| Some((entry[1].parse().ok()?, entry[2].strip_prefix('/')?.to_string()))).collect())
}

pub fn find(data: &[u8], needle: &[u8]) -> Option<usize> {
    data.windows(needle.len()).position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type1_font_names_its_codes() {
        let font = b"%!PS-AdobeFont\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 14 /f_f_i put\ndup 65 /A put\nreadonly def\ncurrentfile eexec xx";
        let program = FontProgram::parse(font).unwrap();
        assert_eq!(program.built_in_name(14), Some("f_f_i"));
        assert_eq!(program.built_in_name(66), None);
    }

    /// A TrueType file with the three tables every parser asks for and the given character map.
    fn font_with_character_map(cmap: &[u8]) -> Vec<u8> {
        let words = |values: &[u32]| values.iter().flat_map(|value| value.to_be_bytes()).collect::<Vec<u8>>();
        let head = [words(&[0x0001_0000, 0, 0, 0x5F0F_3CF5]), vec![0, 0, 3, 232], vec![0; 34]].concat();
        let (hhea, maxp) = ([words(&[0x0001_0000]), vec![0; 32]].concat(), [words(&[0x0000_5000]), vec![1, 0]].concat());
        let tables = [(b"cmap", cmap.to_vec()), (b"head", head), (b"hhea", hhea), (b"maxp", maxp)];
        let mut font = [words(&[0x0001_0000]), vec![0, 4, 0, 64, 0, 2, 0, 0]].concat();
        let mut offset = font.len() + tables.len() * 16;
        for (tag, data) in &tables {
            font.extend([tag.to_vec(), words(&[0, offset as u32, data.len() as u32])].concat());
            offset += data.len().next_multiple_of(4);
        }
        for (_, data) in &tables {
            font.extend(data);
            font.resize(font.len().next_multiple_of(4), 0);
        }
        font
    }

    #[test]
    fn a_character_map_that_claims_every_code_thousands_of_times_is_still_read() {
        let groups = 2_000_u32;
        let every_code = [0_u32, u32::MAX, 1].map(u32::to_be_bytes).concat();
        let header = [vec![0, 12, 0, 0], (16 + groups * 12).to_be_bytes().to_vec(), vec![0; 4], groups.to_be_bytes().to_vec()].concat();
        let cmap = [vec![0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12], header, every_code.repeat(groups as usize)].concat();
        let font = font_with_character_map(&cmap);

        let program = FontProgram::parse(&font).unwrap();

        assert_eq!(program.glyph_text(u16::from(b'A') + 1).as_deref(), Some("A"));
    }

    #[test]
    fn other_bytes_are_no_font() {
        assert!(FontProgram::parse(b"").is_none());
        assert!(FontProgram::parse(b"eexec").is_none());
    }
}
