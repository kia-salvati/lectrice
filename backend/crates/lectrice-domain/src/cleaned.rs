use serde::{Deserialize, Serialize};

use crate::document::{BlockKind, PageLabel};
use crate::pdf::{BoundingBox, OutlineItem};

/// The cleaner's output: blocks of text without sentence ids yet.
/// Import splits each block's text into sentences and numbers them into a [`crate::Document`].
/// `outline` is the PDF's, kept so the table of contents can be built once sentence ids exist.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CleanedDocument {
    pub title: Option<String>,
    pub page_count: u32,
    pub pages: Vec<PageLabel>,
    pub outline: Vec<OutlineItem>,
    /// Chapters found in the running headers of a PDF without an outline.
    pub chapters: Vec<OutlineItem>,
    pub blocks: Vec<CleanedBlock>,
    /// Every line that isn't in `blocks`, with the rule that took it out. Not saved; the order check and the
    /// import log read it, so nothing disappears without a reason.
    pub removed: Vec<RemovedLine>,
}

/// Why a line of the PDF is not in the cleaned document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RemovalRule {
    RunningHeaderOrFooter,
    PageNumber,
    TableOfContents,
    Index,
    /// A conversion tool's leftover, such as calibre's "Click here to view code image".
    ToolLeftover,
    /// A label in a picture: it is shown as part of the picture.
    InsideFigure,
    /// Slanted text that repeats on pages (`DRAFT` across the page, a stamp in the margin).
    Watermark,
    /// Sideways text beside the page's own.
    MarginText,
    /// A raised footnote mark whose note isn't in the document.
    NoteMark,
    CitationMarker,
    ReferenceList,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemovedLine {
    pub page_index: u32,
    pub rule: RemovalRule,
    pub text: String,
}

/// The block's shown text is its spans joined in order. `page_index` is the page it starts on.
#[derive(Debug, Clone, PartialEq)]
pub struct CleanedBlock {
    pub kind: BlockKind,
    pub level: Option<u8>,
    pub page_index: u32,
    pub spans: Vec<TextSpan>,
    /// Set for figures only, which have no spans.
    pub figure: Option<FigureRegion>,
}

/// The part of a page that is shown as a picture.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureRegion {
    pub pdf_page: u32,
    /// On the page turned by `quarter_turns`.
    pub bbox: BoundingBox,
    pub quarter_turns: u8,
    /// How much of the text column the figure fills, up to 1.
    pub column_share: f32,
}

/// A stretch of shown text on one page. `spoken: false` marks text that is shown but skipped
/// in speech (citation markers, URLs, emoji).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    pub text: String,
    pub page_index: u32,
    pub spoken: bool,
}
