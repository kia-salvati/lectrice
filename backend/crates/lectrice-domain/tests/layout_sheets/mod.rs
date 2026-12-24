#![allow(dead_code)]

//! Pages set in invented text, for the tests of layouts: runs and shapes are placed the way a PDF has them.

use lectrice_domain::cleaning::clean_content;
use lectrice_domain::{BlockKind, BoundingBox, CleanedDocument, GraphicKind, PageGraphic, PdfContent, PdfPage, TextRun};

pub const BODY: &str = "TimesNewRomanPSMT";
pub const LABEL: &str = "Arial-BoldMT";
pub const BODY_SIZE: f32 = 10.0;
pub const PITCH: f32 = 12.0;
/// An average glyph width as a share of the size.
pub const GLYPH: f32 = 0.45;

/// Full lines of a paragraph, 80 characters or so.
pub const PROSE: [&str; 4] = [
    "The keeper climbs the tower before dusk and trims the wick of every lamp he can",
    "find, because the boats that come home late look for the light and not for the",
    "bell. When the fog is thick he rings the bell as well, once for each boat that he",
    "has written in his book, and he does not sleep before the last one has come home.",
];

/// The left and right edge of the text.
pub const COLUMN: (f32, f32) = (72.0, 450.0);
/// A paragraph of some lines in `COLUMN`.
pub const STORY: &str = "The keeper walks along the quay every evening and counts the boats that have come home. When one is missing he waits. He \
    lights the second lamp then, and nobody goes to bed before its owner has been seen from the tower. In the winter the ice closes the \
    harbour for some weeks. The boats lie on the shingle and the men mend their nets beside the stove. The keeper writes the letters of \
    those who never learned it. He asks for nothing in return, but in the spring there is always a fish on his step.";

#[derive(Default)]
pub struct Sheets {
    pub content: PdfContent,
}

impl Sheets {
    /// Letter pages.
    pub fn new() -> Self {
        let mut sheets = Self::default();
        sheets.page();
        sheets
    }

    pub fn page(&mut self) {
        let index = u32::try_from(self.content.pages.len()).unwrap() + 1;
        self.content.pages.push(PdfPage { index, width: 612.0, height: 792.0, quarter_turns: 0, label: None });
    }

    pub fn index(&self) -> u32 {
        self.content.pages.last().unwrap().index
    }

    pub fn set(&mut self, left: f32, baseline: f32, size: f32, font: &str, text: &str) -> f32 {
        let right = left + text.chars().count() as f32 * size * GLYPH;
        let bbox = BoundingBox { left, bottom: baseline - size * 0.2, right, top: baseline + size * 0.7 };
        let pdf_page = self.index();
        self.content.runs.push(TextRun {
            pdf_page,
            text: text.into(),
            font_name: font.into(),
            font_size: size,
            bbox,
            baseline,
            line_end_hyphen: false,
            slanted: false,
        });
        right
    }

    /// Lines of body text from `baseline` down; returns the baseline under them.
    pub fn lines(&mut self, left: f32, baseline: f32, lines: &[&str]) -> f32 {
        lines.iter().fold(baseline, |baseline, line| {
            self.set(left, baseline, BODY_SIZE, BODY, line);
            baseline - PITCH
        })
    }

    /// `text` from `baseline` down as a word processor sets it: `measure` gives the left and right edge of each line by its number.
    pub fn wrap(&mut self, baseline: f32, text: &str, measure: impl Fn(usize) -> (f32, f32)) -> f32 {
        let (mut line, mut row) = (String::new(), 0);
        let mut baseline = baseline;
        for word in text.split_whitespace() {
            let (left, right) = measure(row);
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if left + longer.chars().count() as f32 * BODY_SIZE * GLYPH > right {
                self.set(left, baseline, BODY_SIZE, BODY, &line);
                line = word.to_string();
                row += 1;
                baseline -= PITCH;
            } else {
                line = longer;
            }
        }
        self.set(measure(row).0, baseline, BODY_SIZE, BODY, &line);
        baseline - PITCH
    }

    pub fn shape(&mut self, kind: GraphicKind, left: f32, bottom: f32, right: f32, top: f32) {
        let pdf_page = self.index();
        self.content.graphics.push(PageGraphic { pdf_page, kind, bbox: BoundingBox { left, bottom, right, top } });
    }

    pub fn rule(&mut self, left: f32, right: f32, y: f32) {
        self.shape(GraphicKind::Straight, left, y, right, y + 0.5);
    }

    pub fn clean(&self) -> CleanedDocument {
        clean_content(&self.content)
    }
}

pub fn blocks(document: &CleanedDocument) -> Vec<(BlockKind, String)> {
    document.blocks.iter().map(|block| (block.kind, block.spans.iter().map(|span| span.text.as_str()).collect())).collect()
}

pub fn texts_of(document: &CleanedDocument, kind: BlockKind) -> Vec<String> {
    blocks(document).into_iter().filter(|(of, _)| *of == kind).map(|(_, text)| text).collect()
}
