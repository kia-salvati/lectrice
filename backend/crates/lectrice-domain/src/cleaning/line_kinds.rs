//! Rules 9, 11, 12, 14 and 15 at line level: what kind of block a line starts or belongs to.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use super::assemble::{MAX_PARAGRAPH_PITCHES, is_note_marker};
use super::lines::{Edges, Line, Piece};
use super::profile::{Profile, is_prose_piece};

/// Code is set in a monospace font at most this share of the body size (inline code is larger).
const MAX_CODE_SIZE_RATIO: f32 = 0.92;
const MAX_LISTING_SIZE_RATIO: f32 = 1.05;
/// Headings are at least this share of the body size…
const MIN_HEADING_SIZE_RATIO: f32 = 1.15;
/// …or bold lines about the body size (book C's `Intent`).
const MIN_BOLD_HEADING_SIZE_RATIO: f32 = 0.95;
const MAX_HEADING_WORDS: usize = 15;
const MAX_BOLD_HEADING_WORDS: usize = 10;
/// Note boxes (book B) are indented at least this far from the page's text margin, with text a bit smaller than the body.
const MIN_NOTE_BOX_INDENT: f32 = 40.0;
/// Lines whose left edges are this close start at the same place.
const SAME_LEFT: f32 = 2.0;
/// A paragraph that wraps a number to its next line is at least this share of its column wide; a list of short answers is not.
const MIN_WRAPPED_BLOCK_SHARE: f32 = 0.5;
/// A PDF is untrusted input: a line that starts with a number is compared with every line of its page, so on a page of more
/// lines than this such lines stay list items.
const MAX_WRAPPING_LINES: usize = 2_000;
/// Words after which an English sentence always goes on.
const WORDS_BEFORE_MORE: [&str; 16] = ["the", "a", "an", "of", "to", "in", "on", "at", "by", "for", "with", "from", "into", "than", "via", "per"];
const MIN_NOTE_BOX_SIZE_RATIO: f32 = 0.85;
const MAX_NOTE_BOX_SIZE_RATIO: f32 = 0.97;
/// A caption in the body style is a short line that leaves at least this share of the column empty.
/// So many lines in a row that end like program statements are a listing.
const MIN_LISTING_LINES: usize = 3;
const MAX_SHORT_CAPTION_WORDS: usize = 12;
const MIN_SHORT_CAPTION_SLACK: f32 = 0.15;

static LIST_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([•·●○▪◦■□➤✔✓❍❏❑☐☑✗✘►▶◆❖🔹🔸🔷🔶➢➔→]{1,3}\s*|[-–o]\s+|\d{1,2}[.)]\s+|\([a-z0-9]{1,2}\)\s+|[a-z][.)]\s+|\d{1,2}\s[-–]\s|\d{1,2}(\.\d{1,2}){1,3}\.?\s+[A-Z“(])")
        .expect("valid regex")
});
static CLAUSE_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,2}(\.\d{1,2}){1,3}\.?\s").expect("valid regex"));
static NOTE_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(Note|Tip|Warning|Important|Caution)[:.]\s").expect("valid regex"));
static CAPTION_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Figure|Fig\.|Table|Listing|Example|Exhibit|FIGURE|FIG\.|TABLE|LISTING|EXAMPLE|EXHIBIT)\s+(\d+|[IVX]+|[A-Z][.\-–]\d+)([.\-–]\d+)*(?<sep>[.:])?(\s|$)").expect("valid regex")
});
/// `1. `, `(a) `, `B) ` and the clause numbers of a contract (`2.3 The…`).
static NUMBERED_ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{1,2}([.)]\s+|\s[-–]\s)|\([a-z0-9]{1,2}\)\s|[A-Za-z][.)]\s|\d{1,2}(\.\d{1,2}){1,3}\.?\s+[A-Z“(])").expect("valid regex"));

static LETTERED_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([A-Z])[.)]\s+\S").expect("valid regex"));
/// The next option starts within this many lines, at most this share of the size further left or right.
const MAX_LINES_PER_ITEM: usize = 6;
const MAX_ITEM_SHIFT_RATIO: f32 = 0.5;
/// The lines of an item are at most this many pitches apart.
const MAX_ITEM_PITCHES: f32 = 1.35;

/// The prompt of a router (`R1#`), a Windows (also of its `netsh`) or a Unix shell, with or without the command after it. `C# is`
/// starts a sentence.
static PROMPT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:[A-Za-z][\w.\-]{2,}|[A-Za-z]\d+)(?:\([\w\s.\-]+\))?[#>](?:\s*[A-Za-z?]|\s*$)|netsh(?:\s\w+){0,4}>|[A-Z]:\\[^>]{0,80}>|[$#](?:\s+[A-Za-z/.]|\s*$))",
    )
    .expect("valid regex")
});
/// Lines of a session are at most so many usual pitches apart, and the lines of a heading this many sizes.
const MAX_SESSION_PITCHES: f32 = 1.6;
const MAX_HEADING_PITCH_RATIO: f32 = 1.8;
/// A word as prose writes it, with its punctuation.
static PLAIN_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[(\[“‘\x22']*[\p{L}][\p{L}’'\-–—/]*[.,;:!?)\]”’\x22']*$").expect("valid regex"));
const MIN_PROSE_WORDS: usize = 6;
const MIN_PLAIN_WORD_SHARE: f32 = 0.8;
const MAX_PROSE_PITCH_RATIO: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Starts with a raised note number: a note at the end of a chapter. Shown, not spoken.
    Endnote,
    Code,
    TableRow,
    Heading,
    Caption,
    ListItem,
    Note,
    NoteBox,
    Body,
}

/// Where a page's text column starts and ends (the most common left and the widest right of body lines).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub left: f32,
    pub right: f32,
}

impl Column {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// The column of the text beside a block, which is narrower than the one around it.
    pub fn beside_block(self, edges: Edges) -> Self {
        Self { left: edges.left.unwrap_or(self.left), right: edges.right.unwrap_or(self.right) }
    }

    pub fn of<'a>(lines: impl Iterator<Item = &'a Line>, profile: &Profile) -> Self {
        let all: Vec<&Line> = lines.collect();
        let body: Vec<&Line> = all.iter().copied().filter(|line| profile.is_body_size(line.size)).collect();
        // A page of questions in smaller type has a column too.
        let body = if body.is_empty() { all } else { body };
        // A block at the left of a line says where that line starts, not the column.
        let starts_the_column = |line: &&&Line| line.beside_block.left.is_none();
        let is_all_beside = !body.iter().any(|line| starts_the_column(&line));
        let mut lefts: HashMap<i32, usize> = HashMap::new();
        for line in body.iter().filter(|line| is_all_beside || starts_the_column(line)) {
            *lefts.entry(line.left.round() as i32).or_default() += 1;
        }
        let left = lefts.into_iter().max_by_key(|(left, count)| (*count, -left)).map_or(0.0, |(left, _)| left as f32);
        let right = body.iter().map(|line| line.right).fold(left, f32::max);
        Self { left, right }
    }
}

/// A code line is set in a code font throughout: a line that also holds prose (a wrapped `8080.` or
/// `the Sender interface to the Viewer.`) stays prose.
pub fn is_code_line(line: &Line, profile: &Profile) -> bool {
    let monospace_code_font = line.style.monospace && (line.style.family != profile.body_style.family || profile.monospace_body());
    let ratio = profile.ratio(line.size);
    // Typewriter type as large as the text is a listing too, where the document doesn't set words inside its lines in it.
    let listing_size = ratio <= MAX_LISTING_SIZE_RATIO && !profile.monospace_body() && !profile.is_inline_code_style(line);
    let code_size = ratio <= MAX_CODE_SIZE_RATIO || listing_size;
    monospace_code_font && code_size && !line.pieces.iter().any(is_prose_piece)
}

/// A lone code line in the document's inline-code style is inline code wrapped onto its own line
/// (`BusinessRules.`); two or more such lines in a row are a short listing (book A sets some in that style).
pub fn demote_lone_inline_code(lines: &[&Line], kinds: &mut [LineKind], profile: &Profile) {
    let inline_code = |index: usize, kinds: &[LineKind]| kinds[index] == LineKind::Code && profile.is_inline_code_style(lines[index]);
    for index in 0..lines.len() {
        let same_style = |other: usize| (lines[other].size - lines[index].size).abs() < f32::EPSILON && lines[other].style.family == lines[index].style.family;
        let listing_neighbour = [index.checked_sub(1), Some(index + 1).filter(|next| *next < lines.len())]
            .into_iter()
            .flatten()
            .any(|other| inline_code(other, kinds) && same_style(other));
        if inline_code(index, kinds) && !listing_neighbour {
            kinds[index] = LineKind::Body;
        }
    }
}

/// Listings set in the text font show only by their shape: lines in a row that end in `{`, `}` or `;`, most of them with
/// brackets or an equals sign, and a brace somewhere.
pub fn mark_listings_by_shape(lines: &[&Line], kinds: &mut [LineKind]) {
    let mut start = 0;
    while start < lines.len() {
        let is_statement = |index: usize| matches!(kinds[index], LineKind::Body | LineKind::NoteBox | LineKind::Heading) && ends_like_code(&lines[index].text);
        let end = (start..lines.len()).find(|index| !is_statement(*index)).unwrap_or(lines.len());
        let listing = &lines[start..end];
        let with_signs = listing.iter().filter(|line| line.text.contains(['{', '}', '(', '='])).count();
        if listing.len() >= MIN_LISTING_LINES && with_signs * 2 > listing.len() && listing.iter().any(|line| line.text.contains(['{', '}'])) {
            kinds[start..end].fill(LineKind::Code);
        }
        start = end.max(start + 1);
    }
}

/// A command session set in the text's typeface: lines that start with a prompt (`pump3#start`, `C:\>dir`), and the lines close
/// under them in the same type, where that type is not the text's own. A session that goes on to the end of a page goes on at the
/// top of the next one: `open` is its last line on the page before; returns that of this page.
pub fn mark_command_sessions(lines: &[&Line], kinds: &mut [LineKind], profile: &Profile, open: Option<&Line>) -> Option<Line> {
    let is_free = |kind: LineKind| matches!(kind, LineKind::Body | LineKind::NoteBox | LineKind::Heading);
    let is_set_apart = |line: &Line| !profile.is_body_size(line.size) || line.font != profile.body_font;
    let is_close = |upper: &Line, lower: &Line| {
        let pitch = upper.baseline - lower.baseline;
        pitch > 0.0 && pitch <= profile.expected_pitch(lower.size) * MAX_SESSION_PITCHES
    };
    let is_same_type = |one: &Line, other: &Line| one.font == other.font && (one.size - other.size).abs() < f32::EPSILON;
    let mut in_session = open.is_some();
    for index in 0..lines.len() {
        let line = lines[index];
        let above = match index.checked_sub(1) {
            Some(above) => Some(lines[above]).filter(|above| is_close(above, line)),
            None => open.filter(|open| is_same_type(open, line)),
        };
        // Inside a paragraph of the text's own type, a line that starts with a prompt was wrapped there.
        let is_wrapped = || !is_set_apart(line) && above.is_some_and(|above| !ends_sentence(&above.text) && !PROMPT.is_match(above.text.trim_start()));
        let goes_on = in_session && is_set_apart(line) && above.is_some_and(|above| (above.size - line.size).abs() < f32::EPSILON);
        in_session = is_free(kinds[index]) && (goes_on || PROMPT.is_match(line.text.trim_start()) && !is_wrapped());
        // Rows of cells are a table, also in what a command prints.
        let under_a_row = || above.is_some_and(Line::has_cells) && index > 0 && kinds[index - 1] != LineKind::Code;
        let is_row = line.has_cells() && (lines.get(index + 1).is_some_and(|next| next.has_cells() && is_close(line, next)) || under_a_row());
        if in_session && !(goes_on && is_row) {
            kinds[index] = LineKind::Code;
        }
    }
    lines.last().filter(|line| in_session && is_set_apart(line)).map(|line| (*line).clone())
}

/// A heading line that ends on a comma goes on in the heading line right under it.
pub fn mark_wrapped_headings(lines: &[&Line], kinds: &mut [LineKind], profile: &Profile) {
    for index in (1..lines.len()).rev() {
        let (upper, lower) = (lines[index - 1], lines[index]);
        let pitch = upper.baseline - lower.baseline;
        let is_same_type = upper.font == lower.font && (upper.size - lower.size).abs() < f32::EPSILON;
        let is_heading_size = profile.ratio(upper.size) >= MIN_HEADING_SIZE_RATIO;
        let is_close = pitch > 0.0 && pitch <= upper.size * MAX_HEADING_PITCH_RATIO;
        if kinds[index] == LineKind::Heading
            && kinds[index - 1] == LineKind::Body
            && is_same_type
            && is_heading_size
            && is_close
            && upper.text.trim_end().ends_with(',')
        {
            kinds[index - 1] = LineKind::Heading;
        }
    }
}

/// The options of a question (`A. Copper`, `B. Silver`). One such line alone can be a sentence that starts with somebody's
/// initial, so a line with the letter before or after it must start at the same place.
pub fn mark_lettered_items(lines: &[&Line], kinds: &mut [LineKind]) {
    let letter_of = |line: &Line| LETTERED_ITEM.captures(line.text.trim_start()).and_then(|found| found[1].bytes().next());
    let letters: Vec<Option<u8>> = lines.iter().map(|line| letter_of(line)).collect();
    for index in 0..lines.len() {
        let Some(letter) = letters[index].filter(|_| matches!(kinds[index], LineKind::Body | LineKind::NoteBox | LineKind::Heading)) else { continue };
        let is_neighbour = |other: usize| {
            letters[other].is_some_and(|near| near.abs_diff(letter) == 1)
                && (lines[other].left - lines[index].left).abs() <= lines[index].size * MAX_ITEM_SHIFT_RATIO
        };
        let near = index.saturating_sub(MAX_LINES_PER_ITEM)..(index + 1 + MAX_LINES_PER_ITEM).min(lines.len());
        if near.into_iter().any(is_neighbour) {
            kinds[index] = LineKind::ListItem;
        }
    }
}

/// The number of a question or an item without a dot: `7`, `Q7`.
pub fn item_number(text: &str) -> Option<u32> {
    let text = text.trim();
    text.strip_prefix('Q').unwrap_or(text).parse().ok()
}

/// Items whose numbers have no dot (`1  How far does …`, `Q1  …`): the lines under the first line hang under its text, and the item with the
/// number before or after it starts at the same place.
pub fn mark_numbered_items(lines: &[&Line], kinds: &mut [LineKind], profile: &Profile) {
    if lines.len() > MAX_WRAPPING_LINES {
        return;
    }
    let hangs = |index: usize| {
        let (first, Some(next)) = (lines[index], lines.get(index + 1)) else { return false };
        let pitch = first.baseline - next.baseline;
        let is_close = first.region == next.region && pitch > 0.0 && pitch <= profile.expected_pitch(first.size) * MAX_ITEM_PITCHES;
        let starts_under = |text: &Piece| (text.left - next.left).abs() <= SAME_LEFT && text.left - first.left > first.size * MAX_ITEM_SHIFT_RATIO;
        is_close && first.pieces.get(1).is_some_and(starts_under)
    };
    // Rows that a program numbers (`1  12 ms …`) are no sentences.
    let number_of = |line: &Line| {
        let [number, text, ..] = &line.pieces[..] else { return None };
        let is_sentence = text.text.trim_start_matches(['“', '"', '(', '‘', ' ']).starts_with(char::is_uppercase);
        item_number(&number.text).filter(|_| is_sentence)
    };
    let is_free = |index: &usize| matches!(kinds[*index], LineKind::Body | LineKind::NoteBox);
    let numbered: Vec<(usize, u32, bool)> =
        (0..lines.len()).filter(is_free).filter_map(|index| Some((index, number_of(lines[index])?, hangs(index)))).collect();
    for (index, number, hangs) in &numbered {
        let is_next_item = |(other, near, other_hangs): &(usize, u32, bool)| {
            near.abs_diff(*number) == 1 && (*hangs || *other_hangs) && (lines[*other].left - lines[*index].left).abs() <= SAME_LEFT
        };
        if numbered.iter().any(is_next_item) {
            kinds[*index] = LineKind::ListItem;
        }
    }
}

/// In a book set in a fixed-width font throughout, small type is no sign of code: a boxed note reads like prose.
/// Elsewhere a paragraph in typewriter type as large as the text is told from a listing by its lines: they are full.
pub fn demote_fixed_width_prose(lines: &[&Line], kinds: &mut [LineKind], profile: &Profile, columns: &HashMap<usize, Column>) {
    let is_wrapped = |part: &[&Line]| {
        let is_full = |pair: &[&Line]| {
            let first_word = pair[1].text.split_whitespace().next().map_or(0, |word| word.chars().count() + 1) as f32;
            let letter_width = (pair[0].right - pair[0].left) / pair[0].text.chars().count().max(1) as f32;
            columns.get(&pair[0].region).is_some_and(|column| pair[0].right + first_word * letter_width >= column.right - pair[0].size)
        };
        part.len() > 1 && profile.ratio(part[0].size) > MAX_CODE_SIZE_RATIO && part.windows(2).all(is_full)
    };
    let is_prose = |part: &[&Line]| if profile.monospace_body() { reads_like_prose(part) } else { is_wrapped(part) };
    let mut start = 0;
    while start < lines.len() {
        let goes_on = |index: usize| {
            let (upper, lower) = (lines[index - 1], lines[index]);
            let pitch = upper.baseline - lower.baseline;
            kinds[index] == LineKind::Code && pitch > 0.0 && pitch <= lower.size * MAX_PROSE_PITCH_RATIO && (upper.size - lower.size).abs() < f32::EPSILON
        };
        let end = if kinds[start] == LineKind::Code { (start + 1..lines.len()).find(|index| !goes_on(*index)).unwrap_or(lines.len()) } else { start + 1 };
        if kinds[start] == LineKind::Code && is_prose(&lines[start..end]) {
            kinds[start..end].fill(LineKind::Body);
        }
        start = end;
    }
}

/// Starts like a sentence, ends like one, and is made of words between.
fn reads_like_prose(lines: &[&Line]) -> bool {
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else { return false };
    let words: Vec<&str> = lines.iter().flat_map(|line| line.text.split_whitespace()).collect();
    let plain = words.iter().filter(|word| PLAIN_WORD.is_match(word)).count();
    let starts_upper = first.text.trim_start_matches(['“', '"', '(', '‘']).starts_with(char::is_uppercase);
    words.len() >= MIN_PROSE_WORDS && starts_upper && ends_sentence(&last.text) && plain as f32 >= words.len() as f32 * MIN_PLAIN_WORD_SHARE
}

fn ends_like_code(text: &str) -> bool {
    text.trim_end().ends_with(['{', '}', ';'])
}

/// The kind of one line by itself (table rows need their neighbours, see `tables`).
pub fn classify_line(line: &Line, profile: &Profile, column: Column) -> LineKind {
    let text = line.text.trim();
    if line.is_grid_row {
        return LineKind::TableRow;
    }
    let raised_start = line.superscripts.first().filter(|mark| mark.start == 0 && is_note_marker(&line.text[(*mark).clone()]));
    if raised_start.is_some_and(|mark| line.text.len() > mark.end) {
        return LineKind::Endnote;
    }
    if is_code_line(line, profile) {
        return LineKind::Code;
    }
    if is_caption_start(line, profile, column) {
        return LineKind::Caption;
    }
    // A row of a table (an objective and its chapters) may start like a clause.
    let is_row = line.has_cells() && CLAUSE_START.is_match(text);
    if LIST_START.is_match(text) && !is_row && !(NUMBERED_ITEM.is_match(text) && profile.ratio(line.size) >= MIN_HEADING_SIZE_RATIO) {
        return LineKind::ListItem;
    }
    if is_heading(line, profile) {
        return LineKind::Heading;
    }
    if NOTE_START.is_match(text) {
        return LineKind::Note;
    }
    let ratio = profile.ratio(line.size);
    if line.left >= column.left + MIN_NOTE_BOX_INDENT && (MIN_NOTE_BOX_SIZE_RATIO..MAX_NOTE_BOX_SIZE_RATIO).contains(&ratio) {
        return LineKind::NoteBox;
    }
    LineKind::Body
}

/// A line that goes on with the sentence of the line above it, at the paragraph's pitch, is part of that
/// paragraph even when it looks like a heading (a bold `svc-lamps` wrapped onto its own line) or a caption
/// (a line that starts with `Figure 1.2. That …`), and so is a wrapped line that starts with a number. Headings set larger than
/// the body are left alone.
pub fn demote_continuations(lines: &[&Line], kinds: &mut [LineKind], profile: &Profile, columns: &HashMap<usize, Column>) {
    for index in 1..lines.len() {
        let (upper, lower) = (lines[index - 1], lines[index]);
        // A number that a wrapped line of a paragraph starts with (`… so far he counted 7, 9,` / `12. The next …`) starts no
        // item: the number would not have fitted at the end of the line above, or that line ends on a comma, an article or a
        // preposition.
        let wrapped_number = || {
            if lines.len() > MAX_WRAPPING_LINES {
                return false;
            }
            let letters = lower.text.chars().count().max(1) as f32;
            let first_word = lower.text.split_whitespace().next().map_or(0, |word| word.chars().count() + 1) as f32;
            let with_number = upper.right + first_word * (lower.right - lower.left) / letters;
            // The text the line belongs to may be set narrower than its column (an indented example): its own lines give the edge.
            let same_block = lines.iter().filter(|line| line.region == upper.region && (line.left - upper.left).abs() <= SAME_LEFT);
            let edge = same_block.map(|line| line.right).fold(upper.right, f32::max);
            let wide = columns.get(&upper.region).is_none_or(|column| edge - upper.left >= column.width() * MIN_WRAPPED_BLOCK_SHARE);
            // A line that ends on a comma goes on, also when the source broke it by hand.
            let goes_on = wide && with_number >= edge - lower.size || upper.text.trim_end().ends_with(',');
            // Under the line above, or further left when that line starts a paragraph with an indent; under the text of an
            // item (its hanging indent) when it is the item's first line.
            let starts_paragraph = index < 2 || !matches!(kinds[index - 2], LineKind::ListItem) && (lines[index - 2].left - upper.left).abs() > SAME_LEFT;
            // English only: a line that ends on an article or a preposition can't end its sentence there.
            let cut_short = upper.text.split_whitespace().last().is_some_and(|word| WORDS_BEFORE_MORE.contains(&word.to_lowercase().as_str()));
            let under = cut_short
                || match kinds[index - 1] {
                    LineKind::Body => (upper.left - lower.left).abs() <= SAME_LEFT || starts_paragraph && lower.left < upper.left,
                    LineKind::ListItem => lower.left > upper.left + SAME_LEFT,
                    _ => false,
                };
            NUMBERED_ITEM.is_match(lower.text.trim_start()) && (goes_on || cut_short) && under
        };
        // A short line further right than a heading under it was ended on purpose: nothing wraps from it.
        let heads_the_next_part = || {
            let first_word = lower.text.split_whitespace().next().map_or(0, |word| word.chars().count() + 1) as f32;
            let letter_width = (lower.right - lower.left) / lower.text.chars().count().max(1) as f32;
            let has_room = columns.get(&upper.region).is_some_and(|column| upper.right + first_word * letter_width < column.right - lower.size);
            has_room && upper.left - lower.left > lower.size
        };
        let lookalike = match kinds[index] {
            LineKind::Heading => profile.ratio(lower.size) < MIN_HEADING_SIZE_RATIO && !heads_the_next_part(),
            LineKind::Caption => true,
            LineKind::ListItem => wrapped_number(),
            _ => false,
        };
        let after_prose = matches!(kinds[index - 1], LineKind::Body | LineKind::ListItem | LineKind::Note | LineKind::NoteBox);
        let pitch = upper.baseline - lower.baseline;
        let at_paragraph_pitch = pitch > 0.0 && pitch <= profile.expected_pitch(upper.size.max(lower.size)) * MAX_PARAGRAPH_PITCHES;
        if lookalike && after_prose && at_paragraph_pitch && profile.is_body_size(upper.size) && !ends_sentence(&upper.text) {
            kinds[index] = LineKind::Body;
        }
    }
}

pub fn ends_sentence(text: &str) -> bool {
    let trimmed = text.trim_end().trim_end_matches(['”', '"', '’', ')', ']']);
    trimmed.ends_with(['.', '?', '!', ':'])
}

pub fn starts_lowercase(text: &str) -> bool {
    text.trim_start().chars().next().is_some_and(char::is_lowercase)
}

pub fn is_figure_caption(text: &str) -> bool {
    caption_label(text).is_some_and(|label| label.to_lowercase().starts_with("fig"))
}

pub fn is_table_caption(text: &str) -> bool {
    caption_label(text).is_some_and(|label| label.eq_ignore_ascii_case("table"))
}

pub fn starts_caption(text: &str) -> bool {
    caption_label(text).is_some()
}

/// The word that opens a caption; `None` for a sentence about a figure, which goes on in lowercase.
fn caption_label(text: &str) -> Option<&str> {
    let text = text.trim();
    let captures = CAPTION_START.captures(text)?;
    let goes_on_in_lowercase = text[captures.get(0)?.end()..].starts_with(char::is_lowercase) && captures.name("sep").is_none_or(|sep| sep.as_str() != ":");
    captures.get(1).map(|label| label.as_str()).filter(|_| !goes_on_in_lowercase)
}

/// `Figure 2-1. …` in any style, or a short line in the body style (book C sets captions in its body font).
/// A sentence about the figure (`Figure 8.2 shows the …`) goes on in lowercase and is not a caption.
fn is_caption_start(line: &Line, profile: &Profile, column: Column) -> bool {
    let text = line.text.trim();
    if caption_label(text).is_none() {
        return false;
    }
    let styled_apart = line.font != profile.body_font || !profile.is_body_size(line.size);
    let short_line = line.word_count() <= MAX_SHORT_CAPTION_WORDS && column.right - line.right > (column.right - column.left) * MIN_SHORT_CAPTION_SLACK;
    styled_apart || CAPTION_START.captures(text).is_some_and(|captures| captures.name("sep").is_some()) || short_line
}

fn is_heading(line: &Line, profile: &Profile) -> bool {
    let text = line.text.trim();
    let has_letter_or_number = text.chars().any(char::is_alphanumeric);
    let ends_like_prose = text.ends_with([',', ';']);
    // The number of a step in a circle or a box beside its text.
    let only_a_number = line.in_box && text.trim_end_matches('.').chars().all(|character| character.is_ascii_digit());
    if !has_letter_or_number || ends_like_prose || line.has_cells() || only_a_number {
        return false;
    }
    let ratio = profile.ratio(line.size);
    if ratio >= MIN_HEADING_SIZE_RATIO {
        return line.word_count() <= MAX_HEADING_WORDS;
    }
    let bold_heading = line.all_bold && !profile.body_style.bold && ratio >= MIN_BOLD_HEADING_SIZE_RATIO;
    bold_heading && line.word_count() <= MAX_BOLD_HEADING_WORDS && !text.ends_with(['.', ':'])
}

/// The list glyph or number prefix to drop from the shown text (numbers stay: `1. ` is kept).
pub fn list_glyph_length(text: &str) -> usize {
    match LIST_START.find(text) {
        Some(found) if !NUMBERED_ITEM.is_match(text) => found.end(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_shapes() {
        assert!(CAPTION_START.is_match("Figure 2-1. A sample helper layout"));
        assert!(CAPTION_START.is_match("Figure 1.2"));
        assert!(CAPTION_START.is_match("Table 1.1: Sample value space"));
        assert!(!CAPTION_START.is_match("Figures show"));
        assert!(CAPTION_START.captures("Table 1.1: Design").unwrap().name("sep").is_some());
        assert!(CAPTION_START.captures("Figure 2 shows the flow").unwrap().name("sep").is_none());
    }

    #[test]
    fn a_number_that_a_paragraph_wraps_to_its_next_line_starts_no_item() {
        use super::super::lines::tests::{lines_of, profile_of_body, run};
        let profile = profile_of_body();
        let kinds_of = |texts: &[&str]| {
            let runs: Vec<crate::pdf::TextRun> = texts.iter().enumerate().map(|(row, text)| run(text, 54.0, 700.0 - row as f32 * 12.0, 10.0, "Body")).collect();
            let lines = lines_of(&runs);
            let lines: Vec<&Line> = lines.iter().collect();
            let columns = HashMap::from([(0, Column::of(lines.iter().copied(), &profile))]);
            let mut kinds: Vec<LineKind> = lines.iter().map(|line| classify_line(line, &profile, columns[&0])).collect();
            demote_continuations(&lines, &mut kinds, &profile, &columns);
            kinds
        };
        let wrapped = kinds_of(&["the gate keeper counts the boats in the harbour and starts at zero: 0, 32,", "64. The next one falls between the two"]);
        assert_eq!(wrapped[1], LineKind::Body);
        let list = kinds_of(&["The keeper does three things:", "1. Counts the boats", "2. Lights the lamp"]);
        assert_eq!(list[1..], [LineKind::ListItem, LineKind::ListItem]);
        let article = kinds_of(&["the radios on the jetty all work in the", "2.4 GHz band through the winter"]);
        assert_eq!(article[1], LineKind::Body, "a line can't end on an article");
    }

    #[test]
    fn a_number_under_the_text_of_an_item_goes_on_with_it_and_the_next_item_does_not() {
        use super::super::lines::tests::{lines_of, profile_of_body, run};
        let profile = profile_of_body();
        let runs = [
            run("4. The block size is 8. Count 0, 8, 16,", 54.0, 700.0, 10.0, "Body"),
            run("24. The boat is in the 16 berth.", 72.0, 688.0, 10.0, "Body"),
            run("5. The block size is 64.", 54.0, 676.0, 10.0, "Body"),
        ];
        let lines = lines_of(&runs);
        let lines: Vec<&Line> = lines.iter().collect();
        let columns = HashMap::from([(0, Column::of(lines.iter().copied(), &profile))]);
        let mut kinds: Vec<LineKind> = lines.iter().map(|line| classify_line(line, &profile, columns[&0])).collect();
        demote_continuations(&lines, &mut kinds, &profile, &columns);
        assert_eq!(kinds, [LineKind::ListItem, LineKind::Body, LineKind::ListItem]);
    }

    #[test]
    fn on_a_page_of_thousands_of_lines_a_line_that_starts_with_a_number_stays_an_item() {
        use super::super::lines::tests::{lines_of, profile_of_body, run};
        let profile = profile_of_body();
        let kinds_of = |filler: usize| {
            let mut texts = vec![
                "the gate keeper counts the boats in the harbour and starts at zero: 0, 32,".to_string(),
                "64. The next one falls between the two".to_string(),
            ];
            texts.extend((0..filler).map(|row| format!("{}. Lamp", row % 9 + 1)));
            let runs: Vec<crate::pdf::TextRun> =
                texts.iter().enumerate().map(|(row, text)| run(text, 54.0, 90_000.0 - row as f32 * 12.0, 10.0, "Body")).collect();
            let lines = lines_of(&runs);
            let lines: Vec<&Line> = lines.iter().collect();
            let columns = HashMap::from([(0, Column::of(lines.iter().copied(), &profile))]);
            let mut kinds: Vec<LineKind> = lines.iter().map(|line| classify_line(line, &profile, columns[&0])).collect();
            demote_continuations(&lines, &mut kinds, &profile, &columns);
            kinds[1]
        };
        assert_eq!(kinds_of(MAX_WRAPPING_LINES - 2), LineKind::Body);
        assert_eq!(kinds_of(MAX_WRAPPING_LINES - 1), LineKind::ListItem, "each such line is compared with every line of the page");
    }

    #[test]
    fn a_sentence_about_a_figure_is_not_a_caption() {
        let profile = super::super::lines::tests::profile_of_body();
        let column = Column { left: 54.0, right: 450.0 };
        let caption = super::super::lines::tests::line_with_text("Figure 8.2 Path-based routing");
        let sentence = super::super::lines::tests::line_with_text("Figure 8.2 shows the whole setup.");
        assert!(is_caption_start(&caption, &profile, column));
        assert!(!is_caption_start(&sentence, &profile, column));
    }

    #[test]
    fn small_prose_in_a_fixed_width_book_is_no_code() {
        let kinds_of = |texts: &[&str]| {
            let runs: Vec<_> =
                texts.iter().enumerate().map(|(row, text)| super::super::lines::tests::run(text, 60.0, 500.0 - row as f32 * 10.0, 8.0, "CourierNew")).collect();
            let lines = super::super::lines::tests::lines_of(&runs);
            let mut profile = super::super::lines::tests::profile_of_body();
            profile.body_style.monospace = true;
            let mut kinds = vec![LineKind::Code; lines.len()];
            demote_fixed_width_prose(&lines.iter().collect::<Vec<_>>(), &mut kinds, &profile, &HashMap::new());
            kinds
        };
        assert_eq!(kinds_of(&["The word lamp has two meanings here: we used it", "for the light, and now for the glass."]), [LineKind::Body; 2]);
        assert_eq!(kinds_of(&["SELECT lamp, price FROM harbor WHERE", "  price > 20 ORDER BY lamp;"]), [LineKind::Code; 2]);
    }

    #[test]
    fn a_listing_in_the_text_font_shows_by_its_shape() {
        let kinds_of = |texts: &[&str]| {
            let lines: Vec<Line> = texts.iter().map(|text| super::super::lines::tests::line_with_text(text)).collect();
            let mut kinds = vec![LineKind::Body; lines.len()];
            mark_listings_by_shape(&lines.iter().collect::<Vec<_>>(), &mut kinds);
            kinds
        };
        let listing = ["The lamp is lit like this:", "fn main() {", "let lamp = light(2);", "}", "Then it burns."];
        assert_eq!(kinds_of(&listing), [LineKind::Body, LineKind::Code, LineKind::Code, LineKind::Code, LineKind::Body]);
        assert_eq!(kinds_of(&["the keeper lights it;", "the boy waits;", "the river goes by;"]), [LineKind::Body; 3]);
    }

    #[test]
    fn letters_in_a_row_are_options_and_an_initial_is_not() {
        let kinds_of = |texts: &[&str]| {
            let lines: Vec<Line> = texts.iter().map(|text| super::super::lines::tests::line_with_text(text)).collect();
            let mut kinds = vec![LineKind::Body; lines.len()];
            mark_lettered_items(&lines.iter().collect::<Vec<_>>(), &mut kinds);
            kinds
        };
        assert_eq!(kinds_of(&["What burns?", "A. Copper", "B. Oil"]), [LineKind::Body, LineKind::ListItem, LineKind::ListItem]);
        assert_eq!(kinds_of(&["The lamp was made by", "A. Keeper of the mill.", "D. Brook lit it."]), [LineKind::Body; 3]);
    }

    #[test]
    fn captions_in_capitals_and_of_an_appendix() {
        assert!(is_figure_caption("FIGURE 2.9 A lamp") && is_table_caption("TABLE 4.1 Lamps") && is_figure_caption("Figure A.1 The mill"));
        assert!(!is_figure_caption("FIGURE A LAMP") && is_figure_caption("Figure 3: red lamp") && !is_figure_caption("Figure 3 shows a lamp"));
    }

    #[test]
    fn list_glyphs_are_stripped_but_numbers_stay() {
        assert_eq!(&"• Web front-end"[list_glyph_length("• Web front-end")..], "Web front-end");
        assert_eq!(&"🔹 What is Drinking Water?"[list_glyph_length("🔹 What is Drinking Water?")..], "What is Drinking Water?");
        assert_eq!(list_glyph_length("1. Bright and near"), 0);
        assert_eq!(list_glyph_length("2 - Caching"), 0);
        assert!(LIST_START.is_match("2 - Caching"));
        assert!(LIST_START.is_match("2.3 The tenant pays") && NUMBERED_ITEM.is_match("4.1.2 Each berth") && list_glyph_length("2.3 The tenant") == 0);
        assert!(!LIST_START.is_match("3.5 inches of rain fell"));
        assert!(LIST_START.is_match("c. Copper lamps") && list_glyph_length("c. Copper lamps") == 0);
        assert!(NOTE_START.is_match("Note: You can"));
    }
}
