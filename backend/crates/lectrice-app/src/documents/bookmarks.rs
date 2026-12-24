use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, Bookmark, Clock, DocumentId, DocumentReader, DocumentWriter, ErrorName, SentenceId, set_bookmark};
use tracing::info;

use super::at_sentence::change_at_sentence;
use crate::{RequestContext, UseCase};

/// One book's bookmarks, in the order of the book.
pub struct ListBookmarks {
    reader: Arc<dyn DocumentReader>,
}

impl ListBookmarks {
    pub fn new(reader: Arc<dyn DocumentReader>) -> Self {
        Self { reader }
    }
}

impl UseCase for ListBookmarks {
    const NAME: &'static str = "ListBookmarks";
    type Args = DocumentId;
    type Output = Vec<Bookmark>;

    fn run(&self, ctx: &RequestContext, id: DocumentId) -> AppResult<Vec<Bookmark>> {
        let meta = self.reader.find_meta(&id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, bookmarks = meta.bookmarks.len(), "bookmarks listed");
        Ok(meta.bookmarks)
    }
}

#[derive(Clone)]
pub struct SetBookmarkArgs {
    pub id: DocumentId,
    pub sentence_id: SentenceId,
    /// The note as typed; one with nothing to see in it takes the bookmark's note away. `None` only marks the sentence: a bookmark that is
    /// there stays as it is, with its note, and comes back in the answer. So no press on a bookmark sign can delete a note.
    pub note: Option<String>,
}

/// Marks a sentence, or gives its bookmark another note when one is written, and returns the bookmark as it is kept. The note is never logged.
pub struct SetBookmark {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    clock: Arc<dyn Clock>,
}

impl SetBookmark {
    pub fn new(reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>, clock: Arc<dyn Clock>) -> Self {
        Self { reader, writer, clock }
    }
}

impl UseCase for SetBookmark {
    const NAME: &'static str = "SetBookmark";
    type Args = SetBookmarkArgs;
    type Output = Bookmark;

    fn run(&self, ctx: &RequestContext, args: SetBookmarkArgs) -> AppResult<Bookmark> {
        let SetBookmarkArgs { id, sentence_id, note } = args;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, sentence_id = sentence_id.0, changes_note = note.is_some(), "setting bookmark");
        let now = self.clock.now();
        let mut kept = None;
        change_at_sentence(self.reader.as_ref(), self.writer.as_ref(), &id, sentence_id, &mut |meta, sentence_id| {
            kept = Some(set_bookmark(&mut meta.bookmarks, sentence_id, note.as_deref(), now)?);
            Ok(())
        })?;
        info!(service = Self::NAME, doc_id = %id, sentence_id = sentence_id.0, "bookmark saved");
        kept.ok_or_else(|| AppError::new(ErrorName::Internal).with_detail("the bookkeeping was not changed"))
    }
}

#[derive(Debug, Clone)]
pub struct DeleteBookmarkArgs {
    pub id: DocumentId,
    pub sentence_id: SentenceId,
}

/// Takes a sentence's bookmark away; one that isn't there is fine.
pub struct DeleteBookmark {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
}

impl DeleteBookmark {
    pub fn new(reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>) -> Self {
        Self { reader, writer }
    }
}

impl UseCase for DeleteBookmark {
    const NAME: &'static str = "DeleteBookmark";
    type Args = DeleteBookmarkArgs;
    type Output = ();

    fn run(&self, ctx: &RequestContext, args: DeleteBookmarkArgs) -> AppResult<()> {
        let DeleteBookmarkArgs { id, sentence_id } = args;
        let deleted = change_at_sentence(self.reader.as_ref(), self.writer.as_ref(), &id, sentence_id, &mut |meta, sentence_id| {
            meta.bookmarks.retain(|bookmark| bookmark.sentence_id != sentence_id);
            Ok(())
        });
        if let Err(error) = deleted
            && !error.is(ErrorName::SentenceNotFound)
        {
            return Err(error);
        }
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, sentence_id = sentence_id.0, "bookmark deleted");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use lectrice_domain::{DocumentMeta, PlaceFinder};

    use super::*;
    use crate::documents::fakes::{InMemoryStore, Library, Step, at, id_for};
    use crate::documents::relocate::relocate;
    use crate::documents::{GetDocument, GetDocumentArgs, SaveReadingPosition, SaveReadingPositionArgs};

    fn ctx() -> RequestContext {
        RequestContext::new("test")
    }

    fn set(library: &Library, id: &DocumentId, sentence: u32, note: Option<&str>) -> AppResult<Bookmark> {
        let service = SetBookmark::new(library.reader(), library.writer(), library.clock());
        service.run(&ctx(), SetBookmarkArgs { id: id.clone(), sentence_id: SentenceId(sentence), note: note.map(String::from) })
    }

    fn delete(library: &Library, id: &DocumentId, sentence: u32) -> AppResult<()> {
        DeleteBookmark::new(library.reader(), library.writer()).run(&ctx(), DeleteBookmarkArgs { id: id.clone(), sentence_id: SentenceId(sentence) })
    }

    fn list(library: &Library, id: &DocumentId) -> Vec<(u32, Option<String>)> {
        let bookmarks = ListBookmarks::new(library.reader()).run(&ctx(), id.clone()).unwrap();
        bookmarks.into_iter().map(|bookmark| (bookmark.sentence_id.0, bookmark.note)).collect()
    }

    #[test]
    fn a_bookmark_is_set_noted_and_deleted() {
        let library = Library::new(1);
        let id = library.add_book();
        // 4 is the cue of the code block.
        for sentence in [4, 1] {
            set(&library, &id, sentence, None).unwrap();
        }
        library.clock.set(at(900));
        let noted = set(&library, &id, 4, Some(" The\u{202e}  Tides \r\n rise")).unwrap();
        assert_eq!((noted.note.as_deref(), noted.created_at, noted.noted_at), (Some("The Tides\nrise"), at(100), Some(at(900))));
        assert_eq!(list(&library, &id), [(1, None), (4, Some("The Tides\nrise".into()))]);
        library.clock.set(at(950));
        assert_eq!(set(&library, &id, 4, Some("The Tides\nrise ")).unwrap(), noted, "nothing to see has changed");
        assert_eq!(set(&library, &id, 4, None).unwrap(), noted, "a press on its sign never touches the note");
        assert_eq!(set(&library, &id, 4, Some(&"é".repeat(1_001))).unwrap().note, Some("é".repeat(1_000)));
        assert_eq!(set(&library, &id, 4, Some("\u{200b} ")).unwrap(), Bookmark::new(SentenceId(4), at(100)));

        delete(&library, &id, 1).unwrap();
        delete(&library, &id, 1).unwrap();
        assert_eq!(list(&library, &id), [(4, None)]);
    }

    #[test]
    fn unknown_sentences_and_books_are_refused() {
        let library = Library::new(1);
        let id = library.add_book();
        assert_eq!(set(&library, &id, 5, None).unwrap_err().primary(), ErrorName::SentenceNotFound);
        assert_eq!(set(&library, &id_for(9), 0, None).unwrap_err().primary(), ErrorName::DocumentNotFound);
        assert_eq!(delete(&library, &id_for(9), 0).unwrap_err().primary(), ErrorName::DocumentNotFound);
        library.writer().set_removed(&id, Some(at(200))).unwrap();
        assert_eq!(ListBookmarks::new(library.reader()).run(&ctx(), id).unwrap_err().primary(), ErrorName::DocumentNotFound);
    }

    #[test]
    fn bookmarks_stay_when_the_book_is_cleaned_again_or_removed_and_brought_back() {
        let library = Library::new(1);
        let id = library.add_book();
        set(&library, &id, 2, Some("Tides")).unwrap();
        library.cleaner.set_version(2);
        GetDocument::new(library.deps()).run(&ctx(), GetDocumentArgs { id: id.clone() }).unwrap();
        library.writer().set_removed(&id, Some(at(200))).unwrap();
        library.writer().set_removed(&id, None).unwrap();
        assert_eq!(list(&library, &id), [(2, Some("Tides".into()))]);
    }

    /// The book is cleaned again after the client asked and before its place is written; the new cleaning has a line more at the start.
    #[test]
    fn a_place_set_while_a_cleaned_again_book_is_saved_stays_at_its_text() {
        let library = Library::new(1);
        let id = library.add_book();
        set(&library, &id, 1, None).unwrap();
        let clean_again = |store: &InMemoryStore, id: &DocumentId| {
            let old = store.document(id).unwrap();
            let mut newer = old.clone();
            newer.cleaner_version += 1;
            let mut first = newer.blocks[0].clone();
            first.sentences[0].text = format!("New in {}", newer.cleaner_version);
            newer.blocks.insert(0, first);
            let sentences = newer.blocks.iter_mut().flat_map(|block| block.sentences.iter_mut().chain(&mut block.cue));
            sentences.zip(0..).for_each(|(sentence, id)| sentence.id = SentenceId(id));
            let (old_places, places) = (PlaceFinder::new(&old), PlaceFinder::new(&newer));
            store.replace(&newer, b"", &DocumentMeta::added(at(100)), &|id| relocate(&old_places, &places, id)).unwrap();
        };
        let clean_before_the_next_change = || {
            let (store, id, is_due) = (library.store.clone(), id.clone(), AtomicBool::new(true));
            library.hook.set(move |step| {
                if step == Step::Updating && is_due.swap(false, Ordering::SeqCst) {
                    clean_again(&store, &id);
                }
            });
        };

        clean_before_the_next_change();
        assert_eq!(set(&library, &id, 2, Some("Two")).unwrap().sentence_id, SentenceId(3));
        assert_eq!(list(&library, &id), [(2, None), (3, Some("Two".into()))]);

        clean_before_the_next_change();
        delete(&library, &id, 2).unwrap();
        assert_eq!(list(&library, &id), [(4, Some("Two".into()))]);

        clean_before_the_next_change();
        let args = SaveReadingPositionArgs { id: id.clone(), sentence_id: SentenceId(4), listened: true };
        SaveReadingPosition::new(library.reader(), library.writer(), library.clock()).run(&ctx(), args).unwrap();
        assert_eq!(library.store.summary(&id).unwrap().last_sentence_id, Some(SentenceId(5)));
    }
}
