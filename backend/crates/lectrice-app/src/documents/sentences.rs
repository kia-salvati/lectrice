//! Where the sentences of a block are.

use std::ops::Range;

use lectrice_domain::{AppError, AppResult, BlockKind, Document, ErrorName, SentenceSplitter, WorkLimits};

const TABLE_ROW_SEPARATOR: char = '\n';
/// A longer text is split piece by piece. A splitter may compare everything in a text with everything else, and a paragraph that never
/// ends or a printed log can be as long as the book. The longest text of the seven real books has 12 000 bytes.
const MAX_SPLIT_BYTES: usize = 20_000;

/// Counts the sentences of a whole document, which has room for only so many.
pub(super) struct SentenceFinder<'a> {
    splitter: &'a dyn SentenceSplitter,
    limits: &'a WorkLimits<'a>,
    room: usize,
}

impl<'a> SentenceFinder<'a> {
    pub fn new(splitter: &'a dyn SentenceSplitter, limits: &'a WorkLimits<'a>) -> Self {
        Self { splitter, limits, room: Document::MAX_SENTENCES }
    }

    /// Byte ranges into the block's `text`, in order. Each row of a table is read by itself, whether its last cell ends in a full stop or
    /// not.
    pub fn find(&mut self, kind: BlockKind, text: &str) -> AppResult<Vec<Range<usize>>> {
        let mut found = Vec::new();
        let separator = |character: char| kind == BlockKind::Table && character == TABLE_ROW_SEPARATOR;
        for part in text.split(separator) {
            let start = part.as_ptr() as usize - text.as_ptr() as usize;
            self.split(part, &mut |range| found.push(start + range.start..start + range.end))?;
        }
        Ok(found)
    }

    fn split(&mut self, text: &str, add: &mut dyn FnMut(Range<usize>)) -> AppResult<()> {
        let mut start = 0;
        while start < text.len() {
            self.limits.check()?;
            let rest = &text[start..];
            let piece = &rest[..rest.floor_char_boundary(MAX_SPLIT_BYTES)];
            let mut sentences = self.splitter.split(piece);
            let end = if piece.len() < rest.len() { leave_cut_sentence(piece, &mut sentences) } else { piece.len() };
            self.room = self.room.checked_sub(sentences.len()).ok_or_else(too_many)?;
            sentences.into_iter().for_each(|range| add(start + range.start..start + range.end));
            start += end;
        }
        Ok(())
    }
}

fn too_many() -> AppError {
    AppError::new(ErrorName::PdfTooComplex).with_detail(format!("more than {} sentences", Document::MAX_SENTENCES))
}

/// Text goes on after `piece`, maybe in its last sentence: that one is left for the next piece. One that is longer than half a piece is
/// no sentence and ends here, between two words. Returns where the next piece starts.
fn leave_cut_sentence(piece: &str, sentences: &mut Vec<Range<usize>>) -> usize {
    let Some(last) = sentences.last_mut() else { return piece.len() };
    if last.start >= piece.len() / 2 {
        let start = last.start;
        sentences.pop();
        return start;
    }
    let cut = piece.rfind(char::is_whitespace).filter(|cut| *cut > last.start).unwrap_or(piece.len());
    last.end = last.end.min(piece[..cut].trim_end().len());
    cut
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use lectrice_domain::{Cancellation, Deadline};

    use super::*;
    use crate::documents::fakes::FakeSplitter;

    /// Splits like the fake one and remembers the longest text it got.
    #[derive(Default)]
    struct Measured(AtomicUsize);

    impl SentenceSplitter for Measured {
        fn split(&self, text: &str) -> Vec<Range<usize>> {
            self.0.fetch_max(text.len(), Ordering::Relaxed);
            FakeSplitter.split(text)
        }
    }

    fn find(kind: BlockKind, text: &str, splitter: &dyn SentenceSplitter) -> AppResult<Vec<String>> {
        let limits = WorkLimits { deadline: &Deadline::never(), cancellation: &Cancellation::default() };
        let found = SentenceFinder::new(splitter, &limits).find(kind, text)?;
        Ok(found.into_iter().map(|range| text[range].to_string()).collect())
    }

    #[test]
    fn a_text_as_long_as_a_book_has_the_same_sentences_piece_by_piece() {
        let sentences: Vec<String> = (0..20_000).map(|index| format!("Line {index} ends hére.")).collect();
        let (text, splitter) = (sentences.join(" "), Measured::default());
        assert_eq!(find(BlockKind::Paragraph, &text, &splitter).unwrap(), sentences);
        assert!(splitter.0.load(Ordering::Relaxed) <= MAX_SPLIT_BYTES);
    }

    #[test]
    fn a_text_without_an_end_is_cut_between_its_words() {
        let words: Vec<String> = (0..30_000).map(|index| format!("wörd{index}")).collect();
        let found = find(BlockKind::Code, &words.join("\n  "), &Measured::default()).unwrap();
        assert!(found.len() > 5 && found.iter().all(|part| part.len() <= MAX_SPLIT_BYTES), "{}", found.len());
        assert_eq!(found.join(" ").split_whitespace().collect::<Vec<_>>(), words, "no word is lost or cut");
        assert_eq!(find(BlockKind::Code, &"ü".repeat(50_000), &FakeSplitter).unwrap().concat(), "ü".repeat(50_000));
        assert!(find(BlockKind::Code, &" ".repeat(50_000), &FakeSplitter).unwrap().is_empty());
    }

    #[test]
    fn a_document_has_room_for_so_many_sentences() {
        let half = "a! ".repeat(Document::MAX_SENTENCES / 2);
        let limits = WorkLimits { deadline: &Deadline::never(), cancellation: &Cancellation::default() };
        let mut finder = SentenceFinder::new(&FakeSplitter, &limits);
        assert_eq!(finder.find(BlockKind::Paragraph, &half).unwrap().len() * 2, Document::MAX_SENTENCES);
        assert!(finder.find(BlockKind::Paragraph, &half).is_ok());
        assert_eq!(finder.find(BlockKind::Paragraph, "a!").unwrap_err().primary(), ErrorName::PdfTooComplex);
    }
}
