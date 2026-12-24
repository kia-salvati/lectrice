//! Finds the codes of one font that PDFium would read wrongly, and what they stand for.

use hayro_syntax::Filter;
use hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, Stream};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use super::font_program::FontProgram;
use super::glyph_names::{self, NOTDEF, is_known_to_pdfium, is_private_use};
use super::to_unicode::ToUnicode;

/// Shown for a glyph that nothing in the PDF identifies.
const UNKNOWN: &str = "\u{FFFD}";
const SIMPLE_CODES: usize = 256;
const MAX_MAP_BYTES: usize = 4 * 1024 * 1024;
const MAX_FONT_BYTES: usize = 64 * 1024 * 1024;
/// A stream this short can't unpack to more than [`MAX_FONT_BYTES`], whatever its filter.
const MAX_OTHER_FILTER_BYTES: usize = 32 * 1024;

pub struct FontReading {
    /// The complete map, if the font needs one that differs from its own.
    pub to_unicode: Option<String>,
    /// A letter of this font is drawn blank. PDFium skips text that has nothing but such letters.
    pub has_blank_letters: bool,
}

pub fn read_font(font: &Dict<'_>) -> Option<FontReading> {
    let kind = font.get::<Name<'_>>("Subtype")?;
    let own_map = font.get::<Stream<'_>>("ToUnicode").and_then(|stream| decode(&stream, MAX_MAP_BYTES));
    let mut map = own_map.map(|content| ToUnicode::parse(&content)).unwrap_or_default();
    let is_composite = kind.as_ref() == b"Type0";
    let completed = if map.has_base_map {
        None
    } else if is_composite {
        complete_composite(font, &mut map)
    } else {
        Some(complete_simple(font, kind.as_ref(), &mut map))
    };
    // A text too long to be letters is taken out of every map, also of one that is left alone otherwise.
    let (changed, has_blank_letters) = match completed {
        Some(completed) => completed,
        None if map.has_long_text => (false, false),
        None => return None,
    };
    let code_bytes = if is_composite { 2 } else { 1 };
    Some(FontReading { to_unicode: (changed || map.is_ambiguous || map.has_long_text).then(|| map.write(code_bytes)), has_blank_letters })
}

fn complete_simple(font: &Dict<'_>, kind: &[u8], map: &mut ToUnicode) -> (bool, bool) {
    let file = font.get::<Dict<'_>>("FontDescriptor").and_then(|descriptor| font_file(&descriptor));
    let program = file.as_deref().and_then(FontProgram::parse);
    let names = code_names(font, program.as_ref());
    // In a font that names its letters, the code of an unknown name is no letter either. In a font with made-up names throughout,
    // the codes often are the letters, so they are left alone.
    let names_its_letters = names.iter().flatten().any(|name| name.len() == 1);
    let mut changed = false;
    for (code, name) in (0..=u8::MAX).zip(&names) {
        let current = map.text(u32::from(code));
        if current.as_ref().is_some_and(|text| !text.contains(is_private_use)) {
            continue;
        }
        let text = match name {
            Some(name) if name == NOTDEF => None,
            Some(name) if kind != b"Type3" && current.is_none() && is_known_to_pdfium(name) => None,
            Some(name) => {
                glyph_names::text_of(name).or_else(|| (current.is_none() && (names_its_letters || char::from(code).is_control())).then(|| UNKNOWN.to_string()))
            }
            None if font.contains_key("Encoding") || current.is_some() => None,
            None => program.as_ref().and_then(|program| program.glyph_text(program.built_in_glyph(code)?)),
        };
        if let Some(text) = text {
            map.set(u32::from(code), &text);
            changed = true;
        }
    }
    let blank = program.is_some_and(|program| {
        map.codes()
            .filter_map(|code| u8::try_from(code).ok())
            .any(|code| has_letter(map, code.into()) && program.built_in_glyph(code).is_some_and(|glyph| program.is_blank(glyph)))
    });
    (changed, blank)
}

/// `None` for encodings PDFium has tables for.
fn complete_composite(font: &Dict<'_>, map: &mut ToUnicode) -> Option<(bool, bool)> {
    let encoding = font.get::<Name<'_>>("Encoding")?;
    let descendant = font.get::<Array<'_>>("DescendantFonts")?.iter::<Dict<'_>>().next()?;
    let ordering = descendant.get::<Dict<'_>>("CIDSystemInfo").and_then(|info| info.get::<hayro_syntax::object::String<'_>>("Ordering"));
    let has_known_ordering = ordering.is_some_and(|ordering| matches!(ordering.as_bytes(), b"Japan1" | b"GB1" | b"CNS1" | b"Korea1" | b"KR"));
    if !encoding.as_ref().starts_with(b"Identity-") || has_known_ordering {
        return None;
    }
    let file = font_file(&descendant.get::<Dict<'_>>("FontDescriptor")?)?;
    let program = FontProgram::parse(&file)?;
    let glyph_map = descendant.get::<Stream<'_>>("CIDToGIDMap").and_then(|stream| decode(&stream, MAX_MAP_BYTES));
    let glyphs = match glyph_map {
        Some(bytes) => (0..=u16::MAX).zip(bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair))).collect(),
        None => program.glyphs_by_cid(),
    };
    let (mut changed, mut blank) = (false, false);
    for (code, glyph) in glyphs.into_iter().filter(|(_, glyph)| *glyph != 0) {
        let code = u32::from(code);
        let current = map.text(code);
        if current.is_none() || current.is_some_and(|text| text.contains(is_private_use)) {
            let text = program.glyph_text(glyph).or_else(|| (map.text(code).is_none() && !program.is_blank(glyph)).then(|| UNKNOWN.to_string()));
            if let Some(text) = text {
                map.set(code, &text);
                changed = true;
            }
        }
        blank = blank || (has_letter(map, code) && program.is_blank(glyph));
    }
    Some((changed, blank))
}

fn has_letter(map: &ToUnicode, code: u32) -> bool {
    map.text(code).is_some_and(|text| text.contains(char::is_alphanumeric))
}

/// The glyph name of each code, as far as the PDF or the font file gives one.
fn code_names(font: &Dict<'_>, program: Option<&FontProgram<'_>>) -> Vec<Option<String>> {
    let encoding = font.get::<Dict<'_>>("Encoding");
    let has_base = font.get::<Name<'_>>("Encoding").is_some() || encoding.as_ref().is_some_and(|encoding| encoding.contains_key("BaseEncoding"));
    let mut names: Vec<Option<String>> =
        (0..=u8::MAX).map(|code| program.filter(|_| !has_base).and_then(|program| program.built_in_name(code)).map(String::from)).collect();
    let differences = encoding.and_then(|encoding| encoding.get::<Array<'_>>("Differences"));
    let mut code = 0;
    for item in differences.iter().flat_map(|differences| differences.raw_iter()) {
        match item {
            MaybeRef::NotRef(Object::Number(number)) => code = usize::try_from(number.as_i64()).unwrap_or(SIMPLE_CODES),
            MaybeRef::NotRef(Object::Name(name)) => {
                if let Some(slot) = names.get_mut(code) {
                    *slot = Some(String::from_utf8_lossy(name.as_ref()).into_owned());
                }
                code = code.saturating_add(1);
            }
            _ => {}
        }
    }
    names
}

fn font_file(descriptor: &Dict<'_>) -> Option<Vec<u8>> {
    ["FontFile", "FontFile2", "FontFile3"].iter().find_map(|key| decode(&descriptor.get::<Stream<'_>>(*key)?, MAX_FONT_BYTES))
}

/// The stream's content, unless it unpacks to more than `limit`: a PDF is untrusted input.
fn decode(stream: &Stream<'_>, limit: usize) -> Option<Vec<u8>> {
    let raw = stream.raw_data();
    match stream.filters().as_slice() {
        [] => (raw.len() <= limit).then(|| raw.into_owned()),
        [Filter::FlateDecode] if !stream.dict().contains_key("DecodeParms") => decompress_to_vec_zlib_with_limit(&raw, limit).ok(),
        [_] if raw.len() <= MAX_OTHER_FILTER_BYTES => stream.decoded_data().ok().map(std::borrow::Cow::into_owned),
        _ => None,
    }
}
