//! No letter of a PDF is lost, whichever way its font names its glyphs, and a glyph that nothing names leaves a visible mark.
//! The fonts are drawn here (Type 3), so that the tests need no font files.

mod pdf_support;
mod pdf_writer;

use std::fmt::Write as _;

use lectrice_domain::{Cancellation, PdfTextSource};
use pdf_support::text_source;
use pdf_writer::assemble;

/// The codes TeX gives to ff, ffi and ffl.
const LIGATURE_CODES: [u8; 3] = [0x0B, 0x0E, 0x0F];
/// `The o(ffi)ce sta(ff) e(ffl)uent.`
const TEXT: &[u8] = b"The o\x0Ece sta\x0B e\x0Fuent.";
const EXPECTED: &str = "The office staff effluent.";
const FILLED: &str = "500 0 0 0 450 600 d1 50 0 400 600 re f";
const BLANK: &str = "500 0 0 0 0 0 d1";

/// A one-page PDF with `TEXT` in a font whose ligatures have these glyph names.
struct FontPdf<'a> {
    ligature_names: [&'a str; 3],
    /// `<code> <text>` lines of its `/ToUnicode` map.
    to_unicode: Option<&'a str>,
    ligature_glyph: &'a str,
}

impl FontPdf<'_> {
    fn read(&self) -> String {
        let content = text_source().read_runs(&self.bytes(), &Cancellation::default()).unwrap();
        content.runs.iter().map(|run| run.text.as_str()).collect()
    }

    fn bytes(&self) -> Vec<u8> {
        let mut differences = String::from("32 /space 46 /period");
        for letter in (b'A'..=b'Z').chain(b'a'..=b'z') {
            write!(differences, " {letter} /{}", char::from(letter)).unwrap();
        }
        let mut glyphs = String::from("/space 6 0 R /period 5 0 R");
        for letter in (b'A'..=b'Z').chain(b'a'..=b'z') {
            write!(glyphs, " /{} 5 0 R", char::from(letter)).unwrap();
        }
        for (code, name) in LIGATURE_CODES.iter().zip(self.ligature_names) {
            write!(differences, " {code} /{name}").unwrap();
            write!(glyphs, " /{name} 7 0 R").unwrap();
        }
        let widths = "500 ".repeat(256);
        let map_key = if self.to_unicode.is_some() { "/ToUnicode 8 0 R" } else { "" };
        let hex: String = TEXT.iter().map(|byte| format!("{byte:02X}")).collect();
        let entries = self.to_unicode.unwrap_or_default();
        let map = format!("begincmap 1 begincodespacerange <00> <FF> endcodespacerange {} beginbfchar {entries} endbfchar endcmap", entries.lines().count());
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 9 0 R >> >> >>".to_string(),
            stream(&format!("BT /F1 12 Tf 72 700 Td <{hex}> Tj ET")),
            stream(FILLED),
            stream(BLANK),
            stream(self.ligature_glyph),
            stream(&map),
            format!(
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 500 700] /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 0 /LastChar 255 /Widths [{widths}] \
                 /CharProcs << {glyphs} >> /Encoding << /Type /Encoding /Differences [{differences}] >> /Resources << >> {map_key} >>"
            ),
        ];
        assemble(&objects)
    }
}

fn stream(content: &str) -> String {
    format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())
}

fn named(ligature_names: [&str; 3]) -> FontPdf<'_> {
    FontPdf { ligature_names, to_unicode: None, ligature_glyph: FILLED }
}

#[test]
fn ligatures_are_read_from_their_glyph_names() {
    for names in [["f_f", "f_f_i", "f_f_l"], ["ff", "ffi", "ffl"], ["uniFB00", "uniFB03", "uniFB04"], ["f_f.alt", "uni006600660069", "f_f_l.liga"]] {
        assert_eq!(named(names).read(), EXPECTED, "{names:?}");
    }
}

#[test]
fn the_map_in_the_pdf_beats_names_that_say_nothing() {
    let font = FontPdf { to_unicode: Some("<0B> <00660066>\n<0E> <006600660069>\n<0F> <FB04>"), ..named(["g11", "g14", "g15"]) };
    assert_eq!(font.read(), EXPECTED);
}

/// As in a real book: the map lists a code twice, and PDFium takes the zero.
#[test]
fn a_zero_in_the_map_does_not_hide_the_letters() {
    let font = FontPdf { to_unicode: Some("<0B> <0000>\n<0B> <00660066>\n<0E> <0000>\n<0E> <006600660069>\n<0F> <FB04>"), ..named(["g11", "g14", "g15"]) };
    assert_eq!(font.read(), EXPECTED);
}

#[test]
fn a_glyph_that_nothing_identifies_leaves_a_mark() {
    assert_eq!(named(["g11", "g14", "g15"]).read(), "The o\u{FFFD}ce sta\u{FFFD} e\u{FFFD}uent.");
}
