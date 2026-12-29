use std::fmt;

use serde::{Deserialize, Serialize};

use crate::bookmarks::{Bookmark, move_bookmarks};
use crate::clock::Timestamp;
use crate::ids::{BlockId, DocumentId, ImageId, SentenceId};
use crate::reading_length::ReadingProgress;

const CODE_CUE: &str = "Code example.";
const TABLE_CUE: &str = "Table.";

/// The cleaned document, saved as `document.json` and sent to the reader as is.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: DocumentId,
    pub title: String,
    pub source_file_name: String,
    pub page_count: u32,
    pub cleaner_version: u32,
    pub pages: Vec<PageLabel>,
    #[serde(default)]
    pub toc: Vec<TocEntry>,
    pub blocks: Vec<Block>,
}

impl Document {
    /// Each takes room in memory and on the disk, however short it is. The longest of the seven real books has 22 000.
    pub const MAX_SENTENCES: usize = 1_000_000;

    /// Sentence ids run from 0 without gaps, cue sentences included.
    pub fn sentence_count(&self) -> u32 {
        let count: usize = self.blocks.iter().map(|block| block.sentences.len() + usize::from(block.cue.is_some())).sum();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// What playback reads, in order, each sentence with the index of its block. The one order for the player, the read-ahead and exports;
    /// the page has the same rule (`frontend/src/utils/playbackOrder.ts`). Silent sentences are in it.
    pub fn read_in_order(&self, read_aloud: ReadAloud) -> impl Iterator<Item = (usize, &Sentence)> {
        self.blocks.iter().enumerate().flat_map(move |(index, block)| read_aloud.sentences_of(block).iter().map(move |sentence| (index, sentence)))
    }

    /// Gives figure blocks the images that were drawn after the document was saved.
    pub fn set_images(&mut self, images: &[(BlockId, FigureImage)]) {
        for (id, image) in images {
            if let Some(block) = self.blocks.iter_mut().find(|block| block.id == *id) {
                block.image = Some(image.clone());
            }
        }
    }
}

/// Maps one PDF page (1-based) to the label printed on it ("xii", "37"). Never spoken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageLabel {
    pub index: u32,
    pub label: String,
}

/// One table-of-contents line, in reading order: level 1 is a chapter (or part), 2 a sub-chapter, 3 below that.
/// `sentence_id` is the first sentence of that part and `page_index` the PDF page it starts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TocEntry {
    pub id: u32,
    pub title: String,
    pub level: u8,
    pub sentence_id: SentenceId,
    pub page_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BlockKind {
    Heading,
    Paragraph,
    ListItem,
    /// A boxed note or tip, read like text.
    Note,
    /// A footnote, a note at a chapter's end or in the margin. It starts with its mark, which is never spoken.
    Footnote,
    Code,
    Table,
    Caption,
    Figure,
}

impl BlockKind {
    /// The other kinds are shown but not read unless the listener asks for them (`ReadAloud`).
    pub const fn is_spoken_by_default(self) -> bool {
        !matches!(self, Self::Code | Self::Table | Self::Caption | Self::Figure | Self::Footnote)
    }

    /// The short stand-in playback says once instead of a skipped block.
    pub const fn cue_text(self) -> Option<&'static str> {
        match self {
            Self::Code => Some(CODE_CUE),
            Self::Table => Some(TABLE_CUE),
            _ => None,
        }
    }
}

/// What the listener wants to hear besides the text. The shells keep it as a setting; changing it needs no new import and no new
/// audio, because the sentences and their ids stay the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadAloud {
    /// Code, tables and captions, instead of their cue.
    #[serde(rename = "readSkipped")]
    pub skipped_blocks: bool,
    #[serde(rename = "readFootnotes", default)]
    pub footnotes: bool,
}

impl ReadAloud {
    pub const ALL: [Self; 4] = [
        Self { skipped_blocks: false, footnotes: false },
        Self { skipped_blocks: true, footnotes: false },
        Self { skipped_blocks: false, footnotes: true },
        Self { skipped_blocks: true, footnotes: true },
    ];

    /// Whether playback reads the block's own sentences.
    pub fn includes(self, block: &Block) -> bool {
        match block.kind {
            BlockKind::Footnote => self.footnotes,
            _ => block.spoken || self.skipped_blocks,
        }
    }

    /// What playback reads of the block: its own sentences, or only its cue. Captions, figures and footnotes have none.
    pub fn sentences_of(self, block: &Block) -> &[Sentence] {
        if self.includes(block) { &block.sentences } else { block.cue.as_slice() }
    }
}

/// The picture of a figure. `width` and `height` are pixels; `column_share` (0–1) is how much of the text column it
/// filled in the PDF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureImage {
    pub id: ImageId,
    pub width: u32,
    pub height: u32,
    pub column_share: f32,
}

/// `text` is set for skipped kinds (display text with its line breaks); `cue` only for code and tables.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    pub page_index: u32,
    #[serde(default = "spoken_when_absent", skip_serializing_if = "is_spoken")]
    pub spoken: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub sentences: Vec<Sentence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue: Option<Sentence>,
    /// A figure without one could not be rendered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<FigureImage>,
}

fn spoken_when_absent() -> bool {
    true
}

fn is_spoken(spoken: &bool) -> bool {
    *spoken
}

/// `speech_text` is what the engine reads when it differs from the shown `text`
/// (citation markers, URLs and emoji removed); `None` means read `text`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sentence {
    pub id: SentenceId,
    pub text: String,
    pub page_index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech_text: Option<String>,
}

impl Sentence {
    pub fn spoken_text(&self) -> &str {
        self.speech_text.as_deref().unwrap_or(&self.text)
    }

    /// It has nothing to say (e.g. only a URL).
    pub fn is_silent(&self) -> bool {
        self.spoken_text().trim().is_empty()
    }
}

// Book text never reaches a log: `Debug` shows ids, counts and lengths only.

impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("id", &self.id)
            .field("page_count", &self.page_count)
            .field("cleaner_version", &self.cleaner_version)
            .field("toc_entries", &self.toc.len())
            .field("blocks", &self.blocks.len())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Block")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("level", &self.level)
            .field("page_index", &self.page_index)
            .field("spoken", &self.spoken)
            .field("text_chars", &self.text.as_ref().map(|text| text.chars().count()))
            .field("sentences", &self.sentences)
            .field("cue", &self.cue)
            .field("image", &self.image)
            .finish()
    }
}

impl fmt::Debug for Sentence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sentence")
            .field("id", &self.id)
            .field("page_index", &self.page_index)
            .field("text_chars", &self.text.chars().count())
            .field("speech_text_chars", &self.speech_text.as_ref().map(|text| text.chars().count()))
            .finish()
    }
}

/// An update to a newer cleaner that the book's PDF doesn't get through. Each try can read the PDF for minutes, so it isn't made at every
/// opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedUpdate {
    pub cleaner_version: u32,
    pub tries: u32,
}

/// Library bookkeeping kept next to a document (`meta.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentMeta {
    pub added_at: Timestamp,
    pub last_opened_at: Timestamp,
    pub last_sentence_id: Option<SentenceId>,
    /// See [`ReadingPosition::listened_at`].
    pub listened_at: Option<Timestamp>,
    /// The name the person gave the book; `None` shows the PDF's own title.
    pub custom_title: Option<String>,
    /// In the order of the book, one per sentence.
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    /// Belongs to the saved text: one that is cleaned again has none.
    #[serde(default)]
    pub failed_update: Option<FailedUpdate>,
}

impl DocumentMeta {
    /// A book that comes into the library `now`.
    pub fn added(now: Timestamp) -> Self {
        Self { added_at: now, last_opened_at: now, last_sentence_id: None, listened_at: None, custom_title: None, bookmarks: Vec::new(), failed_update: None }
    }

    /// The book's name everywhere but in `document.json`, which keeps the PDF's own.
    pub fn shown_title<'a>(&'a self, pdf_title: &'a str) -> &'a str {
        self.custom_title.as_deref().unwrap_or(pdf_title)
    }

    /// What to store when a document is saved again while `saved` is on disk: re-cleaning takes seconds, and a
    /// position or an open recorded meanwhile must not be lost (review L5). The saved position wins if it still
    /// names a sentence of the new document (`sentence_count`); the earliest add, the latest open, and the saved own name
    /// and bookmarks (also when they were taken away meanwhile) are kept.
    pub fn merged_with_saved(self, saved: &DocumentMeta, sentence_count: u32) -> DocumentMeta {
        self.merged_with_moved(saved, sentence_count, &Some)
    }

    /// The same for a document that was cleaned again: `moved` gives the new id of a saved sentence.
    pub fn merged_with_moved(self, saved: &DocumentMeta, sentence_count: u32, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> DocumentMeta {
        let saved_position = saved.last_sentence_id.and_then(moved).filter(|id| id.0 < sentence_count);
        // When it was listened to is part of the place, so both come from the same one.
        let (last_sentence_id, listened_at) =
            if saved_position.is_some() { (saved_position, saved.listened_at) } else { (self.last_sentence_id, self.listened_at) };
        DocumentMeta {
            added_at: self.added_at.min(saved.added_at),
            last_opened_at: self.last_opened_at.max(saved.last_opened_at),
            last_sentence_id,
            listened_at,
            custom_title: saved.custom_title.clone(),
            bookmarks: move_bookmarks(&saved.bookmarks, sentence_count, moved),
            failed_update: self.failed_update,
        }
    }
}

/// What is left of a saved document whose files are damaged.
#[derive(Clone)]
pub struct DamagedDocument {
    /// As much of its bookkeeping as can be read.
    pub meta: DocumentMeta,
    /// Its text, when that is whole: the places in `meta` name sentences of it.
    pub document: Option<Document>,
}

/// A book that the library can't list, with what it was called as far as any of its files still says it: to tell the person which PDF to
/// add again.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DamagedBook {
    pub id: DocumentId,
    /// The name the person gave the book, else the PDF's own.
    pub title: Option<String>,
    pub source_file_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSummary {
    pub id: DocumentId,
    /// The name the person gave the book, else the PDF's own.
    pub title: String,
    pub pdf_title: String,
    pub source_file_name: String,
    pub page_count: u32,
    pub sentence_count: u32,
    /// Older than the current cleaner's version: opening the document cleans it again first.
    pub cleaner_version: u32,
    pub added_at: Timestamp,
    pub last_opened_at: Timestamp,
    pub last_sentence_id: Option<SentenceId>,
    pub listened_at: Option<Timestamp>,
    /// What is left to hear. `None` until the text was counted, which a book of an older version still waits for.
    #[serde(default)]
    pub reading: Option<ReadingProgress>,
}

/// What one library document takes on disk (its PDF copy, cleaned text and bookkeeping).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentBytes {
    pub document_id: DocumentId,
    pub bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sentence(id: u32, text: &str) -> Sentence {
        Sentence { id: SentenceId(id), text: text.to_string(), page_index: 26, speech_text: None }
    }

    #[test]
    fn spoken_block_serializes_like_spec_section_5() {
        let block = Block {
            id: 1,
            kind: BlockKind::Paragraph,
            level: None,
            page_index: 25,
            spoken: true,
            text: None,
            sentences: vec![sentence(1, "Hi.")],
            cue: None,
            image: None,
        };
        let expected = json!({ "id": 1, "kind": "paragraph", "pageIndex": 25, "sentences": [{ "id": 1, "text": "Hi.", "pageIndex": 26 }] });
        assert_eq!(serde_json::to_value(&block).unwrap(), expected);
    }

    #[test]
    fn skipped_block_carries_spoken_false_text_and_cue() {
        let block = Block {
            id: 2,
            kind: BlockKind::Code,
            level: None,
            page_index: 26,
            spoken: false,
            text: Some("fn x() {}".into()),
            sentences: vec![sentence(811, "fn x() {}")],
            cue: Some(sentence(812, "Code example.")),
            image: None,
        };
        let value = serde_json::to_value(&block).unwrap();
        assert_eq!(value["kind"], "code");
        assert_eq!(value["spoken"], false);
        assert_eq!(value["cue"]["id"], 812);
        assert_eq!(serde_json::from_value::<Block>(value).unwrap(), block);
    }

    #[test]
    fn toc_is_camel_case_and_missing_in_older_documents() {
        let entry = TocEntry { id: 0, title: "Lamps".into(), level: 2, sentence_id: SentenceId(41), page_index: 29 };
        assert_eq!(serde_json::to_value(&entry).unwrap(), json!({ "id": 0, "title": "Lamps", "level": 2, "sentenceId": 41, "pageIndex": 29 }));
        let saved_by_v2 = json!({
            "id": "a".repeat(64), "title": "T", "sourceFileName": "t.pdf", "pageCount": 1, "cleanerVersion": 2, "pages": [], "blocks": []
        });
        assert!(serde_json::from_value::<Document>(saved_by_v2).unwrap().toc.is_empty());
    }

    #[test]
    fn list_item_kind_is_camel_case() {
        assert_eq!(serde_json::to_value(BlockKind::ListItem).unwrap(), "listItem");
    }

    #[test]
    fn only_code_and_tables_have_cues() {
        assert_eq!(BlockKind::Code.cue_text(), Some(CODE_CUE));
        assert_eq!(BlockKind::Table.cue_text(), Some(TABLE_CUE));
        assert_eq!(BlockKind::Caption.cue_text(), None);
        assert!(!BlockKind::Caption.is_spoken_by_default());
        assert!(BlockKind::Note.is_spoken_by_default());
        assert!(!BlockKind::Footnote.is_spoken_by_default() && BlockKind::Footnote.cue_text().is_none());
    }

    #[test]
    fn spoken_text_falls_back_to_shown_text() {
        let mut shown = sentence(3, "See [12] for more.");
        assert_eq!(shown.spoken_text(), "See [12] for more.");
        shown.speech_text = Some("See for more.".into());
        assert_eq!(shown.spoken_text(), "See for more.");
    }

    fn meta(place: Option<(u32, i64)>, name: Option<&str>) -> DocumentMeta {
        let at = |seconds| Timestamp::from_timestamp(seconds, 0).unwrap();
        DocumentMeta {
            last_sentence_id: place.map(|(id, _)| SentenceId(id)),
            listened_at: place.map(|(_, seconds)| at(seconds)),
            custom_title: name.map(String::from),
            ..DocumentMeta::added(at(1))
        }
    }

    #[test]
    fn what_was_saved_while_a_book_was_cleaned_again_wins() {
        let read_before = meta(Some((2, 20)), Some("Old name"));
        let merged = |saved: &DocumentMeta| read_before.clone().merged_with_moved(saved, 10, &|id| id.0.checked_sub(5).map(SentenceId));
        assert_eq!(merged(&meta(Some((8, 30)), Some("New name"))), meta(Some((3, 30)), Some("New name")));
        assert_eq!(merged(&meta(Some((8, 30)), None)), meta(Some((3, 30)), None), "the name was taken away");
        assert_eq!(merged(&meta(Some((1, 30)), None)), meta(Some((2, 20)), None), "a place that is lost takes its time along");

        let mark = |id| Bookmark::new(SentenceId(id), read_before.added_at);
        let with = |ids: &[u32]| DocumentMeta { bookmarks: ids.iter().copied().map(mark).collect(), ..meta(None, None) };
        assert_eq!(with(&[1]).merged_with_moved(&with(&[6, 9]), 10, &|id| Some(SentenceId(id.0 - 5))).bookmarks, with(&[1, 4]).bookmarks);
        assert!(with(&[1]).merged_with_saved(&with(&[]), 10).bookmarks.is_empty());
    }

    #[test]
    fn debug_shows_lengths_not_book_text() {
        let block = Block {
            id: 1,
            kind: BlockKind::Code,
            level: None,
            page_index: 2,
            spoken: false,
            text: Some("let secret = 1;".into()),
            sentences: vec![sentence(4, "A private line.")],
            cue: None,
            image: None,
        };
        let shown = format!("{block:?}");
        assert!(!shown.contains("secret") && !shown.contains("private"), "{shown}");
        assert!(shown.contains("text_chars: 15"), "{shown}");
    }
}
