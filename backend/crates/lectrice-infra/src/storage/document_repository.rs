use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use lectrice_domain::{
    AppError, AppResult, BlockId, BookLength, Bookmark, DamagedBook, DamagedDocument, Document, DocumentBytes, DocumentId, DocumentMeta, DocumentReader,
    DocumentSummary, DocumentWriter, EncodedImage, ErrorName, FailedUpdate, FigureImage, ImageId, ListOptions, MAX_BOOK_NAME_CHARS, OriginalPdf, Page,
    PendingFigures, SentenceId, Timestamp, book_title, clean_name,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::atomic_file::{is_unchanged_for, remove_file, remove_left_over, write_atomically};
use super::book_text::{BookText, DOCUMENT_FILE, NEXT_DOCUMENT_FILE};
use super::salvage::{Salvaged, salvage};
use super::{damaged, hash_of, read_optional, storage_failed};
use crate::sync::lock;

const SERVICE: &str = "library";
const LIBRARY_DIR: &str = "library";
const ORIGINAL_PDF_FILE: &str = "original.pdf";
const META_FILE: &str = "meta.json";
/// The place in a book whose `meta.json` is large.
const PLACE_FILE: &str = "place.json";
/// A place is saved about once a sentence. Up to this size the whole `meta.json` is written each time. One with hundreds of long notes
/// would write a gigabyte in an hour of listening, so there the place is saved alone.
const MAX_META_BYTES_PER_PLACE: usize = 64 * 1024;
/// How long the text of `document.json` is to hear ([`BookLength`]). A file of its own: `meta.json` is written with each place.
const LENGTH_FILE: &str = "length.json";
/// The last `meta.json` that couldn't be understood, kept when its book was made again.
const DAMAGED_META_FILE: &str = "meta.damaged.json";
const IMAGES_DIR: &str = "images";
/// Only there while figures are still to be drawn.
const PENDING_FIGURES_FILE: &str = "pending-figures.json";
/// So much of a PDF is compared at a time.
const COMPARED_BYTES: usize = 64 * 1024;

/// `meta.json`: the library bookkeeping (spec §6) plus a copy of the summary fields, so listing
/// recent documents never parses a whole `document.json`. It is written after the text, so a document
/// without it counts as not in the library. Fields added later are optional, so files of older versions load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredMeta {
    added_at: Timestamp,
    last_opened_at: Timestamp,
    last_sentence_id: Option<SentenceId>,
    /// Only for a place that was read aloud, not for one the person moved to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    listened_at: Option<Timestamp>,
    /// The PDF's own title, as in `document.json`.
    title: String,
    /// The name the person gave the book. It is nowhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    custom_title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bookmarks: Vec<Bookmark>,
    source_file_name: String,
    page_count: u32,
    sentence_count: u32,
    /// Missing in files written before v0.2; then it is read from `document.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cleaner_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failed_update: Option<FailedUpdate>,
    /// Which text it belongs to, while that waits to take the place of `document.json` ([`BookText`]). It says nothing once it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_text: Option<String>,
    /// Set while the document is removed but not deleted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    removed_at: Option<Timestamp>,
}

impl StoredMeta {
    fn new(document: &Document, meta: &DocumentMeta, removed_at: Option<Timestamp>, next_text: String) -> Self {
        Self {
            added_at: meta.added_at,
            last_opened_at: meta.last_opened_at,
            last_sentence_id: meta.last_sentence_id,
            listened_at: meta.listened_at,
            title: document.title.clone(),
            custom_title: meta.custom_title.clone(),
            bookmarks: meta.bookmarks.clone(),
            source_file_name: document.source_file_name.clone(),
            page_count: document.page_count,
            sentence_count: document.sentence_count(),
            cleaner_version: Some(document.cleaner_version),
            failed_update: meta.failed_update,
            next_text: Some(next_text),
            removed_at,
        }
    }

    fn meta(&self) -> DocumentMeta {
        DocumentMeta {
            added_at: self.added_at,
            last_opened_at: self.last_opened_at,
            last_sentence_id: self.last_sentence_id,
            listened_at: self.listened_at,
            custom_title: self.custom_title.clone(),
            bookmarks: self.bookmarks.clone(),
            failed_update: self.failed_update,
        }
    }

    fn set_meta(&mut self, meta: DocumentMeta) {
        let DocumentMeta { added_at, last_opened_at, last_sentence_id, listened_at, custom_title, bookmarks, failed_update } = meta;
        (self.added_at, self.last_opened_at) = (added_at, last_opened_at);
        (self.last_sentence_id, self.listened_at) = (last_sentence_id, listened_at);
        (self.custom_title, self.bookmarks, self.failed_update) = (custom_title, bookmarks, failed_update);
    }

    fn shown_title(&self) -> &str {
        self.custom_title.as_deref().unwrap_or(&self.title)
    }

    fn is_same_but_for_the_place(&self, other: &Self) -> bool {
        Self { last_sentence_id: self.last_sentence_id, listened_at: self.listened_at, ..other.clone() } == *self
    }

    fn into_summary(self, id: DocumentId, cleaner_version: u32, length: Option<BookLength>) -> DocumentSummary {
        DocumentSummary {
            reading: length.map(|length| length.progress_at(self.last_sentence_id)),
            id,
            title: self.custom_title.unwrap_or_else(|| self.title.clone()),
            pdf_title: self.title,
            source_file_name: self.source_file_name,
            page_count: self.page_count,
            sentence_count: self.sentence_count,
            cleaner_version,
            added_at: self.added_at,
            last_opened_at: self.last_opened_at,
            last_sentence_id: self.last_sentence_id,
            listened_at: self.listened_at,
        }
    }
}

/// `place.json`: a later place than the one in the `meta.json` beside it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredPlace {
    /// The `meta.json` it belongs to. Once that is written anew it has the place itself, and this one says nothing any more.
    meta_hash: String,
    last_sentence_id: Option<SentenceId>,
    listened_at: Option<Timestamp>,
}

/// The bookkeeping of a document as it is on disk.
struct MetaFiles {
    meta: Vec<u8>,
    place: Option<Vec<u8>>,
}

impl MetaFiles {
    /// The place that was saved after `meta.json`. One that can't be understood is as none: `meta.json` has the place before it.
    fn later_place(&self) -> Option<StoredPlace> {
        let place: StoredPlace = serde_json::from_slice(self.place.as_ref()?).ok()?;
        (place.meta_hash == hash_of(&self.meta)).then_some(place)
    }
}

/// Every document folder with a `meta.json`.
#[derive(Default)]
struct ReadLibrary {
    metas: Vec<(DocumentId, StoredMeta)>,
    /// Theirs can't be read.
    damaged: Vec<DocumentId>,
}

/// Reads only the version from `document.json` (the rest is skipped, not built).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredCleanerVersion {
    cleaner_version: u32,
}

/// Reads only the names from `document.json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredNames {
    title: String,
    source_file_name: String,
}

/// The library under `<data_dir>/library/<docId>/`: `original.pdf`, `document.json`, `meta.json`, `length.json`, sometimes `place.json`, and
/// the figures in `images/`. After a save that was cut short the text can be in `document.next.json` ([`BookText`]).
pub struct FsDocumentRepository {
    library_dir: PathBuf,
    /// Serializes read-modify-write of `meta.json` (opening and position saves can race), and keeps a document from being
    /// deleted while images are added to it.
    meta_lock: Mutex<()>,
    /// The files that can't be read, or written, and that the log named already: the library is listed often.
    reported: Mutex<HashSet<(DocumentId, &'static str)>>,
}

impl FsDocumentRepository {
    pub fn new(data_dir: &Path) -> Self {
        Self { library_dir: data_dir.join(LIBRARY_DIR), meta_lock: Mutex::new(()), reported: Mutex::default() }
    }

    fn document_dir(&self, id: &DocumentId) -> PathBuf {
        self.library_dir.join(id.as_str())
    }

    fn lock_meta(&self) -> MutexGuard<'_, ()> {
        lock(&self.meta_lock)
    }

    fn read_meta(&self, id: &DocumentId) -> AppResult<Option<StoredMeta>> {
        let Some(files) = self.read_meta_files(id)? else { return Ok(None) };
        self.parse_meta(id, &files).map(Some)
    }

    /// The place comes first: when `meta.json` is written anew between the two, it has the place itself. A file of the place that can't be
    /// read costs the place at most, never the book.
    fn read_meta_files(&self, id: &DocumentId) -> AppResult<Option<MetaFiles>> {
        let directory = self.document_dir(id);
        let place = read_optional(&directory.join(PLACE_FILE)).unwrap_or_else(|error| {
            self.report(id, PLACE_FILE, &error);
            None
        });
        Ok(read_optional(&directory.join(META_FILE))?.map(|meta| MetaFiles { meta, place }))
    }

    fn parse_meta(&self, id: &DocumentId, files: &MetaFiles) -> AppResult<StoredMeta> {
        let mut meta: StoredMeta = parse(&self.document_dir(id).join(META_FILE), &files.meta)?;
        // Files of older versions can hold a title of any length.
        meta.title = book_title(Some(&meta.title), &meta.source_file_name);
        if let Some(place) = files.later_place() {
            (meta.last_sentence_id, meta.listened_at) = (place.last_sentence_id, place.listened_at);
        }
        Ok(meta)
    }

    fn change_stored(&self, id: &DocumentId, change: impl FnOnce(&mut StoredMeta) -> AppResult<()>) -> AppResult<()> {
        let _guard = self.lock_meta();
        let Some(files) = self.read_meta_files(id)? else {
            return Err(AppError::new(ErrorName::DocumentNotFound).with_detail(format!("no {META_FILE} for document {id}")));
        };
        let mut before = self.parse_meta(id, &files)?;
        let directory = self.document_dir(id);
        if before.next_text.is_some() && BookText::in_folder(&directory).settle(before.next_text.as_deref()).is_ok() {
            before.next_text = None;
        }
        let mut meta = before.clone();
        change(&mut meta)?;
        if files.meta.len() > MAX_META_BYTES_PER_PLACE && before.is_same_but_for_the_place(&meta) {
            let place = StoredPlace { meta_hash: hash_of(&files.meta), last_sentence_id: meta.last_sentence_id, listened_at: meta.listened_at };
            match write_json(&directory.join(PLACE_FILE), &place) {
                Ok(()) => return Ok(()),
                Err(error) => self.report(id, PLACE_FILE, &error),
            }
        }
        self.write_stored(id, &meta)
    }

    fn write_stored(&self, id: &DocumentId, meta: &StoredMeta) -> AppResult<()> {
        let directory = self.document_dir(id);
        write_json(&directory.join(META_FILE), meta)?;
        // It belonged to the `meta.json` before. One that stays behind is only never read.
        let _ = remove_file(&directory.join(PLACE_FILE));
        Ok(())
    }

    /// Saves a text together with the bookkeeping that belongs to it: both or neither ([`BookText`]). `next_before` is what the `meta.json`
    /// says that is there. Needs the lock.
    fn write_book(&self, document: &Document, meta: &DocumentMeta, removed_at: Option<Timestamp>, next_before: Option<&str>) -> AppResult<()> {
        let id = &document.id;
        let directory = self.document_dir(id);
        let text = BookText::in_folder(&directory);
        text.settle(next_before)?;
        let next = text.write_next(&to_json(text.path(), document)?)?;
        if let Err(error) = self.write_stored(id, &StoredMeta::new(document, meta, removed_at, next.clone())) {
            let _ = text.settle(next_before);
            return Err(error);
        }
        // The book is saved from here on, wherever its text is.
        if let Err(error) = text.settle(Some(&next)) {
            tracing::warn!(service = SERVICE, doc_id = %id, error = %error, "the new text takes its place with the next change of the book");
        }
        if let Err(error) = write_json(&directory.join(LENGTH_FILE), &BookLength::of(document)) {
            self.report(id, LENGTH_FILE, &error);
        }
        Ok(())
    }

    /// The numbers of the saved text. What is left of an earlier one, and a file that can't be read, count as none: they are made again.
    fn length(&self, id: &DocumentId, cleaner_version: u32, sentence_count: u32) -> Option<BookLength> {
        let length: Option<BookLength> = read_json(&self.document_dir(id).join(LENGTH_FILE)).unwrap_or_else(|error| {
            self.report(id, LENGTH_FILE, &error);
            None
        });
        length.filter(|length| length.belongs_to(cleaner_version, sentence_count))
    }

    /// What the document saved before says, for a new one that takes its place. Damaged bookkeeping is put aside first.
    fn read_or_put_aside(&self, id: &DocumentId) -> AppResult<Option<StoredMeta>> {
        let directory = self.document_dir(id);
        let Some(files) = self.read_meta_files(id)? else { return Ok(None) };
        self.parse_meta(id, &files).map(Some).or_else(|error| {
            // A copy: without a `meta.json` the folder would count as an unfinished import.
            let aside = directory.join(DAMAGED_META_FILE);
            write_atomically(&aside, &files.meta).map_err(|error| storage_failed("writing", &aside, error))?;
            let next = salvage(&files.meta, Timestamp::UNIX_EPOCH).next_text;
            BookText::in_folder(&directory).settle(next.as_deref())?;
            lock(&self.reported).remove(&(id.clone(), META_FILE));
            tracing::warn!(service = SERVICE, doc_id = %id, error = %error, "damaged bookkeeping was put aside, the book is saved anew");
            Ok(None)
        })
    }

    /// The meta of a document that isn't removed.
    fn read_listed_meta(&self, id: &DocumentId) -> AppResult<Option<StoredMeta>> {
        Ok(self.read_meta(id)?.filter(|meta| meta.removed_at.is_none()))
    }

    fn summary(&self, id: DocumentId, meta: StoredMeta) -> DocumentSummary {
        // A text that can't be read counts as outdated: opening the document says what is wrong, and listing it fails for nobody.
        let cleaner_version = self.cleaner_version(&id, &meta);
        let length = self.length(&id, cleaner_version, meta.sentence_count);
        meta.into_summary(id, cleaner_version, length)
    }

    fn cleaner_version(&self, id: &DocumentId, meta: &StoredMeta) -> u32 {
        let read_version = || read_json::<StoredCleanerVersion>(&self.document_dir(id).join(DOCUMENT_FILE)).ok().flatten();
        meta.cleaner_version.unwrap_or_else(|| read_version().map_or(0, |stored| stored.cleaner_version))
    }

    /// Every document folder, also of documents that aren't listed yet.
    fn document_ids(&self) -> AppResult<Vec<DocumentId>> {
        let entries = match fs::read_dir(&self.library_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(storage_failed("listing", &self.library_dir, error)),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| storage_failed("listing", &self.library_dir, error))?;
            let Some(id) = entry.file_name().to_str().and_then(|name| DocumentId::parse(name).ok()) else {
                continue;
            };
            if entry.file_type().map_err(|error| storage_failed("inspecting", &entry.path(), error))?.is_dir() {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    /// Every document folder with a `meta.json`, removed ones included.
    fn read_all_metas(&self) -> AppResult<Vec<(DocumentId, StoredMeta)>> {
        Ok(self.read_library()?.metas)
    }

    /// A document whose `meta.json` can't be read must not keep the others from being used.
    fn read_library(&self) -> AppResult<ReadLibrary> {
        let mut library = ReadLibrary::default();
        for id in self.document_ids()? {
            match self.read_meta(&id) {
                Ok(Some(meta)) => library.metas.push((id, meta)),
                Ok(None) => {}
                Err(error) => {
                    self.report(&id, META_FILE, &error);
                    library.damaged.push(id);
                }
            }
        }
        Ok(library)
    }

    /// Its `meta.json` can't be read as a whole. The name the person gave it is only there; its text names it, too.
    fn damaged_book(&self, id: DocumentId) -> DamagedBook {
        let directory = self.document_dir(&id);
        let meta = read_optional(&directory.join(META_FILE)).ok().flatten().unwrap_or_default();
        let Salvaged { meta, title, source_file_name, .. } = salvage(&meta, Timestamp::UNIX_EPOCH);
        let title = meta.custom_title.or(title);
        // The whole text of a book is much to read for a name.
        let is_named = title.is_some() && source_file_name.is_some();
        let of_text = if is_named { None } else { read_json::<StoredNames>(&directory.join(DOCUMENT_FILE)).ok().flatten() };
        let title = title.or_else(|| of_text.as_ref().map(|names| book_title(Some(&names.title), &names.source_file_name)));
        let source_file_name = source_file_name.or_else(|| of_text.and_then(|names| clean_name(&names.source_file_name, MAX_BOOK_NAME_CHARS)));
        DamagedBook { id, title, source_file_name }
    }

    fn report(&self, id: &DocumentId, file: &'static str, error: &AppError) {
        if !lock(&self.reported).insert((id.clone(), file)) {
            return;
        }
        let costs = match file {
            PLACE_FILE => "the file of the place can't be used; the book has the place saved before it",
            LENGTH_FILE => "the numbers of a book can't be used; its text is counted again",
            _ => "a book can't be read; it is not listed, and nothing of it is deleted",
        };
        tracing::warn!(service = SERVICE, doc_id = %id, error = %error, "{costs}");
    }

    /// Whether an import wrote to the document's folder in the last `duration`. A folder that is gone wasn't.
    fn changed_within(&self, id: &DocumentId, duration: Duration) -> bool {
        let changed = [self.document_dir(id), self.images_dir(id)].into_iter().filter_map(|path| fs::metadata(path).and_then(|found| found.modified()).ok());
        changed.max().is_some_and(|at| at.elapsed().is_ok_and(|age| age < duration))
    }

    fn document_bytes(&self, id: &DocumentId) -> AppResult<u64> {
        let directory = self.document_dir(id);
        let mut bytes = 0;
        for file in [ORIGINAL_PDF_FILE, DOCUMENT_FILE, NEXT_DOCUMENT_FILE, META_FILE, PLACE_FILE, LENGTH_FILE, DAMAGED_META_FILE, PENDING_FIGURES_FILE] {
            let path = directory.join(file);
            match fs::metadata(&path) {
                Ok(metadata) => bytes += metadata.len(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(storage_failed("inspecting", &path, error)),
            }
        }
        for image in self.image_files(id)? {
            bytes += image.metadata().map_err(|error| storage_failed("inspecting", &image.path(), error))?.len();
        }
        Ok(bytes)
    }

    fn images_dir(&self, id: &DocumentId) -> PathBuf {
        self.document_dir(id).join(IMAGES_DIR)
    }

    fn image_files(&self, id: &DocumentId) -> AppResult<Vec<fs::DirEntry>> {
        let directory = self.images_dir(id);
        match fs::read_dir(&directory).and_then(Iterator::collect) {
            Ok(files) => Ok(files),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(storage_failed("listing", &directory, error)),
        }
    }

    /// What the last run of the app left behind when it ended in the middle of a write: such files can hold notes, too. Only what nobody has
    /// touched for `unchanged_for`: another app on the same library may be writing.
    fn tidy(&self, id: &DocumentId, unchanged_for: Duration) {
        let directory = self.document_dir(id);
        for directory in [&directory, &self.images_dir(id)] {
            remove_left_over(directory, None, unchanged_for);
        }
        if !is_unchanged_for(&directory.join(NEXT_DOCUMENT_FILE), unchanged_for) {
            return;
        }
        let _guard = self.lock_meta();
        // Without bookkeeping that can be read nothing tells which text is the right one: a repair looks at both.
        if let Ok(Some(meta)) = self.read_meta(id)
            && let Err(error) = BookText::in_folder(&directory).settle(meta.next_text.as_deref())
        {
            tracing::warn!(service = SERVICE, doc_id = %id, error = %error, "a new text still waits to take its place");
        }
    }
}

impl DocumentReader for FsDocumentRepository {
    fn find(&self, id: &DocumentId) -> AppResult<Option<Document>> {
        let meta = self.read_meta(id)?;
        if meta.as_ref().is_some_and(|meta| meta.removed_at.is_some()) {
            return Ok(None);
        }
        let directory = self.document_dir(id);
        let text = BookText::in_folder(&directory);
        let mut document: Option<Document> = parse_optional(text.path(), text.read(meta.as_ref().and_then(|meta| meta.next_text.as_deref()))?)?;
        if document.is_none() && meta.is_some() {
            return Err(AppError::new(ErrorName::DocumentDamaged).with_detail(format!("{} is missing", text.path().display())));
        }
        if let Some(document) = &mut document {
            let own_name = meta.and_then(|meta| meta.custom_title);
            document.title = own_name.unwrap_or_else(|| book_title(Some(&document.title), &document.source_file_name));
        }
        Ok(document)
    }

    fn find_summary(&self, id: &DocumentId) -> AppResult<Option<DocumentSummary>> {
        Ok(self.read_listed_meta(id)?.map(|meta| self.summary(id.clone(), meta)))
    }

    fn find_meta(&self, id: &DocumentId) -> AppResult<Option<DocumentMeta>> {
        Ok(self.read_listed_meta(id)?.map(|stored| stored.meta()))
    }

    fn find_original_pdf(&self, id: &DocumentId) -> AppResult<Option<Vec<u8>>> {
        read_optional(&self.document_dir(id).join(ORIGINAL_PDF_FILE))
    }

    fn open_original_pdf(&self, id: &DocumentId) -> AppResult<Option<OriginalPdf>> {
        let path = self.document_dir(id).join(ORIGINAL_PDF_FILE);
        match fs::File::open(&path).and_then(|file| Ok((file.metadata()?.len(), file))) {
            Ok((length, file)) => Ok(Some(OriginalPdf { reader: Box::new(file), length })),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(storage_failed("opening", &path, error)),
        }
    }

    fn find_image(&self, id: &DocumentId, image: &ImageId) -> AppResult<Option<Vec<u8>>> {
        if self.read_listed_meta(id)?.is_none() {
            return Ok(None);
        }
        read_optional(&self.images_dir(id).join(image.as_str()))
    }

    fn find_pending_figures(&self, id: &DocumentId) -> AppResult<Option<PendingFigures>> {
        read_json(&self.document_dir(id).join(PENDING_FIGURES_FILE))
    }

    fn list_named(&self, options: ListOptions, is_meant: &dyn Fn(&str, &str) -> bool) -> AppResult<Page<DocumentSummary>> {
        let limit = options.limit_or_default();
        let offset = options.offset.unwrap_or(0);
        let is_meant = |meta: &StoredMeta| meta.removed_at.is_none() && is_meant(meta.shown_title(), &meta.source_file_name);
        let mut metas: Vec<(DocumentId, StoredMeta)> = self.read_all_metas()?.into_iter().filter(|(_, meta)| is_meant(meta)).collect();
        metas.sort_by(|(a_id, a), (b_id, b)| b.last_opened_at.cmp(&a.last_opened_at).then_with(|| a_id.cmp(b_id)));
        let total = metas.len();
        let items = metas.into_iter().skip(offset).take(limit).map(|(id, meta)| self.summary(id, meta)).collect();
        Ok(Page { items, total, limit, offset })
    }

    fn list_damaged(&self) -> AppResult<Vec<DamagedBook>> {
        Ok(self.read_library()?.damaged.into_iter().map(|id| self.damaged_book(id)).collect())
    }

    fn find_damaged(&self, id: &DocumentId, now: Timestamp) -> AppResult<Option<DamagedDocument>> {
        let directory = self.document_dir(id);
        let Some(files) = self.read_meta_files(id)? else { return Ok(None) };
        let (is_damaged, meta, next) = match self.parse_meta(id, &files) {
            Ok(stored) => (false, stored.meta(), stored.next_text),
            Err(_) => {
                let Salvaged { meta, next_text, .. } = salvage(&files.meta, now);
                (true, meta, next_text)
            }
        };
        let text = BookText::in_folder(&directory);
        let document = text.read(next.as_deref())?.and_then(|bytes| parse::<Document>(text.path(), &bytes).ok());
        Ok((is_damaged || document.is_none()).then_some(DamagedDocument { meta, document }))
    }

    fn list_removed(&self) -> AppResult<Vec<DocumentId>> {
        Ok(self.read_all_metas()?.into_iter().filter(|(_, meta)| meta.removed_at.is_some()).map(|(id, _)| id).collect())
    }

    fn library_usage(&self) -> AppResult<Vec<DocumentBytes>> {
        let listed = self.read_all_metas()?.into_iter().filter(|(_, meta)| meta.removed_at.is_none());
        listed.map(|(id, _)| Ok(DocumentBytes { bytes: self.document_bytes(&id)?, document_id: id })).collect()
    }
}

impl DocumentWriter for FsDocumentRepository {
    fn save(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta) -> AppResult<()> {
        let directory = self.document_dir(&document.id);
        fs::create_dir_all(&directory).map_err(|error| storage_failed("creating", &directory, error))?;
        self.mend_original_pdf(&document.id, original_pdf)?;
        {
            let _guard = self.lock_meta();
            match self.read_or_put_aside(&document.id)? {
                Some(saved) => {
                    let merged = meta.clone().merged_with_saved(&saved.meta(), document.sentence_count());
                    self.write_book(document, &merged, saved.removed_at, saved.next_text.as_deref())?;
                }
                None => self.write_book(document, meta, None, None)?,
            }
        }
        self.delete_unused_images(document)
    }

    /// All of it under the lock that `delete` holds, so a deleted document never comes back.
    fn replace(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> AppResult<()> {
        {
            let _guard = self.lock_meta();
            let Some(saved) = self.read_meta(&document.id)? else {
                return Err(AppError::new(ErrorName::DocumentNotFound).with_detail(format!("document {} was deleted while it was cleaned again", document.id)));
            };
            self.mend_original_pdf(&document.id, original_pdf)?;
            let merged = meta.clone().merged_with_moved(&saved.meta(), document.sentence_count(), moved);
            self.write_book(document, &merged, saved.removed_at, saved.next_text.as_deref())?;
        }
        self.delete_unused_images(document)
    }

    /// The bytes never change for an id, so a copy that differs, or that the disk can't read any more, was damaged.
    fn mend_original_pdf(&self, id: &DocumentId, original_pdf: &[u8]) -> AppResult<bool> {
        let path = self.document_dir(id).join(ORIGINAL_PDF_FILE);
        if has_bytes(&path, original_pdf).unwrap_or(false) {
            return Ok(false);
        }
        write_atomically(&path, original_pdf).map_err(|error| storage_failed("writing", &path, error))?;
        Ok(true)
    }

    fn save_image(&self, id: &DocumentId, image: &EncodedImage) -> AppResult<()> {
        let directory = self.images_dir(id);
        fs::create_dir_all(&directory).map_err(|error| storage_failed("creating", &directory, error))?;
        let path = directory.join(image.id.as_str());
        // The id is the hash of the bytes, so an existing file is the same picture, unless it was cut off.
        if fs::metadata(&path).is_ok_and(|found| found.is_file() && found.len() == image.bytes.len() as u64) {
            return Ok(());
        }
        write_atomically(&path, &image.bytes).map_err(|error| storage_failed("writing", &path, error))
    }

    fn save_pending_figures(&self, id: &DocumentId, pending: Option<&PendingFigures>) -> AppResult<()> {
        let directory = self.document_dir(id);
        let path = directory.join(PENDING_FIGURES_FILE);
        let Some(pending) = pending else {
            return match remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(storage_failed("deleting", &path, error)),
                _ => Ok(()),
            };
        };
        fs::create_dir_all(&directory).map_err(|error| storage_failed("creating", &directory, error))?;
        write_json(&path, pending)
    }

    /// Under the lock that `delete` holds, so a deleted document never comes back.
    fn add_images(&self, id: &DocumentId, cleaner_version: u32, images: &[(BlockId, FigureImage)], pending: Option<&PendingFigures>) -> AppResult<()> {
        let _guard = self.lock_meta();
        let Some(meta) = self.read_meta(id)? else { return Ok(()) };
        let directory = self.document_dir(id);
        let (text, next) = (BookText::in_folder(&directory), meta.next_text.as_deref());
        let document: Option<Document> = parse_optional(text.path(), text.read(next)?)?;
        let Some(mut document) = document.filter(|document| document.cleaner_version == cleaner_version) else {
            return Ok(());
        };
        if !images.is_empty() {
            text.settle(next)?;
            document.set_images(images);
            write_json(text.path(), &document)?;
        }
        self.save_pending_figures(id, pending)
    }

    /// Under the lock that `delete` holds, so a deleted document never comes back.
    fn save_length(&self, id: &DocumentId, length: &BookLength) -> AppResult<()> {
        let _guard = self.lock_meta();
        let Some(meta) = self.read_meta(id)? else { return Ok(()) };
        if !length.belongs_to(self.cleaner_version(id, &meta), meta.sentence_count) {
            return Ok(());
        }
        write_json(&self.document_dir(id).join(LENGTH_FILE), length)
    }

    fn set_custom_title(&self, id: &DocumentId, title: Option<&str>) -> AppResult<()> {
        self.change_stored(id, |meta| {
            meta.custom_title = title.map(String::from);
            Ok(())
        })
    }

    fn update_meta(&self, id: &DocumentId, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<()> {
        self.change_stored(id, |stored| change_meta(stored, change))
    }

    fn update_meta_of(&self, id: &DocumentId, cleaner_version: u32, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<bool> {
        let mut is_same = false;
        self.change_stored(id, |stored| {
            is_same = self.cleaner_version(id, stored) == cleaner_version;
            if is_same { change_meta(stored, change) } else { Ok(()) }
        })?;
        Ok(is_same)
    }

    fn mark_opened(&self, id: &DocumentId, opened_at: Timestamp) -> AppResult<()> {
        self.change_stored(id, |meta| {
            meta.last_opened_at = opened_at;
            Ok(())
        })
    }

    fn set_removed(&self, id: &DocumentId, removed_at: Option<Timestamp>) -> AppResult<()> {
        self.change_stored(id, |meta| {
            meta.removed_at = removed_at;
            Ok(())
        })
    }

    /// A file that stays behind is only wasted space, so it fails nothing.
    fn delete_unused_images(&self, document: &Document) -> AppResult<()> {
        let used: HashSet<&str> = document.blocks.iter().filter_map(|block| block.image.as_ref()).map(|image| image.id.as_str()).collect();
        for file in self.image_files(&document.id)? {
            if !file.file_name().to_str().is_some_and(|name| used.contains(name)) {
                let _ = remove_file(&file.path());
            }
        }
        // Only succeeds when it is empty.
        let _ = fs::remove_dir(self.images_dir(&document.id));
        Ok(())
    }

    fn delete_unfinished(&self, unchanged_for: Duration) -> AppResult<usize> {
        let mut deleted = 0;
        for id in self.document_ids()? {
            if self.document_dir(&id).join(META_FILE).exists() {
                self.tidy(&id, unchanged_for);
            } else if !self.changed_within(&id, unchanged_for) {
                self.delete(&id)?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }

    fn delete(&self, id: &DocumentId) -> AppResult<()> {
        let directory = self.document_dir(id);
        let meta_path = directory.join(META_FILE);
        let _guard = self.lock_meta();
        match remove_file(&meta_path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(storage_failed("deleting", &meta_path, error)),
        }
        match fs::remove_dir_all(&directory) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(storage_failed("deleting", &directory, error)),
        }
    }
}

/// Never holds the whole file: a PDF can be large.
fn has_bytes(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    let mut file = fs::File::open(path)?;
    if file.metadata()?.len() != bytes.len() as u64 {
        return Ok(false);
    }
    let mut buffer = vec![0; COMPARED_BYTES];
    for expected in bytes.chunks(COMPARED_BYTES) {
        let found = &mut buffer[..expected.len()];
        file.read_exact(found)?;
        if found != expected {
            return Ok(false);
        }
    }
    Ok(true)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> AppResult<Option<T>> {
    parse_optional(path, read_optional(path)?)
}

fn parse_optional<T: DeserializeOwned>(path: &Path, bytes: Option<Vec<u8>>) -> AppResult<Option<T>> {
    bytes.map(|bytes| parse(path, &bytes)).transpose()
}

fn parse<T: DeserializeOwned>(path: &Path, bytes: &[u8]) -> AppResult<T> {
    serde_json::from_slice(bytes).map_err(|error| damaged(ErrorName::DocumentDamaged, path, &error))
}

fn change_meta(stored: &mut StoredMeta, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<()> {
    let mut meta = stored.meta();
    change(&mut meta)?;
    stored.set_meta(meta);
    Ok(())
}

fn to_json<T: Serialize>(path: &Path, value: &T) -> AppResult<Vec<u8>> {
    serde_json::to_vec(value).map_err(|error| storage_failed("serializing", path, error))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    write_atomically(path, &to_json(path, value)?).map_err(|error| storage_failed("writing", path, error))
}
