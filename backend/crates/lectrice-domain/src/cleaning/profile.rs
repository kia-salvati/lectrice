//! Rule 1: the document profile. Every size rule compares to the body size of this document,
//! because PDF font sizes are only meaningful inside one document.

use std::collections::{HashMap, HashSet};

use super::fonts::FontStyle;
use super::lines::{Line, Piece};
use super::page::Page;

/// Sizes and pitches are bucketed to this precision before counting.
/// Text outside tables decides the body when it holds at least this share of the characters, in lines of running text (at
/// least this long on average; headings are shorter).
const MIN_TEXT_SHARE: f32 = 0.2;
const MIN_PROSE_LINE_CHARS: usize = 40;
const BUCKET: f32 = 10.0;
const SAME_SIZE_TOLERANCE_RATIO: f32 = 0.02;
const MIN_PITCH_RATIO: f32 = 0.9;
const MAX_PITCH_RATIO: f32 = 2.5;
const DEFAULT_PITCH_RATIO: f32 = 1.2;
const DEFAULT_BODY_SIZE: f32 = 10.0;
/// A page with fewer lines isn't full.
const MIN_LINES_OF_FULL_PAGE: usize = 10;
/// When a code font is the most common one, prose in another font with at least this share of the text is the body. In an
/// all-Courier book the few lines in another font are not.
const MIN_PROSE_SHARE: f32 = 0.3;
/// A monospace style is inline code when more than this share of its chars sits on lines that also hold prose.
const MIN_INLINE_CODE_SHARE: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub body_size: f32,
    pub body_font: String,
    pub body_style: FontStyle,
    /// Body baseline-to-baseline distance divided by the body size.
    pub pitch_ratio: f32,
    /// The baseline of the last line on most pages that are full of text. No page is full without one: infinitely low.
    pub page_end: f32,
    /// Monospace styles (family, bucketed size) used mostly inside prose lines (book E `kubectl` at 0.9× body).
    pub inline_code_styles: HashSet<(String, i32)>,
}

impl Profile {
    /// Measured on the content lines of the kept pages (a dense table of contents would skew it).
    pub fn from_pages(pages: &[&Page]) -> Self {
        // Rows of dots to write on can hold more signs than the questions over them.
        let lines = || pages.iter().flat_map(|page| page.content_lines()).filter(|line| line.text.contains(char::is_alphanumeric));
        // A long table can hold more words than the text around it; its rows say nothing about the body. Where little else is
        // there (an answer key: headings and tables), the rows are all there is to go by.
        let text = || lines().filter(|line| !line.is_grid_row);
        let chars = |lines: &mut dyn Iterator<Item = &Line>| lines.map(Line::char_count).sum::<usize>();
        let text_chars = chars(&mut text());
        let is_prose = text_chars >= text().count() * MIN_PROSE_LINE_CHARS;
        let has_text = is_prose && text_chars as f32 >= chars(&mut lines()) as f32 * MIN_TEXT_SHARE;
        let found = if has_text { body_size_and_font(text) } else { body_size_and_font(lines) };
        let (body_size, body_font) = found.unwrap_or_else(|| (DEFAULT_BODY_SIZE, String::new()));
        let pitch_ratio = most_common_pitch(pages, body_size).map_or(DEFAULT_PITCH_RATIO, |pitch| pitch / body_size);
        let body_style = FontStyle::parse(&body_font);
        let inline_code_styles = inline_code_styles(lines(), &body_style);
        Self { body_style, body_font, body_size, pitch_ratio, page_end: page_end(pages), inline_code_styles }
    }

    /// Whether the line's own font and size are the document's inline-code style, not a code-block style.
    pub fn is_inline_code_style(&self, line: &Line) -> bool {
        self.inline_code_styles.contains(&(line.style.family.clone(), bucket(line.size)))
    }

    /// The `mono_body` case: the body itself is set in a monospace font (an all-Courier book).
    pub fn monospace_body(&self) -> bool {
        self.body_style.monospace
    }

    pub fn ratio(&self, size: f32) -> f32 {
        size / self.body_size
    }

    /// The baseline distance expected between two lines of this size inside one paragraph.
    pub fn expected_pitch(&self, size: f32) -> f32 {
        size * self.pitch_ratio
    }

    pub fn is_body_size(&self, size: f32) -> bool {
        (size - self.body_size).abs() <= self.body_size * SAME_SIZE_TOLERANCE_RATIO
    }
}

/// A piece of prose: not monospace and not a superscript (also the `.` after inline code).
pub fn is_prose_piece(piece: &Piece) -> bool {
    !piece.superscript && !FontStyle::parse(&piece.font).monospace && !piece.text.trim().is_empty()
}

/// A page that ends early (the last one of a chapter, a title page) says nothing, but most pages don't.
fn page_end(pages: &[&Page]) -> f32 {
    let last_lines = pages.iter().filter(|page| page.content_lines().count() >= MIN_LINES_OF_FULL_PAGE);
    let mut ends: Vec<f32> = last_lines.map(|page| page.content_lines().map(|line| line.baseline).fold(f32::INFINITY, f32::min)).collect();
    ends.sort_by(f32::total_cmp);
    ends.get(ends.len() / 2).copied().unwrap_or(f32::NEG_INFINITY)
}

fn inline_code_styles<'a>(lines: impl Iterator<Item = &'a Line>, body_style: &FontStyle) -> HashSet<(String, i32)> {
    let mut chars: HashMap<(String, i32), (usize, usize)> = HashMap::new();
    for line in lines {
        let mixed = line.pieces.iter().any(is_prose_piece);
        for piece in line.pieces.iter().filter(|piece| !piece.superscript) {
            let style = FontStyle::parse(&piece.font);
            if !style.monospace || style.family == body_style.family {
                continue;
            }
            let count = piece.text.chars().filter(|character| !character.is_whitespace()).count();
            let entry = chars.entry((style.family, bucket(piece.size))).or_default();
            entry.0 += count;
            if mixed {
                entry.1 += count;
            }
        }
    }
    chars.into_iter().filter(|(_, (total, mixed))| *mixed as f32 > *total as f32 * MIN_INLINE_CODE_SHARE).map(|(style, _)| style).collect()
}

fn bucket(value: f32) -> i32 {
    (value * BUCKET).round() as i32
}

/// The most common size and font, unless that is a code font in a document with a fair share of prose (a tutorial with long
/// listings): then the most common prose font.
fn body_size_and_font<'a, I: Iterator<Item = &'a Line>>(lines: impl Fn() -> I) -> Option<(f32, String)> {
    let most_common = most_common_size_and_font(lines())?;
    if !FontStyle::parse(&most_common.1).monospace {
        return Some(most_common);
    }
    let chars = |prose: bool| lines().filter(|line| line.style.monospace != prose).map(Line::char_count).sum::<usize>();
    let (prose, all) = (chars(true), chars(true) + chars(false));
    if (prose as f32) < all as f32 * MIN_PROSE_SHARE {
        return Some(most_common);
    }
    most_common_size_and_font(lines().filter(|line| !line.style.monospace))
}

fn most_common_size_and_font<'a>(lines: impl Iterator<Item = &'a Line>) -> Option<(f32, String)> {
    let mut weights: HashMap<(i32, &str), usize> = HashMap::new();
    for line in lines {
        *weights.entry((bucket(line.size), line.font.as_str())).or_default() += line.char_count();
    }
    let ((size, font), _) = weights.into_iter().max_by_key(|((size, font), weight)| (*weight, *size, *font))?;
    Some((size as f32 / BUCKET, font.to_string()))
}

fn most_common_pitch(pages: &[&Page], body_size: f32) -> Option<f32> {
    let mut counts: HashMap<i32, usize> = HashMap::new();
    for page in pages {
        let lines: Vec<&Line> = page.content_lines().collect();
        for pair in lines.windows(2) {
            let (upper, lower) = (pair[0], pair[1]);
            let both_body = [upper, lower].iter().all(|line| (line.size - body_size).abs() <= body_size * SAME_SIZE_TOLERANCE_RATIO);
            let pitch = upper.baseline - lower.baseline;
            if both_body && pitch >= body_size * MIN_PITCH_RATIO && pitch <= body_size * MAX_PITCH_RATIO {
                *counts.entry(bucket(pitch)).or_default() += 1;
            }
        }
    }
    // One pitch can fall into two neighbouring buckets (14.85 pt), so each is counted with the next one.
    let with_next = |pitch: i32| counts[&pitch] + counts.get(&(pitch + 1)).unwrap_or(&0);
    counts.keys().max_by_key(|pitch| (with_next(**pitch), **pitch)).map(|pitch| *pitch as f32 / BUCKET)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;
    use crate::pdf::TextRun;

    fn profile_of(runs: &[TextRun]) -> Profile {
        let page = Page {
            index: 0,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            lines: lines_of(runs),
            areas: Vec::new(),
            slanted: Vec::new(),
            role: PageRole::Body,
        };
        Profile::from_pages(&[&page])
    }

    #[test]
    fn rows_of_dots_to_write_on_are_no_text() {
        let question = |row: usize| run("What does the keeper do when the fog comes in?", 54.0, 700.0 - row as f32 * 60.0, 11.0, "Body");
        let dots = |row: usize| [1.0, 2.0].map(|line| run(&".".repeat(120), 54.0, 700.0 - row as f32 * 60.0 - line * 18.0, 9.0, "Body"));
        let runs: Vec<TextRun> = (0..5).flat_map(|row| [vec![question(row)], dots(row).to_vec()].concat()).collect();
        assert!((profile_of(&runs).body_size - 11.0).abs() < f32::EPSILON);
    }

    #[test]
    fn long_listings_do_not_make_the_code_font_the_body() {
        let code = (0..12).map(|row| run("    step = measure(rope, tide)", 70.0, 600.0 - row as f32 * 11.0, 9.5, "LiberationMono"));
        let prose = (0..4).map(|row| run("The keeper carries the lamp to the river and back again.", 63.0, 700.0 - row as f32 * 15.0, 11.0, "LiberationSerif"));
        let tutorial: Vec<TextRun> = code.chain(prose).collect();
        assert_eq!(profile_of(&tutorial).body_size, 11.0);
        let all_courier: Vec<TextRun> = (0..12).map(|row| run("The keeper carries the lamp.", 70.0, 600.0 - row as f32 * 11.0, 9.5, "CourierNew")).collect();
        assert!(profile_of(&all_courier).monospace_body());
    }

    #[test]
    fn the_rows_of_a_long_table_do_not_set_the_body_unless_little_else_is_there() {
        let profile = |prose_lines: usize| {
            let rows = (0..40).map(|row| run("Gate 12 opens at dawn", 54.0, 700.0 - row as f32 * 10.0, 9.0, "LiberationSans"));
            let prose =
                (0..prose_lines).map(|row| run("The keeper carries the lamp to the river and back.", 54.0, 280.0 - row as f32 * 14.0, 11.0, "LiberationSerif"));
            let mut page = Page {
                index: 1,
                width: 612.0,
                height: 792.0,
                quarter_turns: 0,
                embedded_label: None,
                lines: lines_of(&rows.chain(prose).collect::<Vec<_>>()),
                areas: Vec::new(),
                slanted: Vec::new(),
                role: PageRole::Body,
            };
            page.lines.iter_mut().filter(|line| line.size < 10.0).for_each(|line| line.is_grid_row = true);
            Profile::from_pages(&[&page]).body_size
        };
        assert_eq!(profile(12), 11.0, "the text around the table");
        assert_eq!(profile(1), 9.0, "an answer key: the table is the text");
    }
}
