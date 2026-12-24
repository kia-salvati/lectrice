#![allow(dead_code)]

//! Pages that no book has, made from fixed seeds: a PDF is untrusted input, and a few kilobytes can put thousands of texts and shapes at
//! any place of a page. For the guards that look at what a document costs (`cleaning_growth.rs` here, `import_growth.rs` in
//! `lectrice-infra`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use lectrice_domain::{BoundingBox, GraphicKind, PageGraphic, PdfContent, PdfPage, TextRun};

/// Most rules leave a page alone that has more texts than this, so just under it they have the most to do.
pub const TEXTS_THAT_RULES_COMPARE: usize = 2_950;

// ---- numbers that look random and are the same on every run ----

pub struct Random(u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }

    pub fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.below(10_000) as f32 / 10_000.0)
    }

    pub fn one_in(&mut self, count: usize) -> bool {
        self.below(count) == 0
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

// ---- pages ----

pub const BODY: &str = "TimesNewRomanPSMT";
pub const FONTS: [&str; 5] = [BODY, "TimesNewRomanPS-BoldMT", "ArialMT", "Arial-BoldMT", "CourierNewPSMT"];
pub const GLYPH_WIDTH: f32 = 0.45;
/// How high the box of a letter is, in sizes: as usual, flat, or as a font can claim it.
pub const USUAL_HEIGHT: f32 = 0.9;
pub const PAGE_HEIGHT: f32 = 100_000.0;
pub const GLYPH_HEIGHTS: [f32; 4] = [USUAL_HEIGHT, 0.0, 40.0, PAGE_HEIGHT];

/// No other text has it, so a word is found also where it ran into the text beside it.
pub const WORD_START: char = 'q';
pub const WORD_LENGTH: usize = 13;

pub struct Sheets {
    pub content: PdfContent,
    pub random: Random,
    words: usize,
    /// Where the next layout goes: under what is there.
    pub y: f32,
}

impl Sheets {
    pub fn new(seed: u64) -> Self {
        let mut sheets = Self { content: PdfContent::default(), random: Random(seed), words: 0, y: 0.0 };
        sheets.page();
        sheets
    }

    pub fn page(&mut self) {
        let index = u32::try_from(self.content.pages.len()).unwrap() + 1;
        self.content.pages.push(PdfPage { index, width: 612.0, height: 792.0, quarter_turns: 0, label: None });
        self.y = 0.0;
    }

    pub fn page_index(&self) -> u32 {
        self.content.pages.last().unwrap().index
    }

    /// `count` words that no other text of the document has.
    pub fn new_words(&mut self, count: usize) -> String {
        const SYLLABLES: [&str; 10] = ["ba", "ke", "li", "mo", "nu", "ra", "se", "ti", "vo", "zu"];
        let word = |number: usize| WORD_START.to_string() + &(0..6).rev().map(|digit| SYLLABLES[number / 10_usize.pow(digit) % 10]).collect::<String>();
        let words = (self.words..self.words + count).map(word).collect::<Vec<_>>().join(" ");
        self.words += count;
        words
    }

    /// A sentence, sometimes without its capital or its full stop.
    pub fn sentence(&mut self, count: usize) -> String {
        let words = self.new_words(count);
        let start = if self.random.one_in(3) { words[..1].to_string() } else { words[..1].to_uppercase() };
        let end = if self.random.one_in(3) { "" } else { "." };
        format!("{start}{}{end}", &words[1..])
    }

    pub fn set(&mut self, left: f32, baseline: f32, size: f32, font: &str, text: &str) {
        self.set_high(left, baseline, size, font, text, USUAL_HEIGHT);
    }

    pub fn set_high(&mut self, left: f32, baseline: f32, size: f32, font: &str, text: &str, height: f32) {
        let right = left + text.chars().count() as f32 * size * GLYPH_WIDTH;
        let bbox = BoundingBox { left, bottom: baseline - size * height * 0.3, right, top: baseline + size * height * 0.7 };
        let pdf_page = self.page_index();
        let font_name = font.to_string();
        self.content.runs.push(TextRun { pdf_page, text: text.into(), font_name, font_size: size, bbox, baseline, line_end_hyphen: false, slanted: false });
    }

    pub fn shape(&mut self, kind: GraphicKind, left: f32, bottom: f32, width: f32, height: f32) {
        let pdf_page = self.page_index();
        self.content.graphics.push(PageGraphic { pdf_page, kind, bbox: BoundingBox { left, bottom, right: left + width, top: bottom + height } });
    }

    /// Room for `height` points of a layout; its lowest place.
    pub fn room(&mut self, height: f32) -> f32 {
        self.y -= height;
        self.y
    }

    pub fn paragraph(&mut self, left: f32, lines: usize, words: usize) {
        for _ in 0..lines {
            let (baseline, text) = (self.room(12.0), self.sentence(words));
            self.set(left, baseline, 10.0, BODY, &text);
        }
    }

    /// Replaces about one in `every` numbers by one that no page has.
    pub fn twist(&mut self, every: usize) {
        const ODD: [f32; 12] = [f32::NAN, -f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 3e38, -3e38, 1e15, -1e15, 1e-38, 0.0, -0.0, -12.0];
        let random = &mut self.random;
        let mut twist = |value: &mut f32| {
            if random.one_in(every) {
                *value = random.pick(&ODD);
            }
        };
        for run in &mut self.content.runs {
            let BoundingBox { left, bottom, right, top } = &mut run.bbox;
            [left, bottom, right, top, &mut run.baseline, &mut run.font_size].into_iter().for_each(&mut twist);
        }
        for graphic in &mut self.content.graphics {
            let BoundingBox { left, bottom, right, top } = &mut graphic.bbox;
            [left, bottom, right, top].into_iter().for_each(&mut twist);
        }
        for page in &mut self.content.pages {
            [&mut page.width, &mut page.height].into_iter().for_each(&mut twist);
        }
    }
}

// ---- layouts that the rules look for ----

/// Each adds about so many texts to the page.
pub type Layout = fn(&mut Sheets, usize);

pub const LAYOUTS: [(&str, Layout); 45] = [
    ("blocks that a paragraph wraps around", wrapped_blocks),
    ("drawn tables with captions that a paragraph wraps around", wrapped_tables),
    ("facts in the type of the text that a paragraph wraps around", wrapped_facts),
    ("justified lines, each word a text, that wrap around a block", wrapped_words),
    ("pictures with a text of their own that a paragraph wraps around", wrapped_pictures),
    ("a few pictures beside a long text", pictures_beside_text),
    ("photos in the margin of a long text", photos_in_the_margin),
    ("blocks on both sides of the same lines", blocks_on_both_sides),
    ("one long block beside a long text", long_block_beside_text),
    ("labels far apart beside a long text", labels_beside_text),
    ("terms with their text", |sheets, texts| terms(sheets, texts, USUAL_HEIGHT)),
    ("terms in letters as high as the page", |sheets, texts| terms(sheets, texts, PAGE_HEIGHT)),
    ("terms with their text and remarks beside it", terms_with_remarks),
    ("questions with points at the right", questions_with_points),
    ("blocks inside the sentences of a text", blocks_inside_sentences),
    ("captions in the type of the text, each with a line under it", captions_like_text),
    ("columns of cells", cells),
    ("cells down a slope", sloping_cells),
    ("cells down a stair", stair_of_cells),
    ("rows of cells, some with a name over both columns", rows_with_long_names),
    ("small tables between lines set like their rows", tables_between_lines),
    ("a grid of cells", grid),
    ("rows between rules", ruled_rows),
    ("boxes in boxes", nested_boxes),
    ("cards side by side", cards),
    ("boxes over each other", crossing_boxes),
    ("dates and their entries", |sheets, texts| timeline(sheets, texts, USUAL_HEIGHT)),
    ("dates and entries in letters as high as the page", |sheets, texts| timeline(sheets, texts, PAGE_HEIGHT)),
    ("outlines with a word in each", outlines),
    ("boxes joined by arrows", joined_boxes),
    ("captions over labels and drawings", captions),
    ("signs beside a long text", signs),
    ("drawings and signs that repeat on each page", drawings_that_repeat),
    ("one small picture as high as the text, again and again", tall_pictures),
    ("notes under a rule", notes),
    ("notes with letters and lists like them", lettered_notes),
    ("notes with raised letters", notes_with_raised_letters),
    ("items with drawn bullets", drawn_bullets),
    ("bars of a chart and flat pictures", bars_and_strips),
    ("clouds of dots with captions", clouds_of_dots),
    ("columns of text", text_columns),
    ("commands and code", code),
    ("a type of its own for each text", many_types),
    ("a crowd of letters", letters),
    ("anything anywhere", anything),
];

pub fn wrapped_blocks(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 7 {
        sheets.paragraph(54.0, 1, 12);
        let side = if sheets.random.one_in(2) { 0.0 } else { 150.0 };
        let top = sheets.y;
        for _ in 0..3 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(4));
            sheets.set(54.0 + side, baseline, 10.0, BODY, &text);
        }
        for row in 0..2 {
            let text = sheets.new_words(2);
            sheets.set(if side > 0.0 { 54.0 } else { 330.0 }, top - 14.0 - row as f32 * 11.0, 8.0, FONTS[2], &text);
        }
        sheets.paragraph(54.0, 1, 12);
    }
}

pub fn wrapped_tables(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 10 {
        sheets.paragraph(54.0, 1, 12);
        let (side, table) = if sheets.random.one_in(2) { (0.0, 330.0) } else { (150.0, 54.0) };
        let top = sheets.y;
        for _ in 0..4 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(4));
            sheets.set(54.0 + side, baseline, 10.0, BODY, &text);
        }
        let caption = sheets.new_words(1);
        sheets.set(table, top - 11.0, 8.0, FONTS[3], &format!("Table 1.{} {caption}", sheets.words % 90));
        for row in 0..2 {
            let bottom = top - 28.0 - row as f32 * 14.0;
            for column in 0..2 {
                let text = sheets.new_words(1);
                sheets.shape(GraphicKind::Straight, table + column as f32 * 70.0, bottom - 3.0, 70.0, 14.0);
                sheets.set(table + 4.0 + column as f32 * 70.0, bottom, 8.0, FONTS[2], &text);
            }
        }
        sheets.paragraph(54.0, 1, 12);
    }
}

pub fn wrapped_facts(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 11 {
        sheets.paragraph(54.0, 1, 12);
        for row in 0..3 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(4));
            sheets.set(54.0, baseline, 10.0, BODY, &text);
            for column in 0..if row == 0 { 1 } else { 2 } {
                let text = sheets.new_words(1);
                sheets.set(330.0 + column as f32 * 80.0, baseline, 10.0, FONTS[usize::from(row == 0)], &text);
            }
        }
        sheets.paragraph(54.0, 1, 12);
    }
}

/// The spaces of the lines beside the block are as wide as those between cells.
pub fn wrapped_words(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 14 {
        sheets.paragraph(54.0, 1, 12);
        for row in 0..3 {
            let baseline = sheets.room(12.0);
            for word in 0..3 {
                let text = sheets.new_words(1);
                sheets.set(54.0 + word as f32 * 80.0, baseline, 10.0, BODY, &text);
            }
            if row < 2 {
                let text = sheets.new_words(1);
                sheets.set(330.0, baseline, 8.0, FONTS[2], &text);
            }
        }
        sheets.paragraph(54.0, 1, 12);
    }
}

/// More of them than a page of text has pictures.
pub fn wrapped_pictures(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 8 {
        sheets.paragraph(54.0, 1, 12);
        let (side, picture) = if sheets.random.one_in(2) { (0.0, 330.0) } else { (150.0, 54.0) };
        let top = sheets.y;
        for _ in 0..5 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(4));
            sheets.set(54.0 + side, baseline, 10.0, BODY, &text);
        }
        let (caption, is_over) = (sheets.new_words(2), sheets.random.one_in(2));
        sheets.set(picture, if is_over { top - 10.0 } else { top - 56.0 }, 8.0, FONTS[3], &caption);
        sheets.shape(GraphicKind::Image { fingerprint: 3 }, picture, top - if is_over { 54.0 } else { 46.0 }, 110.0, 40.0);
        sheets.paragraph(54.0, 1, 12);
    }
}

/// Each picture is looked at beside all lines of the page that no other line parts from it.
pub fn pictures_beside_text(sheets: &mut Sheets, texts: usize) {
    let lines = texts / 55;
    for _ in 0..50 {
        let top = sheets.y;
        for _ in 0..lines {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(5));
            sheets.set(180.0, baseline, 10.0, BODY, &text);
        }
        for (side, left) in [(54.0, 54.0), (400.0, 404.0)] {
            sheets.shape(GraphicKind::Image { fingerprint: 3 }, side, top - 60.0, 100.0, 40.0);
            let text = sheets.new_words(1);
            sheets.set(left, top - 70.0, 8.0, FONTS[2], &text);
        }
    }
}

/// No line of the text runs into the margin, and some photos stand close under each other.
pub fn photos_in_the_margin(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 7 {
        let top = sheets.y;
        for _ in 0..5 + index % 3 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(5));
            sheets.set(54.0, baseline, 10.0, BODY, &text);
        }
        sheets.shape(GraphicKind::Image { fingerprint: index as u64 }, 390.0, top - 50.0, 100.0, 45.0);
        let text = sheets.new_words(1);
        sheets.set(390.0, top - 60.0, 8.0, FONTS[2], &text);
    }
}

/// Rows left and right of each line, in some places between the heights of the lines.
pub fn blocks_on_both_sides(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 17 {
        sheets.paragraph(54.0, 1, 12);
        let (top, pitch) = (sheets.y, if index % 2 == 0 { 12.0 } else { 9.5 });
        for _ in 0..5 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(4));
            sheets.set(160.0, baseline, 10.0, BODY, &text);
        }
        for row in 0..5 {
            for (left, words) in [(54.0, 1), (400.0, 1)] {
                let text = sheets.new_words(words);
                sheets.set(left, top - 12.0 - row as f32 * pitch, 8.0, FONTS[2], &text);
            }
        }
        sheets.paragraph(54.0, 1, 12);
    }
}

/// No line of the text ever crosses the white space between the two.
pub fn long_block_beside_text(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 3 {
        let (baseline, text) = (sheets.room(12.0), sheets.new_words(5));
        sheets.set(54.0, baseline, 10.0, BODY, &text);
        for column in 0..2 {
            let text = sheets.new_words(1);
            sheets.set(360.0 + column as f32 * 80.0, baseline, 8.0, FONTS[2], &text);
        }
    }
}

/// Every label is a block of its own.
pub fn labels_beside_text(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 5 {
        for row in 0..4 {
            let (baseline, text) = (sheets.room(12.0), sheets.new_words(5));
            sheets.set(54.0, baseline, 10.0, BODY, &text);
            if row == 0 {
                let (label, shift) = (sheets.new_words(1), sheets.random.within(0.0, 40.0));
                sheets.set(360.0 + shift, baseline, 8.0, FONTS[2], &label);
            }
        }
    }
}

pub fn terms(sheets: &mut Sheets, texts: usize, high: f32) {
    let font = sheets.random.pick(&FONTS);
    for _ in 0..texts / 3 {
        let baseline = sheets.room(30.0);
        let term = sheets.new_words(1);
        sheets.set_high(54.0, baseline, 10.0, font, &term, high);
        let (first, second) = (sheets.new_words(7), sheets.new_words(5));
        sheets.set(180.0, baseline, 10.0, BODY, &format!("The {first}"));
        sheets.set(180.0, baseline - 12.0, 10.0, BODY, &format!("{second}."));
    }
}

pub fn terms_with_remarks(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 4 {
        let baseline = sheets.room(30.0);
        sheets.set(54.0, baseline, 10.0, FONTS[1], &(1000 + index).to_string());
        let (first, second, remark) = (sheets.new_words(4), sheets.new_words(3), sheets.new_words(1));
        sheets.set(120.0, baseline, 10.0, BODY, &format!("The {first}"));
        sheets.set(120.0, baseline - 12.0, 10.0, BODY, &format!("{second}."));
        sheets.set(440.0, baseline, 8.0, FONTS[2], &remark);
    }
}

pub fn questions_with_points(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 4 {
        let baseline = sheets.room(30.0);
        sheets.set(54.0, baseline, 10.0, FONTS[1], &(index % 200 + 1).to_string());
        let (first, second) = (sheets.new_words(4), sheets.new_words(3));
        sheets.set(80.0, baseline, 10.0, BODY, &format!("The {first}"));
        sheets.set(80.0, baseline - 12.0, 10.0, BODY, &format!("{second}?"));
        sheets.set(500.0, baseline - 12.0, 10.0, FONTS[1], "[4]");
    }
}

/// Pictures, captions, listings and text in another type between two lines of one sentence.
pub fn blocks_inside_sentences(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 8 {
        for (size, font, start) in [(10.0, BODY, ""), (8.0, FONTS[2], "Table 7 "), (8.0, FONTS[4], ""), (8.0, FONTS[2], ""), (8.0, FONTS[2], "Figure 3 ")] {
            let bottom = sheets.room(26.0);
            sheets.shape(GraphicKind::Image { fingerprint: 4 }, 54.0, bottom + 10.0, 60.0, 14.0);
            let text = sheets.new_words(if size > 9.0 { 7 } else { 3 });
            sheets.set(54.0, bottom, size, font, &format!("{start}{text}"));
        }
        let bottom = sheets.room(80.0);
        (0..3).for_each(|part| sheets.shape(GraphicKind::Image { fingerprint: part }, 54.0, bottom + 10.0 + part as f32 * 20.0, 60.0, 14.0));
    }
}

/// A line under such a caption can be one more of it or a paragraph, so what stands between two paragraphs seems to go on for ever.
pub fn captions_like_text(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 2 {
        let (baseline, name, text) = (sheets.room(40.0), sheets.new_words(2), sheets.sentence(6));
        sheets.set(54.0, baseline + 12.0, 10.0, BODY, &format!("Figure {}: {name}", 1 + index % 900));
        sheets.set(54.0, baseline, 10.0, BODY, &text);
    }
}

pub fn cells(sheets: &mut Sheets, texts: usize) {
    let columns = sheets.random.pick(&[2, 3, 8, 60]);
    for _ in 0..texts / columns {
        let baseline = sheets.room(14.0);
        for column in 0..columns {
            let text = sheets.new_words(1);
            sheets.set(54.0 + column as f32 * 90.0, baseline, 9.0, FONTS[2], &text);
        }
    }
}

pub fn sloping_cells(sheets: &mut Sheets, texts: usize) {
    for row in 0..texts / 2 {
        let (baseline, name, value) = (sheets.room(14.0), sheets.new_words(1), sheets.new_words(1));
        sheets.set(54.0, baseline, 9.0, FONTS[2], &name);
        sheets.set(154.0 + row as f32 * 90.0, baseline, 9.0, FONTS[2], &value);
    }
}

/// Each row has a name and two cells, one column further right than those of the row above.
pub fn stair_of_cells(sheets: &mut Sheets, texts: usize) {
    for row in 0..texts / 3 {
        let baseline = sheets.room(14.0);
        for left in [54.0, 164.0 + row as f32 * 110.0, 274.0 + row as f32 * 110.0] {
            let text = sheets.new_words(1);
            sheets.set(left, baseline, 9.0, FONTS[2], &text);
        }
    }
}

pub fn rows_with_long_names(sheets: &mut Sheets, texts: usize) {
    for row in 0..texts / 2 {
        let baseline = sheets.room(12.0);
        if row % 9 == 0 {
            let text = sheets.new_words(3);
            sheets.set(54.0, baseline, 9.0, BODY, &text);
            continue;
        }
        for column in 0..2 {
            let text = sheets.new_words(1);
            sheets.set(54.0 + column as f32 * 110.0, baseline, 9.0, BODY, &text);
        }
    }
}

pub fn tables_between_lines(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 20 {
        for row in 0..15 {
            let baseline = sheets.room(12.0);
            for column in 0..if row < 5 { 2 } else { 1 } {
                let text = sheets.new_words(1);
                sheets.set(54.0 + column as f32 * 110.0, baseline, 9.0, BODY, &text);
            }
        }
    }
}

pub fn grid(sheets: &mut Sheets, texts: usize) {
    let columns = sheets.random.pick(&[2, 5, 30]);
    let rows = (texts / columns).min(1_400);
    let top = sheets.y;
    for _ in 0..rows {
        let bottom = sheets.room(16.0);
        sheets.shape(GraphicKind::Straight, 50.0, bottom, columns as f32 * 80.0, 0.5);
        for column in 0..columns {
            let text = sheets.new_words(1);
            sheets.set(54.0 + column as f32 * 80.0, bottom + 4.0, 9.0, BODY, &text);
        }
    }
    for column in 0..=columns {
        sheets.shape(GraphicKind::Straight, 50.0 + column as f32 * 80.0, sheets.y, 0.5, top - sheets.y);
    }
}

pub fn ruled_rows(sheets: &mut Sheets, texts: usize) {
    for row in 0..texts / 3 {
        let bottom = sheets.room(16.0);
        if row % 3 == 0 {
            sheets.shape(GraphicKind::Straight, 50.0, bottom - 3.0, 400.0, 0.5);
        }
        for column in 0..3 {
            let text = sheets.new_words(1 + column);
            sheets.set(54.0 + column as f32 * 120.0, bottom, 9.0, BODY, &text);
        }
    }
}

pub fn nested_boxes(sheets: &mut Sheets, texts: usize) {
    let boxes = 550;
    let bottom = sheets.room(boxes as f32 * 6.0);
    for index in 0..boxes {
        let grown = index as f32 * 3.0;
        sheets.shape(GraphicKind::Straight, 2_000.0 - grown, bottom + boxes as f32 * 3.0 - grown, 300.0 + grown * 2.0, 20.0 + grown * 2.0);
    }
    for index in 0..texts {
        let (text, column) = (sheets.new_words(1), index % 40);
        sheets.set(2_002.0 - 40.0 * column as f32, bottom + (index / 40) as f32 * 9.0, 6.0, BODY, &text);
    }
}

pub fn cards(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 9 {
        let bottom = sheets.room(80.0);
        for card in 0..3 {
            let left = 40.0 + card as f32 * 180.0;
            sheets.shape(GraphicKind::Shape, left, bottom, 170.0, 70.0);
            for row in 0..3 {
                let words = 1 + sheets.random.below(6);
                let text = sheets.sentence(words);
                sheets.set(left + 6.0, bottom + 50.0 - row as f32 * 14.0, 9.0, FONTS[row % 2], &text);
            }
        }
    }
}

/// Every box reaches over the middle, where some of the text is.
pub fn crossing_boxes(sheets: &mut Sheets, texts: usize) {
    let bottom = sheets.room(900.0);
    for _ in 0..590 {
        let (left, low) = (sheets.random.within(0.0, 280.0), sheets.random.within(0.0, 400.0));
        let (width, height) = (320.0 - left + sheets.random.within(0.0, 280.0), 460.0 - low + sheets.random.within(0.0, 400.0));
        sheets.shape(GraphicKind::Straight, left, bottom + low, width, height);
    }
    for _ in 0..texts {
        let (left, up, words) = (sheets.random.within(0.0, 560.0), sheets.random.within(0.0, 880.0), 1 + sheets.random.below(5));
        let text = sheets.new_words(words);
        sheets.set(left, bottom + up, 4.0, BODY, &text);
    }
}

pub fn timeline(sheets: &mut Sheets, texts: usize, high: f32) {
    for index in 0..texts / 3 {
        let bottom = sheets.room(45.0);
        sheets.shape(GraphicKind::Shape, 279.0, bottom, 32.0, 13.5);
        sheets.set(285.0, bottom + 3.5, 9.0, BODY, &(1_000 + index % 1_000).to_string());
        let left = if index % 2 == 0 { 60.0 } else { 322.0 };
        let (first, second) = (sheets.new_words(4), sheets.new_words(3));
        sheets.set_high(left, bottom - 9.0, 10.0, BODY, &first, high);
        sheets.set(left + 20.0, bottom - 22.0, 10.0, BODY, &second);
    }
}

pub fn outlines(sheets: &mut Sheets, texts: usize) {
    for index in 0..1_480 {
        if index % 37 == 0 {
            sheets.room(60.0);
        }
        let left = 20.0 + (index % 37) as f32 * 60.0;
        sheets.shape(GraphicKind::Shape, left, sheets.y, 30.0, 30.0);
        if index < texts {
            let text = sheets.new_words(1);
            sheets.set(left + 6.0, sheets.y + 8.0, 4.0, FONTS[2], &text);
        }
    }
    letters(sheets, texts.saturating_sub(1_480));
}

pub fn joined_boxes(sheets: &mut Sheets, texts: usize) {
    for _ in 0..texts / 2 {
        let bottom = sheets.room(60.0);
        for left in [60.0, 200.0] {
            sheets.shape(GraphicKind::Straight, left, bottom, 90.0, 30.0);
            let text = sheets.new_words(1);
            sheets.set(left + 8.0, bottom + 12.0, 8.0, FONTS[2], &text);
        }
        sheets.shape(GraphicKind::Shape, 152.0, bottom + 10.0, 46.0, 8.0);
        sheets.shape(GraphicKind::Straight, 100.0, bottom - 28.0, 0.5, 26.0);
    }
}

pub fn captions(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 5 {
        let baseline = sheets.room(90.0);
        let (kind, text) = (if index % 3 == 0 { "Table" } else { "Figure" }, sheets.new_words(3));
        sheets.set(60.0, baseline + 70.0, 8.0, FONTS[2], &format!("{kind} {}.{} {text}", 1 + index / 50, 1 + index % 50));
        sheets.shape(GraphicKind::Shape, 80.0, baseline, 120.0, 55.0);
        for label in 0..4 {
            let text = sheets.new_words(1);
            sheets.set(70.0 + label as f32 * 40.0, baseline + 4.0 + label as f32 * 12.0, 6.0, FONTS[2], &text);
        }
    }
}

pub fn signs(sheets: &mut Sheets, texts: usize) {
    let bottom = sheets.room(60.0);
    for index in 0..500 {
        sheets.shape(GraphicKind::Shape, 100.0 + index as f32 * 0.004, bottom + index as f32 * 0.004, 36.0, 36.0);
    }
    for index in 0..texts.min(50) {
        sheets.set(105.0 + (index % 5) as f32 * 6.0, bottom + 2.0 + index as f32 * 0.65, 10.0, BODY, "i");
    }
    let digits = "7".repeat(195_000);
    sheets.set(140.0, bottom + 6.0, 10.0, BODY, &digits);
    letters(sheets, texts.saturating_sub(51));
}

/// Charts with the same frame and axes at the same places of each page, some with a caption, and the same small picture or drawing in
/// the text, beside it and in a box with it.
pub fn drawings_that_repeat(sheets: &mut Sheets, texts: usize) {
    const EMBLEM: GraphicKind = GraphicKind::Image { fingerprint: 77 };
    for index in 0..texts / 8 {
        sheets.paragraph(60.0, 2, 8);
        let bottom = sheets.room(110.0);
        sheets.shape(GraphicKind::Straight, 60.0, bottom, 200.0, 90.0);
        (0..4).for_each(|line| sheets.shape(GraphicKind::Straight, 60.0, bottom + 10.0 + line as f32 * 20.0, 200.0, 0.5));
        for bar in 0..5 {
            let height = sheets.random.within(5.0, 80.0);
            sheets.shape(if bar == 0 { GraphicKind::Shape } else { GraphicKind::Straight }, 70.0 + bar as f32 * 30.0, bottom, 18.0, height);
        }
        let (label, caption) = (sheets.new_words(1), sheets.new_words(2));
        sheets.set(270.0, bottom + 40.0, 7.0, FONTS[2], &label);
        sheets.set(60.0, bottom - 12.0, 9.0, FONTS[2], &format!("{} {}.{} {caption}", ["Figure", "Diagram"][index % 2], 1 + index / 50, 1 + index % 50));
        let bottom = sheets.room(60.0);
        match index % 3 {
            0 => sheets.shape(EMBLEM, 200.0, bottom, 40.0, 40.0),
            1 => sheets.shape(EMBLEM, 60.0, bottom, 40.0, 40.0),
            _ => (0..6).for_each(|piece| sheets.shape(GraphicKind::Shape, 60.0 + piece as f32 * 5.0, bottom, 12.0, 30.0)),
        }
        if index % 3 > 0 {
            let words = sheets.new_words(4);
            sheets.set(110.0, bottom + 15.0, 10.0, BODY, &words);
        }
    }
}

/// Every line of the page stands at the height of every picture.
pub fn tall_pictures(sheets: &mut Sheets, texts: usize) {
    const PICTURES: usize = 200;
    const LINE: f32 = 12.0;
    let height = texts as f32 * LINE;
    let page = sheets.content.pages.last_mut().unwrap();
    page.height = page.height.max(height * 1.4);
    sheets.y = page.height * 0.85;
    for index in 0..PICTURES {
        sheets.shape(GraphicKind::Image { fingerprint: 78 }, 60.0 + index as f32 * 0.01, sheets.y - height, 100.0, height);
    }
    for index in 0..texts {
        let (baseline, words) = (sheets.room(LINE), sheets.new_words(2));
        let text = if index % 9 == 0 { format!("Figure {}: {words}", 1 + index % 90) } else { words };
        sheets.set(80.0, baseline, 7.0, FONTS[index % 5], &text);
    }
}

pub fn notes(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 6 {
        let baseline = sheets.y - 12.0;
        sheets.paragraph(54.0, 2, 10);
        sheets.set(300.0, baseline + 3.0, 6.0, BODY, &(1 + index % 400).to_string());
    }
    for _ in 0..180 {
        let bottom = sheets.room(3.0);
        sheets.shape(GraphicKind::Straight, 54.0, bottom, 120.0, 0.5);
    }
    for index in 0..texts / 2 {
        let (baseline, text) = (sheets.room(10.0), sheets.sentence(8));
        sheets.set(54.0, baseline, 8.0, BODY, &format!("{} {text}", 1 + index % 400));
    }
}

/// Some answer a mark of the text, and some are lists.
pub fn lettered_notes(sheets: &mut Sheets, texts: usize) {
    const LETTERS: [&str; 6] = ["a", "b", "c", "i", "ii", "7"];
    for index in 0..texts / 6 {
        let baseline = sheets.y - 12.0;
        sheets.paragraph(54.0, 2, 10);
        sheets.set(300.0, baseline + 3.0, 6.0, BODY, LETTERS[index % LETTERS.len()]);
    }
    for index in 0..texts / 2 {
        let (baseline, text) = (sheets.room(10.0), sheets.sentence(8));
        let letter = LETTERS[index % LETTERS.len()];
        let start = if index % 5 == 0 { format!("({letter})") } else { format!("{letter}{}", if index % 2 == 0 { ")" } else { "." }) };
        sheets.set(54.0, baseline, 8.0, BODY, &format!("{start} {text}"));
    }
}

/// The letter in front of each note is raised too, and only some stand in the text.
pub fn notes_with_raised_letters(sheets: &mut Sheets, texts: usize) {
    const LETTERS: [&str; 6] = ["a", "b", "c", "i", "ii", "x"];
    for index in 0..texts / 6 {
        let baseline = sheets.y - 12.0;
        sheets.paragraph(54.0, 2, 10);
        sheets.set(300.0, baseline + 3.0, 6.0, BODY, LETTERS[index % 4]);
    }
    for index in 0..texts / 4 {
        let (baseline, text) = (sheets.room(10.0), sheets.sentence(8));
        sheets.set(54.0, baseline + 3.0, 5.0, BODY, LETTERS[index % LETTERS.len()]);
        sheets.set(60.0, baseline, 8.0, BODY, &text);
    }
}

pub fn drawn_bullets(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts {
        let (baseline, text) = (sheets.room(14.0), sheets.sentence(6));
        if index < 990 {
            sheets.shape(GraphicKind::Shape, 60.0, baseline + 2.0, 4.0, 4.0);
        }
        sheets.set(72.0, baseline, 10.0, BODY, &text);
    }
}

pub fn bars_and_strips(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts / 2 {
        if index % 8 == 0 {
            sheets.room(70.0);
        }
        let left = 60.0 + (index % 8) as f32 * 36.0;
        let height = sheets.random.within(8.0, 50.0);
        sheets.shape(GraphicKind::Straight, left, sheets.y, 18.0, height);
        if index % 4 == 0 {
            sheets.shape(GraphicKind::Image { fingerprint: index as u64 % 90 }, 360.0, sheets.y + (index % 8) as f32 * 8.0, 120.0, 7.0);
        }
        for row in [-10.0, height + 4.0] {
            let text = sheets.new_words(1);
            sheets.set(left, sheets.y + row, 6.0, FONTS[2], &text);
        }
    }
}

/// More drawings than a page gives one by one.
pub fn clouds_of_dots(sheets: &mut Sheets, texts: usize) {
    const DOTS: usize = 9_000;
    let clouds = (texts / 40).clamp(1, 60);
    for cloud in 0..clouds {
        let bottom = sheets.room(150.0);
        for _ in 0..DOTS / clouds {
            let (left, up) = (sheets.random.within(60.0, 500.0), sheets.random.within(0.0, 120.0));
            let kind = if cloud % 2 == 0 { GraphicKind::Straight } else { GraphicKind::Shape };
            sheets.shape(kind, left, bottom + up, 2.0, 2.0);
        }
        let text = sheets.new_words(3);
        sheets.set(60.0, bottom - 12.0, 8.0, FONTS[3], &format!("Figure 1.{} {text}", 1 + cloud));
        sheets.paragraph(54.0, 2, 10);
    }
    letters(sheets, texts.saturating_sub(clouds * 3));
}

pub fn text_columns(sheets: &mut Sheets, texts: usize) {
    let columns = sheets.random.pick(&[2, 3, 5]);
    let rows = texts / columns;
    let bottom = sheets.room(rows as f32 * 12.0);
    for column in 0..columns {
        for row in 0..rows {
            let text = sheets.sentence(6);
            sheets.set(40.0 + column as f32 * 330.0, bottom + (rows - row) as f32 * 12.0, 10.0, BODY, &text);
        }
    }
}

pub fn code(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts {
        let (baseline, words) = (sheets.room(12.0), 1 + sheets.random.below(7));
        let text = sheets.new_words(words);
        let indent = sheets.random.below(9) as f32 * 6.0;
        let (font, start) = if index % 7 == 0 { (BODY, "") } else { (FONTS[4], sheets.random.pick(&["$ ", "> ", "", "", "    "])) };
        sheets.set(54.0 + indent, baseline, 10.0, font, &format!("{start}{text}"));
    }
}

/// All on a few long rows: each row has thousands of texts, and no two of them share their type or its size.
pub fn many_types(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts {
        if index % 2_000 == 0 {
            sheets.room(20.0);
        }
        let (baseline, text) = (sheets.y, sheets.new_words(1));
        let size = 8.0 + (index % 2_000) as f32 * 0.001;
        sheets.set(40.0 + (index % 2_000) as f32 * 60.0, baseline, size, &format!("Font{index}-Bold"), &text);
    }
}

pub fn letters(sheets: &mut Sheets, texts: usize) {
    for index in 0..texts {
        if index % 250 == 0 {
            sheets.room(1.5);
        }
        let baseline = sheets.y;
        sheets.set(10.0 + (index % 250) as f32 * 2.2, baseline, 1.0, BODY, "k");
    }
}

pub fn anything(sheets: &mut Sheets, texts: usize) {
    let height = texts as f32 / 2.0;
    let bottom = sheets.room(height);
    for index in 0..texts {
        let (left, up) = (sheets.random.within(0.0, 560.0), sheets.random.within(0.0, height));
        let (size, font) = (sheets.random.within(1.0, 24.0), sheets.random.pick(&FONTS));
        let words = 1 + sheets.random.below(8);
        let (text, high) = (sheets.sentence(words), if sheets.random.one_in(20) { sheets.random.pick(&GLYPH_HEIGHTS) } else { USUAL_HEIGHT });
        sheets.set_high(left, bottom + up, size, font, &text, high);
        if index % 2 == 0 && index < 3_900 {
            let kind = sheets.random.pick(&[GraphicKind::Straight, GraphicKind::Shape, GraphicKind::Image { fingerprint: index as u64 % 300 }]);
            let (left, up) = (sheets.random.within(0.0, 560.0), sheets.random.within(0.0, height));
            let (wide, tall) = (sheets.random.pick(&[0.5, 6.0, 40.0, 300.0]), sheets.random.pick(&[0.5, 6.0, 40.0, 300.0]));
            sheets.shape(kind, left, bottom + up, wide, tall);
        }
    }
}

// ---- what a document costs ----

/// The file that says how long this thread has worked.
pub fn this_thread() -> PathBuf {
    std::fs::canonicalize("/proc/thread-self").unwrap_or_default()
}

/// How long the thread has worked; only Linux tells.
pub fn work_of(thread: &Path) -> Duration {
    let times = std::fs::read_to_string(thread.join("schedstat")).unwrap_or_default();
    times.split_whitespace().next().and_then(|nanos| nanos.parse().ok()).map(Duration::from_nanos).unwrap_or_default()
}

/// What this program holds; only Linux tells.
pub fn memory_mb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    line.and_then(|line| line.split_whitespace().next()).and_then(|kilobytes| kilobytes.parse::<u64>().ok()).unwrap_or_default() / 1024
}
