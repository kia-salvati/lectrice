use lectrice_domain::{BoundingBox, TextRun};

use super::cell_borders::CellBorders;

/// PDFium reports a line-end hyphen as this control char (and removes the line break after it).
const PDFIUM_HYPHEN_MARKER: u32 = 0x02;
const SIZE_TOLERANCE: f32 = 0.05;
/// Baselines closer than this share a run.
const BASELINE_TOLERANCE: f32 = 0.5;
/// A gap wider than this share of the font size starts a new run, so the cleaner sees word gaps
/// that have no space char and the gaps between table cells.
const RUN_GAP_RATIO: f32 = 0.25;
/// After a space a wider gap is normal, but one wider than this share of the font size separates
/// table cells or columns (PDFium puts a single space there).
const CELL_GAP_RATIO: f32 = 1.2;
/// A char may start slightly left of the previous char's right edge (kerning).
const OVERLAP_TOLERANCE_RATIO: f32 = 0.3;

/// PDFium leaves out the space after a wide letter (`window` before `feather`) when the words are set close together. A gap of at
/// least this share of the font size, and wider by [`MIN_EXTRA_WORD_GAP_RATIO`] than the gaps between the run's letters, is a space.
const MIN_WORD_GAP_RATIO: f32 = 0.17;

/// Letters of one word touch, give or take this share of the font size. A line drawn in a wider space stands between two cells.
const MIN_BORDER_GAP_RATIO: f32 = 0.1;

/// A space char is none when the letter after it starts at most this share of the font size after the space and the letter before.
const MAX_NO_SPACE_RATIO: f32 = 0.03;

/// The letters of a ligature glyph all start at one place.
const SAME_GLYPH_TOLERANCE: f32 = 0.01;

/// A rough advance for slanted chars, whose upright boxes say nothing about it.
const SLANTED_CHAR_WIDTH_RATIO: f32 = 0.5;
/// How much wider than usual a gap may be inside a slanted run (the char width is only a guess).
const SLANTED_GAP_RATIO: f32 = 1.2;

/// A heading with this many spaced letters is not a row of single letters by chance.
const MIN_SPACED_LETTERS: usize = 5;
/// Between spaced words the gap is this many times the one between their letters…
const SPACED_WORD_GAP_FACTOR: f32 = 1.5;
/// …and wider by at least this share of the font size.
const MIN_EXTRA_WORD_GAP_RATIO: f32 = 0.15;

/// A raised or lowered piece is at most this share of the size of the line it stands in…
const MAX_SCRIPT_SIZE_RATIO: f32 = 0.85;
/// …and its baseline at most this share of that size away.
const MAX_SCRIPT_SHIFT_RATIO: f32 = 0.8;
/// How far a piece may reach over the letters beside its gap, as a share of the line's size.
const SCRIPT_OVERLAP_RATIO: f32 = 0.15;
/// A page has few such pieces; with more it is no prose page, and nothing is moved.
const MAX_SCRIPTS_PER_PAGE: usize = 500;
const MAX_COMPARED_RUNS: usize = 5_000;

const HIGH_SURROGATES: std::ops::RangeInclusive<u32> = 0xD800..=0xDBFF;
const LOW_SURROGATES: std::ops::RangeInclusive<u32> = 0xDC00..=0xDFFF;
const SUPPLEMENTARY_BASE: u32 = 0x10000;
const SURROGATE_BITS: u32 = 10;

/// What the run builder needs to know about one PDFium char.
#[derive(Debug, Clone, PartialEq)]
pub struct CharInfo {
    pub unicode: u32,
    pub generated: bool,
    pub hyphen: bool,
    pub font_name: String,
    pub font_size: f32,
    /// Place on the upright page.
    pub bounds: BoundingBox,
    pub baseline: f32,
    /// Where a char that isn't upright sits along its own line; runs are built from this instead of `bounds`.
    pub slanted: Option<SlantedPlace>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlantedPlace {
    pub left: f32,
    pub baseline: f32,
}

impl CharInfo {
    /// The char's extent along its own line.
    fn line_left(&self) -> f32 {
        self.slanted.map_or(self.bounds.left, |place| place.left)
    }

    fn line_right(&self) -> f32 {
        self.slanted.map_or(self.bounds.right, |place| place.left + self.font_size * SLANTED_CHAR_WIDTH_RATIO)
    }

    fn line_baseline(&self) -> f32 {
        self.slanted.map_or(self.baseline, |place| place.baseline)
    }
}

/// A run being built, with its place along its own line.
struct OpenRun {
    run: TextRun,
    last_left: f32,
    line_right: f32,
    line_baseline: f32,
    /// The gap before each visible char but the first.
    gaps: Vec<f32>,
    /// The PDF itself has a space char in the run; PDFium's own ones only stand for gaps.
    has_real_space: bool,
    /// Where the PDF's own space starts that came last.
    space_left: Option<f32>,
    letters: Vec<Letter>,
}

/// Where a visible char of a run is, in its text and on its line.
#[derive(Clone, Copy)]
struct Letter {
    at: usize,
    left: f32,
    right: f32,
}

struct FinishedRun {
    run: TextRun,
    letters: Vec<Letter>,
}

/// Groups the chars of one page into [`TextRun`]s: same font, size and baseline, no visible gap and no border of a table between them.
pub struct RunBuilder<'a> {
    pdf_page: u32,
    borders: &'a CellBorders,
    runs: Vec<FinishedRun>,
    current: Option<OpenRun>,
    /// PDFium reports a char outside the BMP (book D's `𝐦`, emoji) as two UTF-16 surrogate chars.
    high_surrogate: Option<u32>,
}

impl<'a> RunBuilder<'a> {
    pub fn new(pdf_page: u32, borders: &'a CellBorders) -> Self {
        Self { pdf_page, borders, runs: Vec::new(), current: None, high_surrogate: None }
    }

    pub fn push(&mut self, mut char_info: CharInfo) {
        let unicode = char_info.unicode;
        if HIGH_SURROGATES.contains(&unicode) {
            self.high_surrogate = Some(unicode);
            return;
        }
        if let Some(high) = self.high_surrogate.take()
            && LOW_SURROGATES.contains(&unicode)
        {
            char_info.unicode = SUPPLEMENTARY_BASE + ((high - HIGH_SURROGATES.start()) << SURROGATE_BITS) + (unicode - LOW_SURROGATES.start());
        }
        let Some(character) = char::from_u32(char_info.unicode) else { return };
        if character == '\r' || character == '\n' {
            self.close();
            return;
        }
        if character.is_whitespace() {
            self.push_space(&char_info);
            return;
        }
        if char_info.unicode == PDFIUM_HYPHEN_MARKER || char_info.hyphen {
            self.push_line_end_hyphen(&char_info);
            return;
        }
        if character.is_control() || char_info.generated {
            return;
        }
        self.push_visible(character, char_info);
    }

    pub fn finish(mut self) -> Vec<TextRun> {
        self.close();
        put_scripts_in_place(self.runs)
    }

    fn push_space(&mut self, char_info: &CharInfo) {
        if let Some(open) = self.current.as_mut() {
            open.has_real_space |= !char_info.generated;
            open.space_left = (!char_info.generated).then(|| char_info.line_left());
            if !open.run.text.ends_with(' ') {
                open.run.text.push(' ');
            }
        }
    }

    fn push_line_end_hyphen(&mut self, char_info: &CharInfo) {
        if self.current.is_none() {
            self.start('-', char_info.clone());
        } else if let Some(open) = self.current.as_mut() {
            open.run.text.push('-');
            open.run.bbox.right = open.run.bbox.right.max(char_info.bounds.right);
        }
        if let Some(open) = self.current.as_mut() {
            open.run.line_end_hyphen = true;
        }
        self.close();
    }

    fn push_visible(&mut self, character: char, char_info: CharInfo) {
        let continues = self.current.as_ref().is_some_and(|open| continues_run(open, &char_info) && !is_next_cell(open, &char_info, self.borders));
        if !continues {
            self.close();
            self.start(character, char_info);
            return;
        }
        if let Some(open) = self.current.as_mut() {
            open.gaps.push(char_info.line_left() - open.line_right);
            open.last_left = char_info.line_left();
            open.line_right = open.line_right.max(char_info.line_right());
            let run = &mut open.run;
            // Ghostscript pulls two kerned letters of a word together with a space of no width between them.
            let no_width = run.font_size * MAX_NO_SPACE_RATIO;
            let is_no_space = open.space_left.take().is_some_and(|space| char_info.line_left() - space <= no_width);
            let is_in_a_word = character.is_lowercase() && run.text.trim_end().ends_with(char::is_lowercase);
            if is_no_space && is_in_a_word && open.gaps.last().is_some_and(|gap| *gap <= no_width) {
                run.text.truncate(run.text.trim_end().len());
            }
            open.letters.push(Letter { at: run.text.len(), left: char_info.line_left(), right: char_info.line_right() });
            run.text.push(character);
            run.bbox = run.bbox.union(char_info.bounds);
        }
    }

    fn start(&mut self, character: char, char_info: CharInfo) {
        let (last_left, line_right, line_baseline) = (char_info.line_left(), char_info.line_right(), char_info.line_baseline());
        let letters = vec![Letter { at: 0, left: last_left, right: line_right }];
        let run = TextRun {
            pdf_page: self.pdf_page,
            text: character.to_string(),
            font_name: char_info.font_name,
            font_size: char_info.font_size,
            bbox: char_info.bounds,
            baseline: char_info.baseline,
            line_end_hyphen: false,
            slanted: char_info.slanted.is_some(),
        };
        self.current = Some(OpenRun { run, last_left, line_right, line_baseline, gaps: Vec::new(), has_real_space: false, space_left: None, letters });
    }

    /// A space at the run's end stays: the next run may follow so closely that its gap alone wouldn't show one.
    fn close(&mut self) {
        if let Some(OpenRun { mut run, gaps, has_real_space, mut letters, .. }) = self.current.take()
            && !run.text.trim().is_empty()
        {
            if let Some(words) = (!has_real_space).then(|| join_spaced_letters(&run.text, &gaps, run.font_size)).flatten() {
                run.text = words;
                letters.clear();
            } else if !run.slanted {
                add_missing_spaces(&mut run, &mut letters, &gaps);
            }
            self.runs.push(FinishedRun { run, letters });
        }
    }
}

/// Browsers draw powers, indexes and note marks apart from their line, whose own run reaches over the gap they stand in
/// (`between 0 and 2   − 1` and, later, `32`). Such a run is cut at the gap and the piece put there.
fn put_scripts_in_place(runs: Vec<FinishedRun>) -> Vec<TextRun> {
    let unchanged = |runs: Vec<FinishedRun>| runs.into_iter().map(|finished| finished.run).collect();
    if runs.len() > MAX_COMPARED_RUNS {
        return unchanged(runs);
    }
    let mut places: Vec<(usize, usize, usize)> = Vec::new();
    for (script, small) in runs.iter().enumerate() {
        let shift = |host: usize| (small.run.baseline - runs[host].run.baseline).abs();
        let hosts = (0..runs.len()).filter(|host| *host != script).filter_map(|host| Some((host, gap_for(&runs[host], &small.run)?)));
        if let Some((host, at)) = hosts.min_by(|one, other| shift(one.0).total_cmp(&shift(other.0))) {
            places.push((host, at, script));
        }
        if places.len() > MAX_SCRIPTS_PER_PAGE {
            return unchanged(runs);
        }
    }
    // A piece that stands in another line itself is no line for a third one.
    let moved: Vec<usize> = places.iter().map(|(_, _, script)| *script).collect();
    places.retain(|(host, ..)| !moved.contains(host));
    places.sort_unstable();
    let mut pending = places.iter().peekable();
    let is_placed = |index: usize| places.iter().any(|(_, _, script)| *script == index);
    let mut ordered = Vec::with_capacity(runs.len() + places.len());
    for (index, finished) in runs.iter().enumerate() {
        if is_placed(index) {
            continue;
        }
        let mut from = 0;
        while let Some((_, at, script)) = pending.next_if(|(host, ..)| *host == index) {
            ordered.extend(part_of(finished, from, *at));
            ordered.push(runs[*script].run.clone());
            from = *at;
        }
        if from == 0 { ordered.push(finished.run.clone()) } else { ordered.extend(part_of(finished, from, finished.run.text.len())) }
    }
    ordered
}

/// The byte of `host` before which the raised or lowered `small` stands, when it stands in a gap of it.
fn gap_for(host: &FinishedRun, small: &TextRun) -> Option<usize> {
    let run = &host.run;
    let shift = (small.baseline - run.baseline).abs();
    let is_script = small.font_size <= run.font_size * MAX_SCRIPT_SIZE_RATIO && shift <= run.font_size * MAX_SCRIPT_SHIFT_RATIO;
    if !is_script || run.slanted || small.slanted || small.bbox.left <= run.bbox.left || small.bbox.right >= run.bbox.right {
        return None;
    }
    let overlap = run.font_size * SCRIPT_OVERLAP_RATIO;
    let next = host.letters.partition_point(|letter| letter.left < small.bbox.left);
    let (before, after) = (host.letters.get(next.checked_sub(1)?)?, host.letters.get(next)?);
    (before.right <= small.bbox.left + overlap && after.left >= small.bbox.right - overlap).then_some(after.at)
}

/// The host's text from byte `from` to byte `to` as a run of its own.
fn part_of(host: &FinishedRun, from: usize, to: usize) -> Option<TextRun> {
    let inside = || host.letters.iter().filter(|letter| (from..to).contains(&letter.at));
    let left = inside().map(|letter| letter.left).reduce(f32::min)?;
    let right = inside().map(|letter| letter.right).fold(left, f32::max);
    let is_last = to == host.run.text.len();
    let text = host.run.text.get(from..to)?;
    Some(TextRun {
        // The gap held the piece: a space there is none of the text, unless words follow.
        text: if is_last { text.to_string() } else { text.trim_end().to_string() },
        bbox: BoundingBox { left, right, ..host.run.bbox },
        line_end_hyphen: host.run.line_end_hyphen && is_last,
        ..host.run.clone()
    })
}

/// Puts a space where only the gap shows that a word ends.
fn add_missing_spaces(run: &mut TextRun, letters: &mut [Letter], gaps: &[f32]) {
    if gaps.iter().all(|gap| *gap < run.font_size * MIN_WORD_GAP_RATIO) {
        return;
    }
    let mut sorted = gaps.to_vec();
    sorted.sort_by(f32::total_cmp);
    let letter_gap = sorted[sorted.len() / 2];
    let word_gap = (run.font_size * MIN_WORD_GAP_RATIO).max(letter_gap + run.font_size * MIN_EXTRA_WORD_GAP_RATIO);
    let mut text = String::with_capacity(run.text.len());
    let mut copied = 0;
    for (letter, gap) in letters.iter_mut().skip(1).zip(gaps) {
        text.push_str(&run.text[copied..letter.at]);
        copied = letter.at;
        if *gap >= word_gap && !text.ends_with(' ') {
            text.push(' ');
        }
        letter.at = text.len();
    }
    text.push_str(&run.text[copied..]);
    run.text = text;
}

/// `T H E  L A M P` set with wide letter spacing, as words. Only the gaps tell where a word ends.
fn join_spaced_letters(text: &str, gaps: &[f32], font_size: f32) -> Option<String> {
    let letters: Vec<&str> = text.split_whitespace().collect();
    if letters.len() < MIN_SPACED_LETTERS || letters.len() != gaps.len() + 1 || letters.iter().any(|letter| letter.chars().count() != 1) {
        return None;
    }
    let mut sorted = gaps.to_vec();
    sorted.sort_by(f32::total_cmp);
    let letter_gap = sorted[sorted.len() / 2];
    let word_gap = (letter_gap * SPACED_WORD_GAP_FACTOR).max(letter_gap + font_size * MIN_EXTRA_WORD_GAP_RATIO);
    let mut words = String::from(letters[0]);
    for (letter, gap) in letters[1..].iter().zip(gaps) {
        if *gap >= word_gap {
            words.push(' ');
        }
        words.push_str(letter);
    }
    Some(words)
}

fn continues_run(open: &OpenRun, char_info: &CharInfo) -> bool {
    let run = &open.run;
    let same_direction = run.slanted == char_info.slanted.is_some();
    let same_style = run.font_name == char_info.font_name && (run.font_size - char_info.font_size).abs() < SIZE_TOLERANCE;
    let same_baseline = (open.line_baseline - char_info.line_baseline()).abs() < BASELINE_TOLERANCE;
    let gap = char_info.line_left() - open.line_right;
    let gap_ratio = match () {
        () if run.slanted => SLANTED_GAP_RATIO,
        () if run.text.ends_with(' ') => CELL_GAP_RATIO,
        () => RUN_GAP_RATIO,
    };
    let gap_allowed = run.font_size * gap_ratio;
    let overlap_allowed = run.font_size * if run.slanted { SLANTED_CHAR_WIDTH_RATIO } else { OVERLAP_TOLERANCE_RATIO };
    let same_glyph = (char_info.line_left() - open.last_left).abs() < SAME_GLYPH_TOLERANCE && !run.text.ends_with(' ');
    let adjacent = same_glyph || (gap >= -overlap_allowed && gap <= gap_allowed);
    same_direction && same_style && same_baseline && adjacent
}

/// Whether a border of a table is drawn in the space before the char.
fn is_next_cell(open: &OpenRun, char_info: &CharInfo, borders: &CellBorders) -> bool {
    let (left, right, size) = (open.line_right, char_info.line_left(), open.run.font_size);
    !open.run.slanted && right - left >= size * MIN_BORDER_GAP_RATIO && borders.stand_between(left, right, open.line_baseline, size)
}

/// Subset fonts are named like `DZPUDC+CrimsonText-Roman`; the prefix carries no meaning.
pub fn strip_subset_prefix(font_name: &str) -> &str {
    match font_name.split_once('+') {
        Some((prefix, rest)) if prefix.len() == 6 && prefix.bytes().all(|byte| byte.is_ascii_uppercase()) => rest,
        _ => font_name,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use lectrice_domain::{GraphicKind, PageGraphic};

    use super::*;

    static NO_BORDERS: LazyLock<CellBorders> = LazyLock::new(CellBorders::default);

    fn char_at(character: char, left: f32, baseline: f32) -> CharInfo {
        CharInfo {
            unicode: character as u32,
            generated: false,
            hyphen: false,
            font_name: "Body".into(),
            font_size: 10.0,
            bounds: BoundingBox { left, bottom: baseline - 2.0, right: left + 5.0, top: baseline + 8.0 },
            baseline,
            slanted: None,
        }
    }

    fn texts(runs: &[TextRun]) -> Vec<&str> {
        runs.iter().map(|run| run.text.as_str()).collect()
    }

    #[test]
    fn adjacent_chars_form_one_run_with_spaces_kept_inside() {
        let mut builder = RunBuilder::new(1, &NO_BORDERS);
        builder.push(char_at('a', 0.0, 100.0));
        builder.push(char_at(' ', 5.0, 100.0));
        builder.push(char_at('b', 12.0, 100.0));
        builder.push(char_at(' ', 17.0, 100.0));
        assert_eq!(texts(&builder.finish()), ["a b "]);
    }

    #[test]
    fn the_letters_of_a_ligature_stay_in_the_word() {
        let mut builder = RunBuilder::new(1, &NO_BORDERS);
        builder.push(char_at('o', 0.0, 100.0));
        for letter in "ffi".chars() {
            builder.push(char_at(letter, 5.0, 100.0));
        }
        builder.push(char_at('c', 10.0, 100.0));
        assert_eq!(texts(&builder.finish()), ["offic"]);
    }

    #[test]
    fn a_cell_wide_gap_after_a_space_starts_a_new_run() {
        let mut builder = RunBuilder::new(1, &NO_BORDERS);
        builder.push(char_at('a', 0.0, 100.0));
        builder.push(char_at(' ', 5.0, 100.0));
        builder.push(char_at('b', 40.0, 100.0));
        assert_eq!(texts(&builder.finish()), ["a ", "b"]);
    }

    #[test]
    fn a_line_drawn_in_the_space_between_two_words_parts_them() {
        let texts_with = |line_at: f32| {
            let bbox = BoundingBox { left: line_at, bottom: 90.0, right: line_at + 0.5, top: 115.0 };
            let borders = CellBorders::of(&[PageGraphic { pdf_page: 1, kind: GraphicKind::Straight, bbox }]);
            let mut builder = RunBuilder::new(1, &borders);
            for (letter, left) in [('a', 0.0), ('b', 5.0), (' ', 10.0), ('c', 17.0), ('d', 22.0)] {
                builder.push(char_at(letter, left, 100.0));
            }
            texts(&builder.finish()).into_iter().map(String::from).collect::<Vec<_>>()
        };
        assert_eq!(texts_with(13.0), ["ab ", "cd"]);
        assert_eq!(texts_with(5.0), ["ab cd"], "a line through a word");
    }

    #[test]
    fn a_power_drawn_after_its_line_goes_into_its_gap() {
        let mut builder = RunBuilder::new(1, &NO_BORDERS);
        for (letter, left) in [('a', 0.0), ('2', 6.0), (' ', 11.0), ('b', 21.0)] {
            builder.push(char_at(letter, left, 100.0));
        }
        let power = CharInfo { font_size: 7.0, bounds: BoundingBox { left: 11.2, bottom: 102.0, right: 19.0, top: 110.0 }, ..char_at('8', 11.2, 104.0) };
        builder.push(power);
        let runs = builder.finish();
        assert_eq!(texts(&runs), ["a2", "8", "b"]);
        assert_eq!((runs[0].bbox.right, runs[2].bbox.left), (11.0, 21.0));
    }

    #[test]
    fn a_gap_as_wide_as_a_space_is_one_though_the_pdf_library_reports_none() {
        let text_of = |lefts: &[f32]| {
            let mut builder = RunBuilder::new(1, &NO_BORDERS);
            "lamplit".chars().zip(lefts).for_each(|(letter, left)| builder.push(char_at(letter, *left, 100.0)));
            texts(&builder.finish()).concat()
        };
        assert_eq!(text_of(&[0.0, 5.0, 10.0, 15.0, 22.2, 27.2, 32.2]), "lamp lit");
        assert_eq!(text_of(&[0.0, 5.0, 10.0, 15.0, 20.9, 25.9, 30.9]), "lamplit", "kerning");
        assert_eq!(text_of(&[0.0, 7.0, 14.0, 21.0, 28.0, 35.0, 42.0]), "lamplit", "spaced letters of one word");
    }

    #[test]
    fn a_space_of_no_width_inside_a_word_is_none() {
        let text_of = |after_space: f32| {
            let mut builder = RunBuilder::new(1, &NO_BORDERS);
            for (letter, left) in [('l', 0.0), ('a', 5.0), (' ', 9.8), ('m', 9.8 + after_space), ('p', 14.8 + after_space)] {
                builder.push(char_at(letter, left, 100.0));
            }
            texts(&builder.finish()).concat()
        };
        assert_eq!((text_of(0.1), text_of(2.5)), ("lamp".into(), "la mp".into()));
    }

    #[test]
    fn widely_spaced_letters_are_words_again() {
        let spaced = |generated: bool| {
            let mut builder = RunBuilder::new(1, &NO_BORDERS);
            for (letter, left) in "THELAMP".chars().zip([0.0, 9.0, 18.0, 31.0, 40.0, 49.0, 58.0]) {
                if left > 0.0 {
                    builder.push(CharInfo { generated, ..char_at(' ', left, 100.0) });
                }
                builder.push(char_at(letter, left, 100.0));
            }
            texts(&builder.finish()).concat()
        };
        assert_eq!(spaced(true), "THE LAMP");
        assert_eq!(spaced(false), "T H E L A M P", "letters with spaces of their own stay apart");
    }

    #[test]
    fn hyphen_marker_becomes_ascii_hyphen_and_flags_the_run() {
        let mut builder = RunBuilder::new(9, &NO_BORDERS);
        builder.push(char_at('u', 0.0, 100.0));
        builder.push(CharInfo { unicode: PDFIUM_HYPHEN_MARKER, hyphen: true, ..char_at('-', 5.0, 100.0) });
        builder.push(char_at('n', 0.0, 88.0));
        let runs = builder.finish();
        assert_eq!(texts(&runs), ["u-", "n"]);
        assert!(runs[0].line_end_hyphen);
        assert!(!runs[1].line_end_hyphen);
    }

    #[test]
    fn a_new_baseline_a_wide_gap_or_a_line_break_starts_a_new_run() {
        let mut builder = RunBuilder::new(1, &NO_BORDERS);
        builder.push(char_at('a', 0.0, 100.0));
        builder.push(char_at('b', 40.0, 100.0));
        builder.push(char_at('c', 45.0, 103.0));
        builder.push(CharInfo { generated: true, ..char_at('\n', 50.0, 103.0) });
        builder.push(char_at('d', 50.0, 103.0));
        assert_eq!(texts(&builder.finish()), ["a", "b", "c", "d"]);
    }

    #[test]
    fn slanted_chars_join_along_their_own_line() {
        let mut builder = RunBuilder::new(1, &NO_BORDERS);
        for (index, character) in "DRAFT".chars().enumerate() {
            let step = index as f32 * 7.0;
            builder.push(CharInfo { slanted: Some(SlantedPlace { left: step, baseline: 3.0 }), ..char_at(character, step, 100.0 + step) });
        }
        builder.push(char_at('x', 35.0, 135.0));
        let runs = builder.finish();
        assert_eq!(texts(&runs), ["DRAFT", "x"]);
        assert!(runs[0].slanted && !runs[1].slanted);
        assert_eq!((runs[0].bbox.bottom, runs[0].bbox.top), (98.0, 136.0));
    }

    #[test]
    fn surrogate_pairs_become_one_char() {
        let mut builder = RunBuilder::new(56, &NO_BORDERS);
        builder.push(CharInfo { unicode: 0xD835, ..char_at('x', 0.0, 100.0) });
        builder.push(CharInfo { unicode: 0xDC26, ..char_at('x', 0.0, 100.0) });
        assert_eq!(texts(&builder.finish()), ["𝐦"]);
    }

    #[test]
    fn subset_prefix_is_removed_only_when_it_looks_like_one() {
        assert_eq!(strip_subset_prefix("DZPUDC+CrimsonText-Roman"), "CrimsonText-Roman");
        assert_eq!(strip_subset_prefix("CourierNew,Bold"), "CourierNew,Bold");
        assert_eq!(strip_subset_prefix("A+B"), "A+B");
    }
}
