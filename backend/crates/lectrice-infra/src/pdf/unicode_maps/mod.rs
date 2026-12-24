//! Fills in the letters PDFium can't name. Many PDFs don't say which letters a glyph stands for: PDFium then reports a bare character
//! code, or nothing, for ligatures named `f_f_i`, for Type 3 fonts, and for glyph numbers. The font usually does know, through its
//! glyph names and its own character map. This writes that into the fonts' `/ToUnicode` maps in a copy of the PDF, and PDFium
//! reads the copy. A glyph that nothing identifies becomes U+FFFD, so a gap in the text can be seen.
//!
//! The copy also says the PDF has no tags. PDFium builds a page's tag tree whenever it opens the page, walking the tags of the
//! whole document each time, so a long tagged book cost time with the square of its size. The text is read without tags.
//!
//! The input must be a PDF that PDFium just wrote. It is then well formed, with one plain cross-reference table and no packed objects,
//! so no untrusted structure reaches the second parser.

mod blank_glyph;
mod font_program;
mod fonts;
mod glyph_names;
mod to_unicode;

use std::sync::Arc;

use hayro_syntax::Pdf;
use hayro_syntax::object::{Dict, Name, Object, ObjectIdentifier};
use lectrice_domain::AppResult;

use font_program::find;
use fonts::read_font;

const MAX_FONTS: usize = 10_000;
/// All new maps together.
const MAX_ADDED_BYTES: usize = 64 * 1024 * 1024;

pub struct Reading {
    /// The PDF with complete maps and without tags; `None` when the original needs no help.
    pub pdf: Option<Vec<u8>>,
    pub repaired_fonts: usize,
    pub untagged: bool,
    /// Some letters are drawn blank, and PDFium skips them unless they are revealed.
    pub has_blank_letters: bool,
}

/// `saved` is PDFium's own output. `check_time` is called before each font.
pub fn complete(saved: Vec<u8>, check_time: &dyn Fn() -> AppResult<()>) -> AppResult<Option<Reading>> {
    let Some(trailer) = Trailer::find(&saved) else { return Ok(None) };
    let saved = Arc::new(saved);
    let Ok(pdf) = Pdf::new(saved.clone()) else { return Ok(None) };
    let mut update = Update::new(saved.len(), trailer);
    let mut has_blank_letters = false;
    let fonts = pdf.objects().into_iter().filter_map(|object| match object {
        Object::Dict(dict) if is_font(&dict) => Some(dict),
        _ => None,
    });
    for font in fonts.take(MAX_FONTS) {
        check_time()?;
        let (Some(id), Some(reading)) = (font.obj_id(), read_font(&font)) else { continue };
        has_blank_letters |= reading.has_blank_letters;
        if let Some(map) = reading.to_unicode {
            update.replace_map(id, &font, &map);
        }
        if update.added.len() > MAX_ADDED_BYTES {
            break;
        }
    }
    let repaired_fonts = update.offsets.len() / 2;
    let untagged = update.mark_untagged(&pdf);
    drop(pdf);
    // The parser has let go of the bytes, so they are extended instead of copied.
    let completed = Arc::into_inner(saved).filter(|_| repaired_fonts > 0 || untagged).map(|saved| update.finish(saved));
    Ok(Some(Reading { pdf: completed, repaired_fonts, untagged, has_blank_letters }))
}

/// `saved` is PDFium's own output. A copy that says it has no tags, or `None` when it has none or can't be read.
pub fn untagged(saved: Vec<u8>) -> Option<Vec<u8>> {
    let trailer = Trailer::find(&saved)?;
    let saved = Arc::new(saved);
    let pdf = Pdf::new(saved.clone()).ok()?;
    let mut update = Update::new(saved.len(), trailer);
    let untagged = update.mark_untagged(&pdf);
    drop(pdf);
    Arc::into_inner(saved).filter(|_| untagged).map(|saved| update.finish(saved))
}

/// The entries of a dictionary as written, without its `<<` and `>>`.
fn entries<'a>(dict: &Dict<'a>) -> Option<&'a [u8]> {
    dict.data().trim_ascii().strip_prefix(b"<<").and_then(|data| data.strip_suffix(b">>"))
}

/// The parts of a composite font are fonts too, but the map belongs to the whole.
fn is_font(dict: &Dict<'_>) -> bool {
    let is = |key: &str, values: &[&[u8]]| dict.get::<Name<'_>>(key).is_some_and(|name| values.contains(&name.as_ref()));
    is("Type", &[b"Font"]) && is("Subtype", &[b"Type0", b"Type1", b"MMType1", b"TrueType", b"Type3"])
}

/// What the new end of the file needs to repeat from the old one.
struct Trailer {
    xref_offset: usize,
    object_count: u32,
    root: String,
}

impl Trailer {
    fn find(pdf: &[u8]) -> Option<Self> {
        let end = &pdf[pdf.len().saturating_sub(64)..];
        let xref_offset = number_after(end, b"startxref")?;
        let section = pdf.get(xref_offset..).filter(|section| section.starts_with(b"xref"))?;
        let trailer = &section[find(section, b"trailer")?..];
        if find(trailer, b"/Encrypt").is_some() {
            return None;
        }
        let root = &trailer[find(trailer, b"/Root")? + b"/Root".len()..];
        let root = &root[..root.iter().position(|byte| *byte == b'R')?];
        Some(Self { xref_offset, object_count: number_after(trailer, b"/Size")?.try_into().ok()?, root: String::from_utf8(root.to_vec()).ok()? })
    }
}

fn number_after(data: &[u8], key: &[u8]) -> Option<usize> {
    let rest = data[find(data, key)? + key.len()..].trim_ascii_start();
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()
}

/// New versions of some objects, appended to the file as the PDF format provides for.
struct Update {
    original_length: usize,
    trailer: Trailer,
    added: Vec<u8>,
    offsets: Vec<(u32, i32, usize)>,
}

impl Update {
    fn new(original_length: usize, trailer: Trailer) -> Self {
        Self { original_length, trailer, added: b"\n".to_vec(), offsets: Vec::new() }
    }

    fn replace_map(&mut self, font_id: ObjectIdentifier, font: &Dict<'_>, map: &str) {
        let Some(entries) = entries(font) else { return };
        let map_id = self.trailer.object_count;
        self.trailer.object_count += 1;
        self.begin(map_id, 0);
        self.added.extend_from_slice(format!("<< /Length {} >>\nstream\n{map}\nendstream\nendobj\n", map.len()).as_bytes());
        self.begin(font_id.obj_number, font_id.gen_number);
        self.added.extend_from_slice(b"<<");
        self.added.extend_from_slice(entries);
        // Of two equal keys PDFium takes the last.
        self.added.extend_from_slice(format!(" /ToUnicode {map_id} 0 R >>\nendobj\n").as_bytes());
    }

    /// A new catalog whose `/MarkInfo` says the PDF is not tagged; PDFium then builds no tag trees. False when it isn't tagged.
    fn mark_untagged(&mut self, pdf: &Pdf) -> bool {
        let id = pdf.xref().root_id();
        let Some(catalog) = pdf.xref().get::<Dict<'_>>(id) else { return false };
        let Some(entries) = entries(&catalog).filter(|_| catalog.contains_key("MarkInfo")) else { return false };
        self.begin(id.obj_number, id.gen_number);
        self.added.extend_from_slice(b"<<");
        self.added.extend_from_slice(entries);
        self.added.extend_from_slice(b" /MarkInfo << /Marked false >> >>\nendobj\n");
        true
    }

    fn begin(&mut self, number: u32, generation: i32) {
        self.offsets.push((number, generation, self.original_length + self.added.len()));
        self.added.extend_from_slice(format!("{number} {generation} obj\n").as_bytes());
    }

    /// `original` is the file the update was made for.
    fn finish(mut self, mut original: Vec<u8>) -> Vec<u8> {
        let xref_offset = self.original_length + self.added.len();
        self.offsets.sort_unstable();
        let entries: String = self.offsets.iter().map(|(number, generation, offset)| format!("{number} 1\n{offset:010} {generation:05} n \n")).collect();
        let Trailer { xref_offset: previous, object_count, root } = self.trailer;
        self.added.extend_from_slice(
            format!("xref\n{entries}trailer\n<< /Size {object_count} /Root {root}R /Prev {previous} >>\nstartxref\n{xref_offset}\n%%EOF\n").as_bytes(),
        );
        original.extend_from_slice(&self.added);
        original
    }
}
