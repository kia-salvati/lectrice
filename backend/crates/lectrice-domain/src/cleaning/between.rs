//! What a book's layout put between two lines of one sentence: a table, a listing, a note box or a picture, with its caption or title,
//! at the end of a page or column or at the top of the next one. It stands there because there was room, so it is read after the
//! paragraph (`assemble`), as one thing and in its own order.
//!
//! A sentence can also lead to a listing or a quotation and go on after it. Then its line over the block is short.
//!
//! In the middle of a page there is room for a block where its author wants it. There only a table, a picture or a box waits, with a
//! caption or under a full line, when the sentence goes on in lowercase, and never one that the end of the line over it names
//! (`Table 3 shows`).

use std::sync::LazyLock;

use regex::Regex;

use super::assemble::{MAX_PARAGRAPH_PITCHES, PageItem, PlacedLine, SAME_SIZE_TOLERANCE_RATIO, is_full};
use super::line_kinds::{LineKind, ends_sentence, starts_caption, starts_lowercase};
use super::lines::Line;
use super::profile::Profile;

/// A caption in the type of the text has at most so many lines.
const MAX_CAPTION_LINES: usize = 4;
/// Lines of the text with at least so many words tell that a sentence goes on, also with a name.
const MIN_TEXT_WORDS: usize = 5;
/// The title of a block is hardly larger than the text; a larger one starts a section.
const MAX_BLOCK_TITLE_RATIO: f32 = 1.15;
const MAX_TITLE_LINES: usize = 2;
/// The end of a line that leads to the block under it: `Table 3 shows`, `in the following`.
static LEADS_TO_A_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:(?:table|figure|fig\.|listing|example)\s+\d+(?:[.\-–]\d+)*(?:\s+\p{L}+)?|following|follows|below|here)\s*$").expect("valid regex")
});

/// What stands between a line of a paragraph and the line it can go on in.
#[derive(Default)]
pub struct Between<'a> {
    pub count: usize,
    /// A picture, a table or a box.
    pub has_drawn: bool,
    has_caption: bool,
    has_code: bool,
    /// Text in another type than the paragraph's, a title aside.
    has_other_type: bool,
    /// The last line, when it is no part of something drawn, and how many lines of its caption there are.
    last: Option<(&'a Line, usize)>,
    /// How many lines of a title come last.
    title: usize,
}

impl<'a> Between<'a> {
    /// Whether the line is one more of the block, even when the paragraph with this last line could go on in it.
    pub fn goes_on_in(&self, line: &Line, last: &PlacedLine, profile: &Profile) -> bool {
        // The paragraph can go on in a line that starts with a word of code.
        let starts_text_of_its_own = self.count > 0 && is_other_type(line, last, profile) && !starts_lowercase(&line.text);
        starts_text_of_its_own || self.goes_on_under_the_last_line(line, profile)
    }

    /// The lines of a caption can be in the type of the paragraph.
    fn goes_on_under_the_last_line(&self, line: &Line, profile: &Profile) -> bool {
        self.last.is_some_and(|(upper, of_caption)| of_caption < MAX_CAPTION_LINES && is_next_line(upper, line, profile))
    }

    /// Whether the item is a part of a block that stands apart from the paragraph with this last line.
    pub fn takes(&mut self, item: &'a PageItem, last: &PlacedLine, profile: &Profile) -> bool {
        let lines_of_title = std::mem::take(&mut self.title);
        let PageItem::Line(placed) = item else {
            (self.count, self.has_drawn, self.last) = (self.count + 1, true, None);
            return true;
        };
        let line = &placed.line;
        // The lines of the caption that this one goes on with.
        let of_caption = self.last.filter(|_| self.goes_on_under_the_last_line(line, profile)).map_or(0, |(_, lines)| lines);
        if line.in_box || line.is_grid_row || placed.kind == LineKind::TableRow {
            (self.has_drawn, self.last) = (true, None);
        } else if placed.kind == LineKind::Caption || of_caption > 0 {
            (self.has_caption, self.last) = (true, Some((line, of_caption + 1)));
        } else if placed.kind == LineKind::Code {
            (self.has_code, self.last) = (true, Some((line, 0)));
        } else if placed.kind == LineKind::Heading && line.size <= last.line.size * MAX_BLOCK_TITLE_RATIO && lines_of_title < MAX_TITLE_LINES {
            (self.title, self.last) = (lines_of_title + 1, Some((line, 0)));
        } else if placed.kind != LineKind::Heading && is_other_type(line, last, profile) {
            // Close under a sentence without an end, a caption is taken for one more line of it (`line_kinds`).
            (self.has_other_type, self.has_caption, self.last) = (true, self.has_caption || starts_caption(&line.text), Some((line, 0)));
        } else {
            return false;
        }
        self.count += 1;
        true
    }

    /// Whether all this can be read after the paragraph that goes on from the line `last` to `next`. `is_in_mid_page`: `next` stands under
    /// the block, in the same column of the page.
    pub fn can_wait(&self, last: &PlacedLine, next: &PlacedLine, is_in_mid_page: bool, profile: &Profile) -> bool {
        let is_full = is_full(last, next);
        let is_text = |placed: &PlacedLine| {
            placed.kind == LineKind::Body && placed.line.font == profile.body_font && placed.line.word_count() >= MIN_TEXT_WORDS && !placed.line.has_cells()
        };
        let goes_on_in_sentence =
            !ends_sentence(last.line.text_before_marks()) && (starts_lowercase(&next.line.text) || is_full && is_text(last) && is_text(next));
        if is_in_mid_page {
            let is_led_to = LEADS_TO_A_BLOCK.is_match(last.line.text_before_marks());
            let is_one_sentence = starts_lowercase(&next.line.text) && !ends_sentence(last.line.text_before_marks());
            return is_one_sentence && self.has_drawn && !self.has_code && (self.has_caption || is_full) && !is_led_to;
        }
        // A sentence can lead to a listing or a quote and go on after it, but then the line over it is short.
        let is_own_text = self.has_code && self.has_caption || !self.has_code && self.has_other_type;
        self.has_drawn && next.line.page == last.line.page || goes_on_in_sentence && (self.has_drawn || is_full && is_own_text)
    }
}

/// A line in another type than the text, which the paragraph with this last line is set in.
fn is_other_type(line: &Line, last: &PlacedLine, profile: &Profile) -> bool {
    let is_of_text = profile.is_body_size(last.line.size) && last.line.style.family == profile.body_style.family;
    is_of_text && (line.style.family != last.line.style.family || !is_near(line.size, last.line.size, profile))
}

/// A line right under another one, in its type.
fn is_next_line(upper: &Line, lower: &Line, profile: &Profile) -> bool {
    let pitch = upper.baseline - lower.baseline;
    let is_close = pitch > 0.0 && pitch <= profile.expected_pitch(upper.size) * MAX_PARAGRAPH_PITCHES;
    upper.page == lower.page && is_close && upper.font == lower.font && is_near(upper.size, lower.size, profile)
}

fn is_near(one: f32, other: f32, profile: &Profile) -> bool {
    (one - other).abs() <= profile.body_size * SAME_SIZE_TOLERANCE_RATIO
}
