use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::sync::lock;
use lectrice_domain::{
    AppResult, BlockId, BookLength, DamagedBook, DamagedDocument, Document, DocumentBytes, DocumentId, DocumentMeta, DocumentReader, DocumentSummary,
    DocumentWriter, EncodedImage, FigureImage, ImageId, ListOptions, OriginalPdf, Page, PendingFigures, SentenceId, Timestamp,
};

/// Keeps the last few parsed documents in memory in front of a library, because every audio request
/// (and so every read-ahead step) looks its document up. Saving or renaming a document drops its cached copy.
/// Positions and opened times live outside `document.json`, so they don't touch the cache.
pub struct CachedLibrary<L> {
    inner: Arc<L>,
    capacity: usize,
    state: Mutex<CacheState>,
}

#[derive(Default)]
struct CacheState {
    /// Most recently used first.
    recent: VecDeque<Arc<Document>>,
    /// Bumped by every change, so a read that raced with a save isn't cached.
    saves: u64,
}

type ChangeMeta<'a> = &'a mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>;

impl<L> CachedLibrary<L> {
    pub fn new(inner: Arc<L>, capacity: usize) -> Self {
        Self { inner, capacity, state: Mutex::default() }
    }

    /// Only whole `Arc`s are pushed and removed under the lock, so a poisoned lock still holds a valid list.
    fn lock(&self) -> MutexGuard<'_, CacheState> {
        lock(&self.state)
    }

    fn cached(&self, id: &DocumentId) -> (Option<Arc<Document>>, u64) {
        let mut state = self.lock();
        let saves = state.saves;
        let Some(index) = state.recent.iter().position(|document| document.id == *id) else {
            return (None, saves);
        };
        let document = state.recent.remove(index);
        if let Some(document) = &document {
            state.recent.push_front(document.clone());
        }
        (document, saves)
    }

    fn remember(&self, document: Arc<Document>, saves_before_read: u64) {
        let mut state = self.lock();
        if self.capacity == 0 || state.saves != saves_before_read {
            return;
        }
        state.recent.retain(|cached| cached.id != document.id);
        state.recent.push_front(document);
        state.recent.truncate(self.capacity);
    }

    /// Runs `update` with `change`. Only another name changes the document that `find` gives.
    fn forget_if_renamed<T>(&self, id: &DocumentId, change: ChangeMeta<'_>, update: impl FnOnce(ChangeMeta<'_>) -> AppResult<T>) -> AppResult<T> {
        let mut is_renamed = false;
        let updated = update(&mut |meta| {
            let before = meta.custom_title.clone();
            change(meta)?;
            is_renamed = meta.custom_title != before;
            Ok(())
        });
        if is_renamed {
            self.forget(id);
        }
        updated
    }

    fn forget(&self, id: &DocumentId) {
        let mut state = self.lock();
        state.saves += 1;
        state.recent.retain(|cached| cached.id != *id);
    }
}

impl<L: DocumentReader> DocumentReader for CachedLibrary<L> {
    fn find(&self, id: &DocumentId) -> AppResult<Option<Document>> {
        Ok(self.find_shared(id)?.map(Arc::unwrap_or_clone))
    }

    fn find_shared(&self, id: &DocumentId) -> AppResult<Option<Arc<Document>>> {
        let (cached, saves) = self.cached(id);
        if cached.is_some() {
            return Ok(cached);
        }
        let found = self.inner.find_shared(id)?;
        if let Some(document) = &found {
            self.remember(document.clone(), saves);
        }
        Ok(found)
    }

    fn find_summary(&self, id: &DocumentId) -> AppResult<Option<DocumentSummary>> {
        self.inner.find_summary(id)
    }

    fn find_meta(&self, id: &DocumentId) -> AppResult<Option<DocumentMeta>> {
        self.inner.find_meta(id)
    }

    fn find_original_pdf(&self, id: &DocumentId) -> AppResult<Option<Vec<u8>>> {
        self.inner.find_original_pdf(id)
    }

    fn open_original_pdf(&self, id: &DocumentId) -> AppResult<Option<OriginalPdf>> {
        self.inner.open_original_pdf(id)
    }

    fn find_image(&self, id: &DocumentId, image: &ImageId) -> AppResult<Option<Vec<u8>>> {
        self.inner.find_image(id, image)
    }

    fn find_pending_figures(&self, id: &DocumentId) -> AppResult<Option<PendingFigures>> {
        self.inner.find_pending_figures(id)
    }

    fn list_named(&self, options: ListOptions, is_meant: &dyn Fn(&str, &str) -> bool) -> AppResult<Page<DocumentSummary>> {
        self.inner.list_named(options, is_meant)
    }

    fn list_damaged(&self) -> AppResult<Vec<DamagedBook>> {
        self.inner.list_damaged()
    }

    fn find_damaged(&self, id: &DocumentId, now: Timestamp) -> AppResult<Option<DamagedDocument>> {
        self.inner.find_damaged(id, now)
    }

    fn list_removed(&self) -> AppResult<Vec<DocumentId>> {
        self.inner.list_removed()
    }

    fn library_usage(&self) -> AppResult<Vec<DocumentBytes>> {
        self.inner.library_usage()
    }
}

impl<L: DocumentWriter> DocumentWriter for CachedLibrary<L> {
    /// Forgets before and after writing: a read during the write can't be cached either way (see `saves`).
    fn save(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta) -> AppResult<()> {
        self.forget(&document.id);
        let saved = self.inner.save(document, original_pdf, meta);
        self.forget(&document.id);
        saved
    }

    fn replace(&self, document: &Document, original_pdf: &[u8], meta: &DocumentMeta, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> AppResult<()> {
        self.forget(&document.id);
        let saved = self.inner.replace(document, original_pdf, meta, moved);
        self.forget(&document.id);
        saved
    }

    fn mend_original_pdf(&self, id: &DocumentId, original_pdf: &[u8]) -> AppResult<bool> {
        self.inner.mend_original_pdf(id, original_pdf)
    }

    fn save_image(&self, id: &DocumentId, image: &EncodedImage) -> AppResult<()> {
        self.inner.save_image(id, image)
    }

    fn save_pending_figures(&self, id: &DocumentId, pending: Option<&PendingFigures>) -> AppResult<()> {
        self.inner.save_pending_figures(id, pending)
    }

    fn add_images(&self, id: &DocumentId, cleaner_version: u32, images: &[(BlockId, FigureImage)], pending: Option<&PendingFigures>) -> AppResult<()> {
        self.forget(id);
        let added = self.inner.add_images(id, cleaner_version, images, pending);
        self.forget(id);
        added
    }

    fn save_length(&self, id: &DocumentId, length: &BookLength) -> AppResult<()> {
        self.inner.save_length(id, length)
    }

    /// The name is part of the document that `find` gives.
    fn set_custom_title(&self, id: &DocumentId, title: Option<&str>) -> AppResult<()> {
        self.forget(id);
        let renamed = self.inner.set_custom_title(id, title);
        self.forget(id);
        renamed
    }

    fn update_meta(&self, id: &DocumentId, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<()> {
        self.forget_if_renamed(id, change, |change| self.inner.update_meta(id, change))
    }

    fn update_meta_of(&self, id: &DocumentId, cleaner_version: u32, change: &mut dyn FnMut(&mut DocumentMeta) -> AppResult<()>) -> AppResult<bool> {
        self.forget_if_renamed(id, change, |change| self.inner.update_meta_of(id, cleaner_version, change))
    }

    fn mark_opened(&self, id: &DocumentId, opened_at: Timestamp) -> AppResult<()> {
        self.inner.mark_opened(id, opened_at)
    }

    /// A removed document must not be served from memory.
    fn set_removed(&self, id: &DocumentId, removed_at: Option<Timestamp>) -> AppResult<()> {
        self.forget(id);
        let changed = self.inner.set_removed(id, removed_at);
        self.forget(id);
        changed
    }

    fn delete_unused_images(&self, document: &Document) -> AppResult<()> {
        self.inner.delete_unused_images(document)
    }

    /// None of them was ever listed, so none is in memory.
    fn delete_unfinished(&self, unchanged_for: Duration) -> AppResult<usize> {
        self.inner.delete_unfinished(unchanged_for)
    }

    fn delete(&self, id: &DocumentId) -> AppResult<()> {
        self.forget(id);
        let deleted = self.inner.delete(id);
        self.forget(id);
        deleted
    }
}
