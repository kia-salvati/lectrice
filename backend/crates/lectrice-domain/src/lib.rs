//! Lectrice core domain: entities, ports, the error registry and the pure cleaning rules.
//! Depends on no other Lectrice crate and on no I/O library.

pub mod audio_retention;
pub mod audiobook;
pub mod backup;
pub mod backup_settings;
pub mod bookmarks;
pub mod cancellation;
pub mod cleaned;
pub mod cleaning;
pub mod clock;
pub mod deadline;
pub mod document;
pub mod error;
pub mod export;
pub mod helper;
pub mod ids;
pub mod memory;
pub mod names;
pub mod notes;
pub mod paging;
pub mod pauses;
pub mod pdf;
pub mod pending_figures;
pub mod places;
pub mod ports;
pub mod quiet;
pub mod reading_length;
pub mod search;
pub mod speech;
pub mod spoken;
pub mod text_hash;

pub use audio_retention::{AudioEviction, AudioRetention, CacheUsage, DocumentCacheUsage};
pub use audiobook::{
    AudiobookInfo, AudiobookMismatch, AudiobookMode, AudiobookTimeline, LectriceMap, SentenceMark, TimedChapter, TimedSentence, chapters_match_well,
    match_audiobook,
};
pub use backup::{Backup, BackupApp, BackupBook, BackupBookmark, BackupDevice, BackupPlace, Joined, NotesDropped, WaitingLeftOut, add_waiting};
pub use backup_settings::{BackupCorrections, BackupPageLook, BackupSettings};
pub use bookmarks::{Bookmark, MAX_BOOKMARKS, move_bookmarks, set_bookmark};
pub use cancellation::Cancellation;
pub use cleaned::{CleanedBlock, CleanedDocument, FigureRegion, RemovalRule, RemovedLine, TextSpan};
pub use clock::{Clock, Timestamp};
pub use deadline::{Deadline, WorkLimits};
pub use document::{
    Block, BlockKind, DamagedBook, DamagedDocument, Document, DocumentBytes, DocumentMeta, DocumentSummary, FailedUpdate, FigureImage, PageLabel, ReadAloud,
    Sentence, TocEntry,
};
pub use error::{AppError, AppResult, DiskSpace, ErrorName, ErrorSpec};
pub use export::{
    AudioExport, ChapterMark, ExportFormat, ExportLocation, ExportPart, ExportRange, ExportRecord, ExportSpeed, ExportStage, ExportStatus, ExportTarget,
    ExportedFile, ExportedText, PauseReason, export_file_stem,
};
pub use helper::{HelperEngine, HelperEvent, HelperEvents, HelperItem, HelperState, SpeechHelper};
pub use ids::{BlockId, DocumentId, ExportId, ImageFormat, ImageId, SentenceId, VoiceId};
pub use memory::{FreeMemory, MemoryProbe};
pub use names::{MAX_BOOK_NAME_CHARS, book_title, clean_name};
pub use notes::{MAX_NOTE_CHARS, checked_note, clean_note};
pub use paging::{ListOptions, Page};
pub use pauses::{PauseKind, PauseStyle, pause_after, pauses_in};
pub use pdf::{BoundingBox, GraphicKind, OutlineItem, PageGraphic, PdfContent, PdfPage, TextRun};
pub use pending_figures::{PendingFigure, PendingFigures};
pub use places::{PlaceAnchor, PlaceFinder, Surroundings};
pub use ports::{
    AudioCache, AudioDecoder, AudioEncoder, AudioExporter, ContentHasher, CorrectionStore, DocumentCleaner, DocumentReader, DocumentWriter, EncodedImage,
    ExportRecordStore, ExportWriter, OriginalPdf, PdfFigureSource, PdfPageSource, PdfTextSource, SentenceSplitter, SpeechEngine, TimeStretch, TimeStretcher,
    VoiceSampleCache, WaitingPlaces,
};
pub use reading_length::{BookLength, ReadingLength, ReadingParts, ReadingProgress};
pub use search::{FoldedBook, MAX_MATCHES, NameQuery, SearchMatch, SearchPage, find_in_notes};
pub use speech::{Audio, AudioKey, SampleText, SpeechRequest, Voice, VoiceGender, VoiceLanguage, VoiceSampleKey};
pub use spoken::{
    CorrectionChoices, CorrectionEntry, CorrectionExample, CorrectionKind, Corrections, SpokenForm, SpokenHash, SpokenPiece, correction_entries,
    correction_entry, spoken_form,
};
pub use text_hash::text_hash;
