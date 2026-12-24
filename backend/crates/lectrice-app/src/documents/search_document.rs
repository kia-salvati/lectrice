use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lectrice_domain::{AppError, AppResult, Cancellation, DocumentId, DocumentReader, ErrorName, FoldedBook, SearchPage, find_in_notes};
use tracing::info;

use crate::sync::lock;
use crate::{RequestContext, UseCase};

/// Matches per answer.
const PAGE_SIZE: usize = 100;
/// How often a search that waits for the one before it looks whether it was given up.
const WAIT_TICK: Duration = Duration::from_millis(20);

/// The book that was searched last, ready for the next search: whoever types a word asks for it letter by letter. One search works with
/// it at a time, so only one book is in memory; forgetting it waits for no search.
#[derive(Default)]
pub struct SearchMemory {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    /// `None` while a search works with it.
    kept: Option<Searched>,
    running: Option<Running>,
}

struct Running {
    id: DocumentId,
    /// The book is gone or the memory is needed, so what the search has read is not kept.
    is_forgotten: bool,
}

struct Searched {
    id: DocumentId,
    /// The text of a book only changes with it.
    cleaner_version: u32,
    book: FoldedBook,
}

impl SearchMemory {
    /// For a book that is gone.
    pub fn forget(&self, id: &DocumentId) {
        self.drop_if(|searched| searched == id);
    }

    /// For a phone that runs short of memory; the next search makes it again.
    pub fn clear(&self) {
        self.drop_if(|_| true);
    }

    fn drop_if(&self, is_meant: impl Fn(&DocumentId) -> bool) {
        let mut state = lock(&self.state);
        state.kept.take_if(|searched| is_meant(&searched.id));
        if let Some(running) = &mut state.running {
            running.is_forgotten |= is_meant(&running.id);
        }
    }

    /// Waits for the search before this one, whose book the turn then has.
    fn turn(&self, id: &DocumentId, cancellation: &Cancellation) -> AppResult<SearchTurn<'_>> {
        let mut state = lock(&self.state);
        while state.running.is_some() {
            cancellation.check()?;
            state = self.changed.wait_timeout(state, WAIT_TICK).unwrap_or_else(PoisonError::into_inner).0;
        }
        cancellation.check()?;
        state.running = Some(Running { id: id.clone(), is_forgotten: false });
        Ok(SearchTurn { memory: self, searched: state.kept.take().filter(|searched| searched.id == *id) })
    }
}

/// A search under way. Its book goes back into the memory at the end, however it ends.
struct SearchTurn<'a> {
    memory: &'a SearchMemory,
    searched: Option<Searched>,
}

impl Drop for SearchTurn<'_> {
    fn drop(&mut self) {
        let mut state = lock(&self.memory.state);
        let is_forgotten = state.running.take().is_some_and(|running| running.is_forgotten);
        state.kept = self.searched.take().filter(|_| !is_forgotten);
        self.memory.changed.notify_all();
    }
}

#[derive(Clone)]
pub struct SearchDocumentArgs {
    pub id: DocumentId,
    /// As typed; more than 200 characters are cut.
    pub query: String,
    /// How many matches to leave out, for the next page of them.
    pub offset: usize,
}

/// Finds words in the shown text of one book and in the notes at its bookmarks. A search that is given up ends at once, and the next one uses what it had read. The words
/// are never logged.
pub struct SearchDocument {
    reader: Arc<dyn DocumentReader>,
    memory: Arc<SearchMemory>,
}

impl SearchDocument {
    pub fn new(reader: Arc<dyn DocumentReader>, memory: Arc<SearchMemory>) -> Self {
        Self { reader, memory }
    }
}

impl UseCase for SearchDocument {
    const NAME: &'static str = "SearchDocument";
    type Args = SearchDocumentArgs;
    type Output = SearchPage;

    fn run(&self, ctx: &RequestContext, args: SearchDocumentArgs) -> AppResult<SearchPage> {
        let SearchDocumentArgs { id, query, offset } = args;
        let started = Instant::now();
        // Before the book is looked up, so that one that is removed from now on is forgotten.
        let mut turn = self.memory.turn(&id, &ctx.cancellation)?;
        let document = self.reader.find_shared(&id)?.ok_or_else(|| {
            turn.searched = None;
            AppError::new(ErrorName::DocumentNotFound)
        })?;

        turn.searched.take_if(|searched| searched.cleaner_version != document.cleaner_version);
        let is_ready = turn.searched.is_some();
        let searched = turn.searched.get_or_insert_with(|| Searched { id: id.clone(), cleaner_version: document.cleaner_version, book: FoldedBook::default() });
        searched.book.complete(&document.blocks, &ctx.cancellation)?;
        let mut page = searched.book.find(&document.blocks, &query, offset, PAGE_SIZE, &ctx.cancellation)?;
        if offset == 0 {
            let bookmarks = self.reader.find_meta(&id)?.map(|meta| meta.bookmarks).unwrap_or_default();
            page.notes = find_in_notes(&document, &bookmarks, &query, &ctx.cancellation)?;
        }
        let duration_ms = started.elapsed().as_millis();
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, query_chars = query.chars().count(), offset, total = page.total, items = page.items.len(), notes = page.notes.len(), is_ready, duration_ms, "document searched");
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use lectrice_domain::{Cancellation, SentenceId};

    use super::*;
    use crate::documents::fakes::{Library, at, id_for};
    use crate::documents::{GetDocument, GetDocumentArgs, SetBookmark, SetBookmarkArgs};

    fn search(library: &Library, memory: &Arc<SearchMemory>, cancellation: &Cancellation, id: &DocumentId, query: &str) -> AppResult<SearchPage> {
        let args = SearchDocumentArgs { id: id.clone(), query: query.into(), offset: 0 };
        SearchDocument::new(library.reader(), memory.clone()).run(&RequestContext::cancellable("test", cancellation.clone()), args)
    }

    fn remembered(memory: &SearchMemory) -> Option<(DocumentId, u32)> {
        lock(&memory.state).kept.as_ref().map(|searched| (searched.id.clone(), searched.cleaner_version))
    }

    #[test]
    fn the_book_searched_last_is_remembered_until_it_is_cleaned_again_or_gone() {
        let library = Library::new(1);
        let id = library.add_book();
        let memory = Arc::new(SearchMemory::default());
        let go = Cancellation::default();

        let page = search(&library, &memory, &go, &id, "TWO").unwrap();
        assert_eq!((page.total, page.items[0].sentence_id, page.items[0].before.as_str()), (1, SentenceId(2), "One. "));
        assert_eq!(remembered(&memory), Some((id.clone(), 1)));

        library.cleaner.set_version(2);
        GetDocument::new(library.deps()).run(&RequestContext::new("test"), GetDocumentArgs { id: id.clone() }).unwrap();
        assert_eq!(search(&library, &memory, &go, &id, "let x").unwrap().total, 1);
        assert_eq!(remembered(&memory), Some((id.clone(), 2)));

        library.writer().set_removed(&id, Some(at(200))).unwrap();
        assert_eq!(search(&library, &memory, &go, &id, "two").err().unwrap().primary(), ErrorName::DocumentNotFound);
        assert_eq!(remembered(&memory), None);
        assert_eq!(search(&library, &memory, &go, &id_for(9), "two").err().unwrap().primary(), ErrorName::DocumentNotFound);
    }

    #[test]
    fn a_note_is_found_as_it_is_now_and_only_on_the_first_page() {
        let library = Library::new(1);
        let id = library.add_book();
        let write = |note: &str| {
            let args = SetBookmarkArgs { id: id.clone(), sentence_id: SentenceId(3), note: Some(note.into()) };
            SetBookmark::new(library.reader(), library.writer(), library.clock()).run(&RequestContext::new("test"), args).unwrap()
        };
        let service = SearchDocument::new(library.reader(), Arc::default());
        let find = |offset| service.run(&RequestContext::new("test"), SearchDocumentArgs { id: id.clone(), query: "tide".into(), offset }).unwrap();
        write("Low\ntide at two");

        let page = find(0);
        assert_eq!((page.total, page.items.len(), page.notes.len()), (0, 0, 1), "the book itself doesn't say it");
        let found = &page.notes[0];
        assert_eq!((found.sentence_id, found.before.as_str(), found.matched.as_str(), found.after.as_str()), (SentenceId(3), "Low ", "tide", " at two"));
        assert!(find(1).notes.is_empty());

        write("");
        assert!(find(0).notes.is_empty());
    }

    #[test]
    fn a_search_nobody_waits_for_is_given_up() {
        let library = Library::new(1);
        let id = library.add_book();
        let given_up = Cancellation::default();
        given_up.cancel();
        assert_eq!(search(&library, &Arc::default(), &given_up, &id, "two").err().unwrap().primary(), ErrorName::RequestCancelled);
    }

    #[test]
    fn forgetting_a_book_waits_for_no_search_and_the_next_search_waits_for_its_turn() {
        let library = Library::new(1);
        let id = library.add_book();
        let memory = Arc::new(SearchMemory::default());
        let go = Cancellation::default();
        search(&library, &memory, &go, &id, "two").unwrap();

        let running = memory.turn(&id, &go).unwrap();
        assert!(running.searched.is_some(), "it goes on with what was read before");
        memory.forget(&id_for(9));
        memory.forget(&id);
        let given_up = Cancellation::default();
        std::thread::scope(|scope| {
            let waits = scope.spawn(|| search(&library, &memory, &given_up, &id, "two").err().map(|error| error.primary()));
            std::thread::sleep(WAIT_TICK * 2);
            assert!(!waits.is_finished());
            given_up.cancel();
            assert_eq!(waits.join().unwrap(), Some(ErrorName::RequestCancelled));
        });
        drop(running);

        assert_eq!(remembered(&memory), None, "the search that ran keeps nothing of a book that is gone");
        assert_eq!(search(&library, &memory, &go, &id, "two").unwrap().total, 1);
        assert_eq!(remembered(&memory), Some((id, 1)));
    }
}
