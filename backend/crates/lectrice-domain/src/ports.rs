//! The contracts the outer layers implement (spec §3, §4a). Adapters live in `lectrice-infra`,
//! and services receive them as `Arc<dyn Trait>`.

use std::io::{Cursor, Read};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::audiobook::LectriceMap;
use crate::backup::BackupBook;
use crate::cancellation::Cancellation;
use crate::cleaned::{CleanedDocument, FigureRegion};
use crate::clock::Timestamp;
use crate::deadline::Deadline;
use crate::document::{DamagedBook, DamagedDocument, Document, DocumentBytes, DocumentMeta, DocumentSummary, FigureImage};
use crate::error::{AppResult, DiskSpace};
use crate::export::{ChapterMark, ExportPart, ExportRecord, ExportSpeed, ExportTarget, ExportedFile};
use crate::ids::{BlockId, DocumentId, ExportId, ImageId, SentenceId};
use crate::paging::{ListOptions, Page};
use crate::pdf::PdfContent;
use crate::pending_figures::PendingFigures;
use crate::reading_length::BookLength;
use crate::speech::{Audio, AudioKey, SpeechRequest, Voice, VoiceSampleKey};
use crate::spoken::CorrectionChoices;

/// Names a PDF by its content, so the same file renamed is the same document (spec: the SHA-256 of the bytes).
pub trait ContentHasher: Send + Sync {
    fn document_id(&self, pdf: &[u8]) -> AppResult<DocumentId>;
}

pub trait PdfTextSource: Send + Sync {
    /// Ends soon after `cancellation`, with `RequestCancelled`; also while it waits for another PDF to be read.
    fn read_runs(&self, pdf: &[u8], cancellation: &Cancellation) -> AppResult<PdfContent>;
}

/// One rendered figure or page. A figure is stored under its id.
#[derive(Clone, PartialEq)]
pub struct EncodedImage {
    pub id: ImageId,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

pub trait PdfFigureSource: Send + Sync {
    /// Renders the regions one by one and hands each to `store` with its place in `regions`, so a book's images are
    /// never in memory together. An error from `store` ends the work. Returns the places of the figures that another try
    /// may still draw, because the time ran out or the reader died before them, in the order that try should take. A region
    /// that can't be rendered (or is past a limit) is left out for good. After `cancellation` it ends soon, with
    /// `RequestCancelled`.
    ///
    /// `start` is asked once, when it is this PDF's turn, how long the drawing may take: other PDFs may be read for
    /// minutes before that. An error from it ends the work.
    fn render_figures(
        &self,
        pdf: &[u8],
        regions: &[FigureRegion],
        start: &mut dyn FnMut() -> AppResult<Deadline>,
        cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>>;
}

/// Draws whole pages. Only a reader that works outside the app's process may implement it: a page is drawn because someone looks at
/// it, from a PDF that nothing has checked.
pub trait PdfPageSource: Send + Sync {
    /// Page `page_index` (from 1) as the PDF shows it, its longer side `max_side` pixels. Waits while another PDF is read; `open_pdf`
    /// is only called after that. `PageNotFound` when the PDF has no such page. After `cancellation` it ends soon, with
    /// `RequestCancelled`.
    fn render_page(
        &self,
        open_pdf: &dyn Fn() -> AppResult<OriginalPdf>,
        page_index: u32,
        max_side: u32,
        cancellation: &Cancellation,
    ) -> AppResult<EncodedImage>;
}

pub trait DocumentCleaner: Send + Sync {
    /// Stored as `cleanerVersion`; raising it re-cleans saved documents from their original PDF.
    fn version(&self) -> u32;
    /// Fails with `PdfTooComplex` at the deadline, and with `RequestCancelled` soon after `cancellation`.
    fn clean(&self, content: PdfContent, deadline: &Deadline, cancellation: &Cancellation) -> AppResult<CleanedDocument>;
}

pub trait SentenceSplitter: Send + Sync {
    /// Byte ranges into `text`, one per sentence, in order, without surrounding whitespace.
    fn split(&self, text: &str) -> Vec<Range<usize>>;
}

/// The voice plug-in point. Nothing outside the adapter knows which model is behind it.
pub trait SpeechEngine: Send + Sync {
    fn id(&self) -> &str;
    fn voices(&self) -> Vec<Voice>;
    /// The rate of every `Audio` this engine returns, so silence can be made to match it.
    fn sample_rate(&self) -> u32;
    fn synthesize(&self, request: SpeechRequest) -> AppResult<Audio>;
    /// What changes the sound for the same model id (the adapter's own text handling and the runtime it runs on).
    /// Clips made elsewhere are used only when the id and the revision both match. Wrappers must pass it through.
    fn revision(&self) -> &str {
        ""
    }
    /// `false` while the model must still be loaded before the next sentence (a deferred engine), so
    /// speaking now costs the load first. Wrappers must pass it through.
    fn is_loaded(&self) -> bool {
        true
    }
}

pub trait AudioEncoder: Send + Sync {
    fn mime_type(&self) -> &str;
    fn encode(&self, audio: &Audio) -> AppResult<Vec<u8>>;
}

/// A library PDF to be read piece by piece: it can be too large to hold next to everything else.
pub struct OriginalPdf {
    pub reader: Box<dyn Read + Send>,
    pub length: u64,
}

/// A removed document (see [`DocumentWriter::set_removed`]) is invisible here: `find` and `find_summary` give `None`
/// and the lists skip it, until it is restored or deleted.
pub trait DocumentReader: Send + Sync {
    /// The document under the name the person gave it: to be shown and spoken, never to be saved again. `DocumentDamaged` when it is in the
    /// library and its text can't be understood or is gone, as for every other call that needs a damaged file.
    fn find(&self, id: &DocumentId) -> AppResult<Option<Document>>;
    /// The same for a caller that only reads it: a reader that keeps documents in memory hands out the one it has.
    fn find_shared(&self, id: &DocumentId) -> AppResult<Option<Arc<Document>>> {
        Ok(self.find(id)?.map(Arc::new))
    }
    fn find_summary(&self, id: &DocumentId) -> AppResult<Option<DocumentSummary>>;
    /// The bookkeeping of a listed document, bookmarks included. Readers that keep none have none.
    fn find_meta(&self, _id: &DocumentId) -> AppResult<Option<DocumentMeta>> {
        Ok(None)
    }
    fn find_original_pdf(&self, id: &DocumentId) -> AppResult<Option<Vec<u8>>>;
    /// The same PDF without holding all of it. Readers of files should override this default, which does hold it.
    fn open_original_pdf(&self, id: &DocumentId) -> AppResult<Option<OriginalPdf>> {
        Ok(self.find_original_pdf(id)?.map(|pdf| OriginalPdf { length: pdf.len() as u64, reader: Box::new(Cursor::new(pdf)) }))
    }
    /// The file of one figure. Readers that keep no images have none.
    fn find_image(&self, _id: &DocumentId, _image: &ImageId) -> AppResult<Option<Vec<u8>>> {
        Ok(None)
    }
    /// The document's figures that are still to be drawn. Readers that keep no images have none.
    fn find_pending_figures(&self, _id: &DocumentId) -> AppResult<Option<PendingFigures>> {
        Ok(None)
    }
    /// Newest `last_opened_at` first. A document whose bookkeeping can't be read costs only itself: this and the other lists leave it out, and
    /// every other call for it fails.
    fn list_recent(&self, options: ListOptions) -> AppResult<Page<DocumentSummary>> {
        self.list_named(options, &|_, _| true)
    }
    /// The same with only the documents that `is_meant` by their shown title and their file name.
    fn list_named(&self, options: ListOptions, is_meant: &dyn Fn(&str, &str) -> bool) -> AppResult<Page<DocumentSummary>>;
    /// The documents that the lists leave out because their bookkeeping can't be read. Readers that keep none have none.
    fn list_damaged(&self) -> AppResult<Vec<DamagedBook>> {
        Ok(Vec::new())
    }
    /// What can still be read of a document of which a file is there and can't be understood; `None` when all can be. A file that can't be
    /// read at all, maybe only now, is an error. Nothing in it is later than `now`, which also stands for times that are lost.
    fn find_damaged(&self, _id: &DocumentId, _now: Timestamp) -> AppResult<Option<DamagedDocument>> {
        Ok(None)
    }
    /// Documents marked removed and not deleted yet.
    fn list_removed(&self) -> AppResult<Vec<DocumentId>>;
    /// The disk use of every document that isn't removed.
    fn library_usage(&self) -> AppResult<Vec<DocumentBytes>>;
}

pub trait DocumentWriter: Send + Sync {
    /// When the document is already saved, its stored meta is merged in ([`DocumentMeta::merged_with_saved`]),
    /// atomically with position saves and opens. A removed document stays removed.
    /// Images the document doesn't name are deleted. Bookkeeping that can't be understood is not merged: it is put aside under another
    /// name, in place of what was put aside before.
    fn save(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta) -> AppResult<()>;
    /// Saves a document that was cleaned again. Its sentences have new ids, so `moved` maps the position stored by then
    /// (also one saved while the cleaning ran). `DocumentNotFound` when it was deleted meanwhile: it must not come back.
    fn replace(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> AppResult<()>;
    /// Writes the original PDF of a saved document again when the copy that is there isn't `original_pdf` byte for byte, which has the
    /// document's id. Returns whether it did.
    fn mend_original_pdf(&self, id: &DocumentId, original_pdf: &[u8]) -> AppResult<bool>;
    /// Stores a figure's file ahead of the document that names it.
    fn save_image(&self, id: &DocumentId, image: &EncodedImage) -> AppResult<()>;
    /// Stores which figures are still to be drawn (`None`: all are done) ahead of the document they belong to.
    fn save_pending_figures(&self, id: &DocumentId, pending: Option<&PendingFigures>) -> AppResult<()>;
    /// Gives figure blocks of a saved document their images, whose files are stored already, and replaces what is still
    /// to be drawn. Changes nothing when the document is gone or no longer the one saved with `cleaner_version`.
    fn add_images(&self, id: &DocumentId, cleaner_version: u32, images: &[(BlockId, FigureImage)], pending: Option<&PendingFigures>) -> AppResult<()>;
    /// Keeps the numbers of a saved document that has none yet: `save` and `replace` keep them themselves. Changes nothing when they aren't
    /// those of the text that is saved by now.
    fn save_length(&self, id: &DocumentId, length: &BookLength) -> AppResult<()>;
    /// Gives the book a name of its own, or takes it away with `None`.
    fn set_custom_title(&self, id: &DocumentId, title: Option<&str>) -> AppResult<()>;
    /// Changes the bookkeeping in one step: nothing else is written between what `change` sees and what it leaves. When `change`
    /// fails, nothing is written.
    fn update_meta(&self, id: &DocumentId, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<()>;
    /// The same for a change that names sentences: their ids belong to one cleaning. Changes nothing and returns `false` when the saved
    /// document is no longer the one of `cleaner_version`.
    fn update_meta_of(&self, id: &DocumentId, cleaner_version: u32, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<bool>;
    fn mark_opened(&self, id: &DocumentId, opened_at: Timestamp) -> AppResult<()>;
    /// Marks a document removed (hidden, nothing deleted yet), or restores it with `None`.
    fn set_removed(&self, id: &DocumentId, removed_at: Option<Timestamp>) -> AppResult<()>;
    /// Deletes the figures' files that `document`, the saved one, doesn't name: those of an update that didn't finish.
    fn delete_unused_images(&self, document: &Document) -> AppResult<()>;
    /// Deletes what an import left behind when the app ended in the middle of it: documents that were never listed and
    /// haven't changed for `unchanged_for`. Returns how many. Only for the start, before anything is imported.
    fn delete_unfinished(&self, unchanged_for: Duration) -> AppResult<usize>;
    /// Deletes a document for good. Its bookkeeping goes first, so a crash halfway never leaves a half-listed book.
    fn delete(&self, id: &DocumentId) -> AppResult<()>;
}

/// Restored places of books whose PDF isn't in the library yet. An import takes its book out.
pub trait WaitingPlaces: Send + Sync {
    fn all(&self) -> AppResult<Vec<BackupBook>>;
    /// Changes the list in one step: nothing else is written between what `change` sees and what it leaves.
    fn update(&self, change: &mut dyn FnMut(&mut Vec<BackupBook>)) -> AppResult<()>;
    /// Deletes the whole list, and what is left of a damaged one. Returns how many books were in it.
    fn forget_all(&self) -> AppResult<usize>;
}

/// What the person chose in the list of corrections that comes with the app. Asked for every sentence, so it answers from memory.
pub trait CorrectionStore: Send + Sync {
    /// All corrections are on as long as nothing was chosen, and when the choices can't be read.
    fn choices(&self) -> CorrectionChoices;
    /// Changes and saves them in one step, and returns them as they are then.
    fn update(&self, change: &mut dyn FnMut(&mut CorrectionChoices)) -> AppResult<CorrectionChoices>;
}

/// Turns encoded clips (as cached) back into PCM, so an export can reuse them.
pub trait AudioDecoder: Send + Sync {
    fn decode(&self, bytes: &[u8]) -> AppResult<Audio>;
}

pub trait AudioCache: Send + Sync {
    fn get(&self, key: &AudioKey) -> AppResult<Option<Vec<u8>>>;
    fn put(&self, key: &AudioKey, bytes: &[u8]) -> AppResult<()>;
    /// Stores the clip only if none is stored for this key yet; returns whether it was stored. When two producers
    /// make the same sentence (the phone and its helper computer), the first one wins and the clip never changes
    /// under the player. Adapters that can write without replacing should override this default.
    fn put_if_absent(&self, key: &AudioKey, bytes: &[u8]) -> AppResult<bool> {
        if self.get(key)?.is_some() {
            return Ok(false);
        }
        self.put(key, bytes)?;
        Ok(true)
    }
}

/// Encodes a whole book into one file, written as numbered parts and then joined, so a stopped export can resume.
/// Unavailable tooling is reported as `ExporterUnavailable`.
pub trait AudioExporter: Send + Sync {
    /// Fails with `ExporterUnavailable` when the tooling is missing, so a job can be refused up front.
    fn check_available(&self) -> AppResult<()>;
    /// The room an export of `output_ms` of audio takes at its largest, and what is free. `None` (the default) when the
    /// shell checks the space itself.
    fn space_for(&self, _output_ms: u64, _sample_rate: u32) -> AppResult<Option<DiskSpace>> {
        Ok(None)
    }
    /// Starts part `part_index` of the export. A part that was started before and not finished is replaced.
    fn begin_part(&self, target: &ExportTarget, part_index: u32, sample_rate: u32) -> AppResult<Box<dyn ExportWriter>>;
    /// Joins the finished parts, in order, into the target file with the chapter marks (M4B only). Keeps the parts.
    fn assemble(&self, target: &ExportTarget, parts: &[ExportPart], chapters: &[ChapterMark]) -> AppResult<ExportedFile>;
    /// Deletes every part of an export. Parts that are already gone are fine.
    fn discard_parts(&self, export_id: &ExportId) -> AppResult<()>;
    /// The disk use of every export's parts.
    fn parts_bytes(&self) -> AppResult<u64>;
    /// Deletes a finished export's file. A file that is already gone is fine.
    fn delete_file(&self, path: &Path) -> AppResult<()>;
    /// Adds the Lectrice map to an assembled M4B and returns the bytes added. Formats or shells that
    /// can't carry one keep the default, which adds nothing.
    fn attach_map(&self, _file: &ExportedFile, _map: &LectriceMap) -> AppResult<u64> {
        Ok(0)
    }
}

/// Changes the speed of mono PCM without changing its pitch. One stretcher per export part (it keeps state between
/// pushes).
pub trait TimeStretcher: Send {
    /// Feeds samples; appends whatever output is ready to `out`.
    fn push(&mut self, samples: &[f32], out: &mut Vec<f32>);
    /// Ends the stream; appends the remaining output.
    fn flush(&mut self, out: &mut Vec<f32>);
}

pub trait TimeStretch: Send + Sync {
    fn stretcher(&self, sample_rate: u32, speed: ExportSpeed) -> Box<dyn TimeStretcher>;
}

/// Encoded voice samples, kept apart from the sentence cache (no window, no cap).
pub trait VoiceSampleCache: Send + Sync {
    fn get(&self, key: &VoiceSampleKey) -> AppResult<Option<Vec<u8>>>;
    fn put(&self, key: &VoiceSampleKey, bytes: &[u8]) -> AppResult<()>;
}

/// One part in progress: audio is streamed in sentence by sentence, so a book never sits in memory.
/// Dropping it without `finish` abandons the part.
pub trait ExportWriter: Send {
    fn append(&mut self, audio: &Audio) -> AppResult<()>;
    fn finish(self: Box<Self>) -> AppResult<ExportPart>;
}

/// Export job metadata on disk.
pub trait ExportRecordStore: Send + Sync {
    fn load_all(&self) -> AppResult<Vec<ExportRecord>>;
    fn save(&self, record: &ExportRecord) -> AppResult<()>;
    fn delete(&self, id: &ExportId) -> AppResult<()>;
}
