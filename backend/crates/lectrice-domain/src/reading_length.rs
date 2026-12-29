//! How long it takes to read something aloud, and how much of a book is left. The numbers of a book are kept beside it, so a list of books
//! can say "3 h left" without opening their texts. Page and phone count with the same numbers (`shared-cases/time-left.json`).

use std::ops::{Add, Sub};

use serde::{Deserialize, Serialize};

use crate::document::{BlockKind, Document, ReadAloud, Sentence};
use crate::ids::SentenceId;
use crate::pauses::{PauseKind, PauseStyle, pauses_in};

const MS_PER_SECOND: f64 = 1_000.0;
/// So many places of a book are counted, evenly spread; between two of them the way is taken as even.
const MARKS: u32 = 200;

/// How long some sentences take to read, whatever the setting of the pauses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingLength {
    /// Of the spoken text.
    pub chars: u64,
    /// The pauses after the sentences, by their kind.
    pub sentence_breaks: u64,
    pub paragraph_breaks: u64,
    pub title_breaks: u64,
}

impl ReadingLength {
    pub fn count(&mut self, sentence: &Sentence, pause: Option<PauseKind>) {
        self.chars += sentence.spoken_text().trim().chars().count() as u64;
        match pause {
            Some(PauseKind::Sentence) => self.sentence_breaks += 1,
            Some(PauseKind::Paragraph) => self.paragraph_breaks += 1,
            Some(PauseKind::Title) => self.title_breaks += 1,
            None => {}
        }
    }

    /// Estimated, at 1x, pauses included.
    pub fn ms(&self, style: PauseStyle) -> u64 {
        let pauses = [(self.sentence_breaks, PauseKind::Sentence), (self.paragraph_breaks, PauseKind::Paragraph), (self.title_breaks, PauseKind::Title)];
        let pauses_ms: u64 = pauses.into_iter().map(|(count, kind)| count * u64::from(style.added_ms(kind))).sum();
        (self.chars as f64 / style.chars_per_second() * MS_PER_SECOND).round() as u64 + pauses_ms
    }

    fn numbers(self) -> [u64; 4] {
        [self.chars, self.sentence_breaks, self.paragraph_breaks, self.title_breaks]
    }

    fn of_numbers([chars, sentence_breaks, paragraph_breaks, title_breaks]: [u64; 4]) -> Self {
        Self { chars, sentence_breaks, paragraph_breaks, title_breaks }
    }

    fn with(self, other: Self, number: impl Fn(u64, u64) -> u64) -> Self {
        let (own, other) = (self.numbers(), other.numbers());
        Self::of_numbers(std::array::from_fn(|index| number(own[index], other[index])))
    }
}

impl Add for ReadingLength {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.with(other, u64::saturating_add)
    }
}

impl Sub for ReadingLength {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self.with(other, u64::saturating_sub)
    }
}

/// A length, apart by what the settings of "read aloud" turn on and off. What is left does so for every setting at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingParts {
    /// Always read.
    pub text: ReadingLength,
    /// "Code example." and "Table.", read as long as code and tables aren't.
    pub cues: ReadingLength,
    /// Code, tables and captions.
    pub skipped: ReadingLength,
    pub footnotes: ReadingLength,
}

impl ReadingParts {
    /// What is read with this setting.
    pub fn read(&self, read_aloud: ReadAloud) -> ReadingLength {
        let read = self.text + if read_aloud.skipped_blocks { self.skipped } else { self.cues };
        if read_aloud.footnotes { read + self.footnotes } else { read }
    }

    fn with(self, other: Self, length: impl Fn(ReadingLength, ReadingLength) -> ReadingLength) -> Self {
        Self {
            text: length(self.text, other.text),
            cues: length(self.cues, other.cues),
            skipped: length(self.skipped, other.skipped),
            footnotes: length(self.footnotes, other.footnotes),
        }
    }
}

/// Where someone is in a book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingProgress {
    /// Nothing more is read after the place, with switches of "read aloud" that lead there: "Code example." is the end of a book for one
    /// listener, the last line of that code for another.
    pub is_finished: bool,
    /// From the start of the sentence at the place.
    pub left: ReadingParts,
}

/// The numbers of a book, kept beside its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookLength {
    /// Of the text that was counted, with the number of its sentences: another text has other numbers.
    cleaner_version: u32,
    sentence_count: u32,
    /// The places at which it is finished, each from the first to the last sentence of a run.
    finished: Vec<(SentenceId, SentenceId)>,
    /// From one mark to the next.
    sentences_per_mark: u32,
    /// What lies before each mark; the last one is behind the whole book.
    marks: Vec<Mark>,
}

/// [`ReadingParts`] as plain numbers in the order of the fields: the file is read for every row of a list.
type Mark = [[u64; 4]; 4];

fn mark_of(parts: ReadingParts) -> Mark {
    [parts.text, parts.cues, parts.skipped, parts.footnotes].map(ReadingLength::numbers)
}

fn parts_of(mark: Mark) -> ReadingParts {
    let [text, cues, skipped, footnotes] = mark.map(ReadingLength::of_numbers);
    ReadingParts { text, cues, skipped, footnotes }
}

impl BookLength {
    pub fn of(document: &Document) -> Self {
        let sentence_count = document.sentence_count();
        let sentences_per_mark = sentence_count.div_ceil(MARKS).max(1);
        let mut between = vec![ReadingParts::default(); sentence_count.div_ceil(sentences_per_mark) as usize];

        let with = |skipped_blocks, footnotes| ReadAloud { skipped_blocks, footnotes };
        // Each part with the pauses it has when it is read.
        for read_aloud in [with(false, false), with(true, false), with(false, true)] {
            let read: Vec<(usize, &Sentence)> = document.read_in_order(read_aloud).collect();
            for (&(block, sentence), pause) in read.iter().zip(pauses_in(&document.blocks, &read)) {
                let block = &document.blocks[block];
                let Some(parts) = between.get_mut((sentence.id.0 / sentences_per_mark) as usize) else { continue };
                let is_text = read_aloud == ReadAloud::default();
                let part = match block.kind {
                    BlockKind::Footnote if read_aloud.footnotes => &mut parts.footnotes,
                    _ if is_text && block.spoken => &mut parts.text,
                    _ if is_text => &mut parts.cues,
                    _ if read_aloud.skipped_blocks && !block.spoken => &mut parts.skipped,
                    _ => continue,
                };
                part.count(sentence, pause);
            }
        }

        let mut before = ReadingParts::default();
        let mut marks = vec![mark_of(before)];
        for parts in between {
            before = before.with(parts, Add::add);
            marks.push(mark_of(before));
        }
        Self { cleaner_version: document.cleaner_version, sentence_count, finished: finished_places(document), sentences_per_mark, marks }
    }

    /// Whether these are the numbers of that text. A file can also be damaged, and then they are of none.
    pub fn belongs_to(&self, cleaner_version: u32, sentence_count: u32) -> bool {
        let is_whole = self.sentences_per_mark > 0
            && self.marks.len() as u64 == u64::from(self.sentence_count.div_ceil(self.sentences_per_mark)) + 1
            && self.marks.is_sorted_by(|before, after| before.iter().flatten().zip(after.iter().flatten()).all(|(before, after)| before <= after));
        is_whole && (self.cleaner_version, self.sentence_count) == (cleaner_version, sentence_count)
    }

    /// `None` is a book that nobody has begun.
    pub fn progress_at(&self, place: Option<SentenceId>) -> ReadingProgress {
        let whole = self.marks.last().copied().map(parts_of).unwrap_or_default();
        let left = whole.with(self.before(place.map_or(0, |id| id.0)), Sub::sub);
        ReadingProgress { is_finished: place.is_some_and(|place| self.is_finished_at(place)), left }
    }

    /// A place behind the text (of an earlier one that was longer) counts as its end.
    fn is_finished_at(&self, place: SentenceId) -> bool {
        let place = place.min(SentenceId(self.sentence_count.saturating_sub(1)));
        self.finished.iter().any(|(first, last)| (*first..=*last).contains(&place))
    }

    /// What lies before a sentence.
    fn before(&self, sentence: u32) -> ReadingParts {
        let sentence = sentence.min(self.sentence_count);
        let (index, inside) = (sentence / self.sentences_per_mark, sentence % self.sentences_per_mark);
        let mark = |index: u32| self.marks.get(index as usize).copied().map(parts_of);
        let Some(before) = mark(index) else { return ReadingParts::default() };
        let Some(after) = mark(index + 1).filter(|_| inside > 0) else { return before };
        let sentences_here = (self.sentence_count - index * self.sentences_per_mark).min(self.sentences_per_mark);
        let share = |number: u64| (number as f64 * f64::from(inside) / f64::from(sentences_here)).round() as u64;
        let way = after.with(before, Sub::sub);
        before.with(way, |before, way| before + ReadingLength::of_numbers(way.numbers().map(share)))
    }
}

/// The places after which nothing is read, with at least one of the settings that read the sentence at the place.
fn finished_places(document: &Document) -> Vec<(SentenceId, SentenceId)> {
    let last_heard = ReadAloud::ALL.map(|read_aloud| {
        let heard = document.read_in_order(read_aloud).filter(|(_, sentence)| !sentence.is_silent());
        (read_aloud, heard.map(|(_, sentence)| sentence.id).max())
    });
    let mut places: Vec<(SentenceId, SentenceId)> = Vec::new();
    for block in &document.blocks {
        // The earliest end for the listeners who hear the block itself, or its cue.
        let end = |hears_block: bool| last_heard.iter().filter(|(read_aloud, _)| read_aloud.includes(block) == hears_block).filter_map(|(_, last)| *last).min();
        let (end_of_block, end_of_cue) = (end(true), end(false));
        let own = block.sentences.iter().map(|sentence| (sentence, end_of_block));
        for (sentence, end) in own.chain(block.cue.iter().map(|cue| (cue, end_of_cue))) {
            if end.is_none_or(|end| sentence.id < end) {
                continue;
            }
            match places.last_mut() {
                Some((_, last)) if last.0.checked_add(1) == Some(sentence.id.0) => *last = sentence.id,
                _ => places.push((sentence.id, sentence.id)),
            }
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::document::Block;
    use crate::pauses::tests::{CaseBlock, document_of, shared_cases};

    const EVERYTHING: ReadAloud = ReadAloud { skipped_blocks: true, footnotes: true };

    #[test]
    fn the_time_that_is_left_is_the_shared_one() {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Cases {
            chars_per_second: HashMap<PauseStyle, f64>,
            cases: Vec<Case>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Case {
            name: String,
            length: ReadingLength,
            pauses: PauseStyle,
            speed_percent: u32,
            seconds: f64,
        }
        let Cases { chars_per_second, cases } = shared_cases("time-left.json");
        assert_eq!(chars_per_second, PauseStyle::ALL.map(|style| (style, style.chars_per_second())).into());
        for Case { name, length, pauses, speed_percent, seconds } in cases {
            let left = length.ms(pauses) as f64 / 10.0 / f64::from(speed_percent);
            assert!((left - seconds).abs() <= 0.01, "{name}: {left}");
        }
    }

    /// A chapter: a title, paragraphs of uneven length, a list, code, a table, a caption, a footnote and an address that nobody reads.
    fn chapter(number: usize) -> Vec<CaseBlock> {
        let block = |kind, sentences: String| CaseBlock { kind, sentences };
        vec![
            block(BlockKind::Heading, "s".into()),
            block(BlockKind::Paragraph, "s".repeat(1 + number % 7)),
            block(BlockKind::ListItem, "s".into()),
            block(BlockKind::ListItem, "ss".into()),
            block(BlockKind::Code, "s".repeat(number % 5)),
            block(BlockKind::Figure, String::new()),
            block(BlockKind::Caption, "s".into()),
            block(BlockKind::Footnote, "ss".into()),
            block(BlockKind::Table, "sss".into()),
            block(BlockKind::Paragraph, "s-s".into()),
        ]
    }

    fn book(chapters: usize) -> Document {
        document_of(&(0..chapters).flat_map(chapter).collect::<Vec<_>>())
    }

    /// Counted sentence by sentence.
    fn left_in(document: &Document, place: u32, read_aloud: ReadAloud) -> ReadingLength {
        let read: Vec<_> = document.read_in_order(read_aloud).collect();
        let mut left = ReadingLength::default();
        for ((_, sentence), pause) in read.iter().zip(pauses_in(&document.blocks, &read)).filter(|((_, sentence), _)| sentence.id.0 >= place) {
            left.count(sentence, pause);
        }
        left
    }

    #[test]
    fn what_is_left_is_within_one_percent_of_a_full_count_with_every_setting() {
        for chapters in [1, 9, 400] {
            let document = book(chapters);
            let length = BookLength::of(&document);
            for read_aloud in [ReadAloud::default(), EVERYTHING, ReadAloud { skipped_blocks: true, footnotes: false }] {
                let whole = left_in(&document, 0, read_aloud).ms(PauseStyle::Natural);
                for place in (0..document.sentence_count()).step_by(chapters.div_ceil(3)) {
                    let left = length.progress_at(Some(SentenceId(place))).left.read(read_aloud).ms(PauseStyle::Natural);
                    let counted = left_in(&document, place, read_aloud).ms(PauseStyle::Natural);
                    assert!(left.abs_diff(counted) * 100 <= whole, "{chapters} chapters, {read_aloud:?}, sentence {place}: {left} instead of {counted}");
                }
            }
            assert!(length.marks.len() <= 201);
        }
    }

    #[test]
    fn a_short_book_is_counted_exactly() {
        let document = book(3);
        let length = BookLength::of(&document);
        for place in 0..document.sentence_count() {
            let left = length.progress_at(Some(SentenceId(place))).left;
            assert_eq!(left.read(ReadAloud::default()), left_in(&document, place, ReadAloud::default()), "sentence {place}");
        }
        assert_eq!(length.progress_at(None), length.progress_at(Some(SentenceId(0))));
    }

    #[test]
    fn a_book_is_finished_at_the_last_sentence_that_is_heard() {
        let block = |kind, sentences: &str| CaseBlock { kind, sentences: sentences.into() };
        let document = document_of(&[block(BlockKind::Paragraph, "ss-"), block(BlockKind::Footnote, "s"), block(BlockKind::Caption, "s")]);
        let finished = |document: &Document, place| BookLength::of(document).progress_at(place).is_finished;
        assert_eq!([None, Some(0), Some(1), Some(2), Some(4)].map(|id| finished(&document, id.map(SentenceId))), [false, false, true, true, true]);

        let with_a_cue = document_of(&[block(BlockKind::Paragraph, "s"), block(BlockKind::Code, "s")]);
        assert_eq!([0, 1, 2].map(|id| finished(&with_a_cue, Some(SentenceId(id)))), [false, true, true]);
        let silent = document_of(&[block(BlockKind::Paragraph, "-")]);
        assert!(!finished(&silent, Some(SentenceId(0))), "there is nothing to finish");
        assert!(finished(&document, Some(SentenceId(99))), "a place of a longer text before");
        assert!(!finished(&Document { blocks: Vec::new(), ..silent }, None));
    }

    /// The places at which it is finished. At the last sentence of every setting it is, and only that sentence is left.
    fn finished_in(document: &Document) -> Vec<u32> {
        let length = BookLength::of(document);
        for read_aloud in ReadAloud::ALL {
            let (_, last) = document.read_in_order(read_aloud).filter(|(_, sentence)| !sentence.is_silent()).last().unwrap();
            let progress = length.progress_at(Some(last.id));
            assert!(progress.is_finished, "{read_aloud:?}: not finished at the last sentence, {}", last.id.0);
            assert_eq!(progress.left.read(read_aloud).chars, last.spoken_text().chars().count() as u64, "{read_aloud:?}");
        }
        (0..document.sentence_count()).filter(|id| length.progress_at(Some(SentenceId(*id))).is_finished).collect()
    }

    /// Whoever hears a book to its end has finished it, whatever it ends in, and whoever is in the middle of its last listing or of its notes
    /// has not. The place says which switches are on: nobody comes to a footnote without them.
    #[test]
    fn a_book_is_finished_where_its_listener_hears_the_last_sentence_whatever_it_ends_in() {
        use BlockKind::{Caption, Code, Figure, Footnote, ListItem, Paragraph, Table};
        type End = (&'static [(BlockKind, &'static str)], &'static [u32]);
        let ends: [End; 12] = [
            (&[], &[1]),
            (&[(Code, "sss")], &[4, 5]),
            (&[(Table, "ss-")], &[3, 4, 5]),
            (&[(Code, "-")], &[1, 2, 3]),
            (&[(Caption, "ss")], &[1, 3]),
            (&[(Footnote, "s"), (Footnote, "ss"), (Footnote, "s")], &[1, 5]),
            (&[(Figure, "")], &[1]),
            (&[(Figure, ""), (Caption, "s"), (Footnote, "ss")], &[1, 2, 4]),
            (&[(Code, "ss"), (Caption, "s"), (Footnote, "ss")], &[4, 5, 7]),
            (&[(Footnote, "ss"), (Table, "ss")], &[5, 6]),
            (&[(Code, "s"), (Code, "ss"), (Paragraph, "-")], &[5, 6, 7]),
            (&[(Footnote, "ss"), (ListItem, "s")], &[4]),
        ];
        for (end, finished) in ends {
            let blocks: Vec<_> = [(Paragraph, "ss")].iter().chain(end).map(|&(kind, sentences)| CaseBlock { kind, sentences: sentences.into() }).collect();
            assert_eq!(finished_in(&document_of(&blocks)), finished, "{end:?}");
        }
    }

    /// Such as a copyright page or an index: read only with "Read code & tables aloud".
    #[test]
    fn a_book_that_ends_in_skipped_pages_is_finished_before_them_and_at_their_end() {
        let paragraph = |sentences: &str| CaseBlock { kind: BlockKind::Paragraph, sentences: sentences.into() };
        let mut document = document_of(&[paragraph("ss"), paragraph("sss")]);
        document.blocks[1].spoken = false;
        assert_eq!(finished_in(&document), [1, 4]);
    }

    #[test]
    fn numbers_of_another_text_or_of_a_damaged_file_are_not_used() {
        let length = BookLength::of(&book(30));
        let (version, count) = (length.cleaner_version, length.sentence_count);
        assert!(length.belongs_to(version, count));
        assert!(!length.belongs_to(version + 1, count) && !length.belongs_to(version, count + 1));

        let damaged = |change: fn(&mut BookLength)| {
            let mut length = length.clone();
            change(&mut length);
            length
        };
        for damaged in [
            damaged(|length| length.sentences_per_mark = 0),
            damaged(|length| length.sentences_per_mark += 1),
            damaged(|length| length.marks.truncate(3)),
            damaged(|length| length.marks[5][0][0] = u64::MAX),
        ] {
            assert!(!damaged.belongs_to(version, count));
        }
        let saved: BookLength = serde_json::from_slice(&serde_json::to_vec(&length).unwrap()).unwrap();
        assert_eq!(saved, length);
    }

    /// Sentence numbers in a damaged text can be anything.
    #[test]
    fn a_text_with_wrong_sentence_numbers_is_counted_as_far_as_it_goes() {
        let mut document = book(2);
        let last: &mut Block = document.blocks.last_mut().unwrap();
        last.sentences[0].id = SentenceId(u32::MAX);
        let length = BookLength::of(&document);
        assert!(length.belongs_to(document.cleaner_version, document.sentence_count()));
        assert!(length.progress_at(Some(SentenceId(u32::MAX))).left == ReadingParts::default());
    }
}
