use std::ops::Range;

use lectrice_domain::cleaning::{build_toc, say_powers};
use lectrice_domain::{
    AppResult, Block, BlockId, CleanedBlock, CleanedDocument, Document, DocumentId, Sentence, SentenceId, SentenceSplitter, TextSpan, WorkLimits, book_title,
};

use super::sentences::SentenceFinder;

/// What a document is besides its cleaned content.
pub(crate) struct DocumentOrigin<'a> {
    pub id: &'a DocumentId,
    pub source_file_name: &'a str,
    pub cleaner_version: u32,
}

/// Splits every cleaned block into sentences and numbers blocks and sentences from 0 without gaps
/// (a block's sentences first, then its cue). Fails only at a limit: the work's, or `PdfTooComplex` with too many sentences.
pub(crate) fn build_document(
    origin: DocumentOrigin<'_>,
    cleaned: CleanedDocument,
    splitter: &dyn SentenceSplitter,
    limits: &WorkLimits<'_>,
) -> AppResult<Document> {
    let mut finder = SentenceFinder::new(splitter, limits);
    let mut next_sentence_id = 0;
    let blocks = cleaned
        .blocks
        .iter()
        .filter(|block| block.figure.is_some() || block.spans.iter().any(|span| !span.text.trim().is_empty()))
        .zip(0..)
        .map(|(block, id)| build_block(id, block, &mut finder, &mut next_sentence_id))
        .collect::<AppResult<Vec<_>>>()?;
    let toc = build_toc(&cleaned.outline, &cleaned.chapters, &blocks, limits)?;
    Ok(Document {
        id: origin.id.clone(),
        title: book_title(cleaned.title.as_deref(), origin.source_file_name),
        source_file_name: origin.source_file_name.to_string(),
        page_count: cleaned.page_count,
        cleaner_version: origin.cleaner_version,
        pages: cleaned.pages,
        toc,
        blocks,
    })
}

/// A span's place in the block's joined text.
struct PlacedSpan {
    range: Range<usize>,
    page_index: u32,
    spoken: bool,
}

fn place_spans(spans: &[TextSpan]) -> (String, Vec<PlacedSpan>) {
    let mut text = String::new();
    let mut placed = Vec::with_capacity(spans.len());
    for span in spans {
        let start = text.len();
        text.push_str(&span.text);
        placed.push(PlacedSpan { range: start..text.len(), page_index: span.page_index, spoken: span.spoken });
    }
    (text, placed)
}

/// Walks through the spans of a block along with its sentences: both go from the start to the end, and a paragraph can hold thousands of
/// each.
struct SpanWalk<'a> {
    /// Those that end after the start of the sentence before.
    left: &'a [PlacedSpan],
}

impl<'a> SpanWalk<'a> {
    /// The spans that `range` has a part of, and the page it starts on.
    fn spans_of(&mut self, range: &Range<usize>) -> (&'a [PlacedSpan], Option<u32>) {
        let passed = self.left.iter().take_while(|span| span.range.end <= range.start).count();
        self.left = &self.left[passed..];
        let overlapping = self.left.iter().take_while(|span| span.range.start < range.end).count();
        (&self.left[..overlapping], self.left.first().map(|span| span.page_index))
    }
}

fn build_block(id: BlockId, block: &CleanedBlock, finder: &mut SentenceFinder<'_>, next_sentence_id: &mut u32) -> AppResult<Block> {
    let (text, spans) = place_spans(&block.spans);
    let mut walk = SpanWalk { left: &spans };
    let sentences =
        finder.find(block.kind, &text)?.into_iter().filter_map(|range| build_sentence(&text, &mut walk, range, block.page_index, next_sentence_id)).collect();
    let cue =
        block.kind.cue_text().map(|cue| Sentence { id: take_id(next_sentence_id), text: cue.to_string(), page_index: block.page_index, speech_text: None });
    let spoken = block.kind.is_spoken_by_default();
    Ok(Block {
        id,
        kind: block.kind,
        level: block.level,
        page_index: block.page_index,
        spoken,
        text: (!spoken && block.figure.is_none()).then_some(text),
        sentences,
        cue,
        image: None,
    })
}

fn build_sentence(text: &str, spans: &mut SpanWalk<'_>, range: Range<usize>, block_page: u32, next_sentence_id: &mut u32) -> Option<Sentence> {
    let shown = text.get(range.clone())?;
    let (spans, page_index) = spans.spans_of(&range);
    let speech_text = speech_text(text, spans, &range).map_or_else(|| say_powers(shown), |spoken| say_powers(&spoken));
    let speech_text = Some(speech_text).filter(|spoken| spoken != shown);
    Some(Sentence { id: take_id(next_sentence_id), text: shown.to_string(), page_index: page_index.unwrap_or(block_page), speech_text })
}

/// The sentence without its unspoken spans, or `None` when every part of it is spoken. `spans`: those it has a part of.
fn speech_text(text: &str, spans: &[PlacedSpan], range: &Range<usize>) -> Option<String> {
    if spans.iter().all(|span| span.spoken) {
        return None;
    }
    let spoken: String =
        spans.iter().filter(|span| span.spoken).filter_map(|span| text.get(span.range.start.max(range.start)..span.range.end.min(range.end))).collect();
    Some(spoken.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn take_id(next_sentence_id: &mut u32) -> SentenceId {
    let id = SentenceId(*next_sentence_id);
    *next_sentence_id += 1;
    id
}

#[cfg(test)]
mod tests {
    use lectrice_domain::{BlockKind, Cancellation, Deadline, ErrorName, OutlineItem, PageLabel};

    use super::*;
    use crate::documents::fakes::{FakeSplitter, id_for};

    fn span(text: &str, page_index: u32, spoken: bool) -> TextSpan {
        TextSpan { text: text.to_string(), page_index, spoken }
    }

    fn block(kind: BlockKind, spans: Vec<TextSpan>) -> CleanedBlock {
        CleanedBlock { kind, level: None, page_index: spans[0].page_index, spans, figure: None }
    }

    fn build_until(cleaned: CleanedDocument, deadline: &Deadline, cancellation: &Cancellation) -> AppResult<Document> {
        let origin = DocumentOrigin { id: &id_for(1), source_file_name: "My Book.PDF", cleaner_version: 3 };
        build_document(origin, cleaned, &FakeSplitter, &WorkLimits { deadline, cancellation })
    }

    fn build(cleaned: CleanedDocument) -> Document {
        build_until(cleaned, &Deadline::never(), &Cancellation::default()).unwrap()
    }

    #[test]
    fn it_ends_at_the_deadline_and_for_a_caller_that_gave_up() {
        let cleaned = CleanedDocument { blocks: vec![block(BlockKind::Paragraph, vec![span("One. Two.", 1, true)])], ..Default::default() };
        let late = build_until(cleaned.clone(), &Deadline::after(std::time::Duration::ZERO), &Cancellation::default());
        assert_eq!(late.unwrap_err().primary(), ErrorName::PdfTooComplex);
        let cancellation = Cancellation::default();
        cancellation.cancel();
        assert_eq!(build_until(cleaned, &Deadline::never(), &cancellation).unwrap_err().primary(), ErrorName::RequestCancelled);
    }

    #[test]
    fn each_sentence_of_a_paragraph_takes_its_own_spans() {
        let pieces = |index: usize| {
            [span(&format!("Line {index} "), index as u32 / 3, true), span("[1]", index as u32 / 3, false), span(" ends. ", index as u32 / 3, true)]
        };
        let paragraph = block(BlockKind::Paragraph, (0..9).flat_map(pieces).collect());
        let document = build(CleanedDocument { blocks: vec![paragraph], ..Default::default() });
        let read: Vec<(String, u32)> =
            document.blocks[0].sentences.iter().map(|sentence| (sentence.speech_text.clone().unwrap(), sentence.page_index)).collect();
        assert_eq!(read, (0..9).map(|index| (format!("Line {index} ends."), index / 3)).collect::<Vec<_>>());
    }

    #[test]
    fn every_row_of_a_table_is_a_sentence_of_its_own() {
        let table = vec![span("Lamp | Burns oil\nLantern | Burns wax. Old.\n", 1, true), span("Beacon | 7 lights", 2, true)];
        let document = build(CleanedDocument { blocks: vec![block(BlockKind::Table, table)], ..CleanedDocument::default() });
        let read: Vec<(&str, u32)> = document.blocks[0].sentences.iter().map(|sentence| (sentence.text.as_str(), sentence.page_index)).collect();
        assert_eq!(read, [("Lamp | Burns oil", 1), ("Lantern | Burns wax.", 1), ("Old.", 1), ("Beacon | 7 lights", 2)]);
    }

    #[test]
    fn numbers_blocks_and_sentences_in_order_with_cues_last() {
        let cleaned = CleanedDocument {
            title: Some(" Clean Code ".into()),
            page_count: 9,
            pages: vec![PageLabel { index: 1, label: "i".into() }],
            outline: vec![OutlineItem { title: "Intro".into(), level: 1, pdf_page: Some(1) }],
            blocks: vec![
                block(BlockKind::Heading, vec![span("Intro", 1, true)]),
                block(BlockKind::Paragraph, vec![span("   ", 1, true)]),
                block(BlockKind::Paragraph, vec![span("One. Two.", 1, true)]),
                block(BlockKind::Code, vec![span("let x = 1;", 2, true)]),
            ],
            ..CleanedDocument::default()
        };

        let document = build(cleaned);

        assert_eq!(document.title, "Clean Code");
        assert_eq!(document.cleaner_version, 3);
        assert_eq!(document.page_count, 9);
        assert_eq!(document.blocks.iter().map(|block| block.id).collect::<Vec<_>>(), [0, 1, 2]);
        let paragraph = &document.blocks[1];
        assert_eq!(paragraph.sentences.iter().map(|s| (s.id.0, s.text.as_str())).collect::<Vec<_>>(), [(1, "One."), (2, "Two.")]);
        assert!(paragraph.spoken && paragraph.text.is_none() && paragraph.cue.is_none());
        let code = &document.blocks[2];
        assert!(!code.spoken);
        assert_eq!(code.text.as_deref(), Some("let x = 1;"));
        assert_eq!(code.sentences[0].id, SentenceId(3));
        assert_eq!(code.cue.as_ref().map(|cue| (cue.id, cue.text.as_str(), cue.page_index)), Some((SentenceId(4), "Code example.", 2)));
        assert_eq!(document.toc.iter().map(|entry| (entry.title.as_str(), entry.sentence_id)).collect::<Vec<_>>(), [("Intro", SentenceId(0))]);
    }

    #[test]
    fn an_endless_title_is_cut() {
        let document = build(CleanedDocument { title: Some("x".repeat(1_000_000)), ..CleanedDocument::default() });
        assert_eq!(document.title, "x".repeat(200));
    }

    #[test]
    fn title_falls_back_to_the_file_name() {
        let document = build(CleanedDocument { title: Some("  ".into()), ..CleanedDocument::default() });

        assert_eq!(document.title, "My Book");
        assert_eq!(document.source_file_name, "My Book.PDF");
    }

    #[test]
    fn sentences_take_the_page_they_start_on() {
        let cleaned = CleanedDocument {
            blocks: vec![block(BlockKind::Paragraph, vec![span("First. Sec", 4, true), span("ond. Third.", 5, true)])],
            ..Default::default()
        };

        let document = build(cleaned);

        let pages: Vec<(&str, u32)> = document.blocks[0].sentences.iter().map(|s| (s.text.as_str(), s.page_index)).collect();
        assert_eq!(pages, [("First.", 4), ("Second.", 4), ("Third.", 5)]);
        assert_eq!(document.blocks[0].page_index, 4);
    }

    #[test]
    fn unspoken_spans_are_left_out_of_speech_text() {
        let cleaned = CleanedDocument {
            blocks: vec![block(BlockKind::Paragraph, vec![span("See ", 1, true), span("[12]", 1, false), span(" for more. Plain.", 1, true)])],
            ..Default::default()
        };

        let document = build(cleaned);

        let first = &document.blocks[0].sentences[0];
        assert_eq!(first.text, "See [12] for more.");
        assert_eq!(first.speech_text.as_deref(), Some("See for more."));
        assert_eq!(document.blocks[0].sentences[1].speech_text, None);
    }

    #[test]
    fn powers_are_spoken_in_words_and_shown_raised() {
        let cleaned = CleanedDocument {
            blocks: vec![block(
                BlockKind::Paragraph,
                vec![span("It holds 2", 1, true), span("³²", 1, true), span(" addresses", 1, true), span("¹", 1, false), span(".", 1, true)],
            )],
            ..Default::default()
        };

        let sentence = &build(cleaned).blocks[0].sentences[0];
        assert_eq!(sentence.text, "It holds 2³² addresses¹.");
        assert_eq!(sentence.speech_text.as_deref(), Some("It holds 2 to the power of 32 addresses."));
    }
}
