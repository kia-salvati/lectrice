use serde::{Deserialize, Serialize};

use crate::document::Document;

/// What the app holds at most for each text while it is cleaned and made a document, however short it is, and how often for each letter of
/// it, of its font's name, of labels and of bookmarks. Measured on pages full of fourteen kinds of texts, the most was 1 600 bytes and 5
/// copies.
const BYTES_PER_TEXT: usize = 2_000;
const LETTER_COPIES: usize = 8;
/// Each at a place of its own takes the most: 276 bytes were measured.
const BYTES_PER_GRAPHIC: usize = 300;
const BYTES_PER_PAGE: usize = 1_000;
const BYTES_PER_BOOKMARK: usize = 1_000;
/// One text can hold thousands of sentences. A million of two letters took 121 bytes each, saving included.
const BYTES_PER_SENTENCE: usize = 160;

/// Everything the cleaner needs from a PDF, with no PDF library types.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfContent {
    pub title: Option<String>,
    pub pages: Vec<PdfPage>,
    pub runs: Vec<TextRun>,
    /// Pictures and drawings, in drawing order.
    #[serde(default)]
    pub graphics: Vec<PageGraphic>,
    pub outline: Vec<OutlineItem>,
}

impl PdfContent {
    /// The most texts a page and a whole document can have to be cleaned in little time and memory. Of the seven real books, the
    /// fullest page has 242 and the longest book (1 032 pages) 49 055.
    pub const MAX_PAGE_TEXTS: usize = 30_000;
    pub const MAX_TEXTS: usize = 1_000_000;

    /// The memory it takes at most to turn this content into a document, beyond the content itself.
    pub fn cleaning_bytes(&self) -> u64 {
        let of_texts: usize = self.runs.iter().map(|run| run.text.len() + run.font_name.len()).sum();
        let of_labels: usize = self.pages.iter().filter_map(|page| page.label.as_ref()).map(String::len).sum();
        let of_bookmarks: usize = self.outline.iter().map(|item| item.title.len()).sum();
        let sentences: usize = self.runs.iter().map(|run| run.text.chars().filter(|character| can_end_sentence(*character)).count()).sum();
        let bytes = (of_texts + of_labels + of_bookmarks) * LETTER_COPIES
            + self.runs.len() * BYTES_PER_TEXT
            + self.graphics.len() * BYTES_PER_GRAPHIC
            + self.pages.len() * BYTES_PER_PAGE
            + self.outline.len() * BYTES_PER_BOOKMARK
            + sentences.min(Document::MAX_SENTENCES) * BYTES_PER_SENTENCE;
        bytes as u64
    }
}

/// Also the signs of other scripts, and quotes and dashes with them: the splitter knows more of them than this has to.
fn can_end_sentence(character: char) -> bool {
    matches!(character, '.' | '!' | '?') || !character.is_ascii() && !character.is_alphanumeric()
}

/// PDF page size in points, as read: turned upright when the page is stored or set sideways. `label` is the embedded page label, if the PDF has one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfPage {
    pub index: u32,
    pub width: f32,
    pub height: f32,
    /// How far the page was turned clockwise to be read, in quarter turns.
    #[serde(default)]
    pub quarter_turns: u8,
    pub label: Option<String>,
}

impl PdfPage {
    /// A longer label is cut when it is read. A PDF can give every page the same label of any length, and it is kept with each of them.
    pub const MAX_LABEL_CHARS: usize = 40;
}

/// A piece of text in one font and size on one baseline, in PDFium character order.
/// `font_size` is the effective (scaled) size. `line_end_hyphen` marks a run whose last char is a
/// hyphen PDFium found at a line end (PDFium removes the line break after it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    pub pdf_page: u32,
    pub text: String,
    pub font_name: String,
    pub font_size: f32,
    pub bbox: BoundingBox,
    pub baseline: f32,
    pub line_end_hyphen: bool,
    /// Not running left to right on the upright page: a watermark, a stamp in the margin, a turned axis label.
    #[serde(default)]
    pub slanted: bool,
}

/// One picture or drawn shape on a page. The cleaner groups them into figures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageGraphic {
    pub pdf_page: u32,
    /// The visible part, on the upright page.
    pub bbox: BoundingBox,
    pub kind: GraphicKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GraphicKind {
    /// A raster image. `fingerprint` is the same for the same image data, so a logo repeated on pages is known.
    Image { fingerprint: u64 },
    /// Only horizontal and vertical lines: rules, boxes, table grids, shading behind text.
    Straight,
    /// Curves, slanted lines or gradients, which tables and text boxes don't have.
    Shape,
}

/// PDF coordinates in points: the origin is the bottom-left corner of the upright page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
}

impl BoundingBox {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.top - self.bottom
    }

    pub fn union(self, other: Self) -> Self {
        Self { left: self.left.min(other.left), bottom: self.bottom.min(other.bottom), right: self.right.max(other.right), top: self.top.max(other.top) }
    }
}

/// One bookmark. `level` starts at 1 for top-level items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineItem {
    pub title: String,
    pub level: u8,
    pub pdf_page: Option<u32>,
}

impl OutlineItem {
    /// A longer title is cut when it is read: bookmarks can share one of any length. The table of contents shows 120 characters.
    pub const MAX_TITLE_CHARS: usize = 300;
}
