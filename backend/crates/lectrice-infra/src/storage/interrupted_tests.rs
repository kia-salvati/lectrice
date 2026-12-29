//! The app ends, or the disk refuses a change, at every single change of the disk while a book is saved. Whatever is there afterwards, its
//! place and its notes stand at their sentences, and the next start leaves nothing behind.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use lectrice_domain::{
    AppResult, BackupBook, Block, BlockKind, BookLength, Bookmark, DamagedDocument, Document, DocumentId, DocumentMeta, DocumentReader, DocumentWriter,
    FigureImage, ImageFormat, ImageId, Sentence, SentenceId, Timestamp, WaitingPlaces, add_waiting,
};
use tempfile::TempDir;

use super::atomic_file::stops::{Stop, stop_at};
use super::{FsDocumentRepository, FsWaitingPlaces};

const PDF: &[u8] = b"%PDF-1.7 invented";
const SENTENCES: u32 = 6;
/// The newer cleaning has so many sentences more at the start.
const NEW_AT_START: u32 = 3;
const PLACE: &str = "Tide 4.";

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_timestamp(seconds, 0).unwrap()
}

fn id() -> DocumentId {
    DocumentId::parse(&"a".repeat(64)).unwrap()
}

/// Version 1 has the sentences "Tide 0." to "Tide 5.", every later one more at the start.
fn text(cleaner_version: u32) -> Document {
    let new = (cleaner_version - 1) * NEW_AT_START;
    let texts = (0..new).map(|index| format!("New {index}.")).chain((0..SENTENCES).map(|index| format!("Tide {index}.")));
    let blocks = (0..).zip(texts).map(|(id, text)| Block {
        id,
        kind: BlockKind::Paragraph,
        level: None,
        page_index: 1,
        spoken: true,
        text: None,
        sentences: vec![Sentence { id: SentenceId(id), text, page_index: 1, speech_text: None }],
        cue: None,
        image: None,
    });
    let blocks = blocks.collect();
    Document {
        id: id(),
        title: "Tides".into(),
        source_file_name: "tides.pdf".into(),
        page_count: 1,
        cleaner_version,
        pages: Vec::new(),
        toc: Vec::new(),
        blocks,
    }
}

fn text_at(document: &Document, sentence: SentenceId) -> String {
    document.blocks[sentence.0 as usize].sentences[0].text.clone()
}

/// The number that a sentence of one version has in a later one.
fn moved(from: u32, to: u32) -> impl Fn(SentenceId) -> Option<SentenceId> {
    move |id| Some(SentenceId(id.0 + (to - from) * NEW_AT_START))
}

/// Notes at the sentences 1, 2 and 5, each of which names its sentence, and a place.
fn bookkeeping(note_chars: usize) -> DocumentMeta {
    let note = |id: u32| format!("Tide {id}. {}", "é".repeat(note_chars));
    let mark = |id: u32| Bookmark { note: Some(note(id)), noted_at: Some(at(9)), ..Bookmark::new(SentenceId(id), at(8)) };
    DocumentMeta { last_sentence_id: Some(SentenceId(4)), listened_at: Some(at(7)), bookmarks: [1, 2, 5].map(mark).into(), ..DocumentMeta::added(at(1)) }
}

struct Library {
    data_dir: TempDir,
}

impl Library {
    fn empty() -> Self {
        Self { data_dir: TempDir::new().unwrap() }
    }

    /// A book in version 1. Its bookkeeping is so large that the place has a file of its own, if `is_large`.
    fn with_book(is_large: bool) -> Self {
        let library = Self::empty();
        let books = library.books();
        let meta = bookkeeping(if is_large { 20_000 } else { 9 });
        books.save(&text(1), PDF, &DocumentMeta { last_sentence_id: Some(SentenceId(0)), ..meta }).unwrap();
        set_place(&books, 4).unwrap();
        assert_eq!(library.file("place.json").exists(), is_large);
        library
    }

    /// As after a start.
    fn books(&self) -> FsDocumentRepository {
        FsDocumentRepository::new(self.data_dir.path())
    }

    fn file(&self, name: &str) -> PathBuf {
        self.data_dir.path().join("library").join(id().as_str()).join(name)
    }

    /// The version of the book, after a look whether everything stands where it belongs.
    fn version(&self, books: &FsDocumentRepository, step: &str) -> u32 {
        let (document, meta) = (books.find(&id()).unwrap().unwrap(), books.find_meta(&id()).unwrap().unwrap());
        let summary = books.find_summary(&id()).unwrap().unwrap();
        assert_eq!(summary.cleaner_version, document.cleaner_version, "{step}");
        let left = BookLength::of(&document).progress_at(meta.last_sentence_id);
        assert!(summary.reading.is_none_or(|reading| reading == left), "{step}: numbers of another text");
        assert_places(&document, &meta, step);
        document.cleaner_version
    }

    fn start(&self) -> FsDocumentRepository {
        let books = self.books();
        books.delete_unfinished(Duration::ZERO).unwrap();
        books
    }

    /// The next start, after which nothing may be left of what was cut short.
    fn clean_start(&self, step: &str) -> FsDocumentRepository {
        let books = self.start();
        for entry in fs::read_dir(self.file("")).into_iter().flatten() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let known = ["document.json", "length.json", "meta.json", "meta.damaged.json", "original.pdf", "place.json"];
            assert!(known.contains(&name.as_str()), "{step}: {name}");
        }
        books
    }
}

fn set_place(books: &FsDocumentRepository, sentence: u32) -> AppResult<()> {
    books.update_meta(&id(), &mut |meta| {
        meta.last_sentence_id = Some(SentenceId(sentence));
        Ok(())
    })
}

fn assert_places(document: &Document, meta: &DocumentMeta, step: &str) {
    assert_eq!(meta.last_sentence_id.map(|place| text_at(document, place)).as_deref(), Some(PLACE), "{step}");
    let marked: Vec<String> = meta.bookmarks.iter().map(|mark| text_at(document, mark.sentence_id)).collect();
    assert_eq!(marked, ["Tide 1.", "Tide 2.", "Tide 5."], "{step}");
    for (mark, text) in meta.bookmarks.iter().zip(&marked) {
        assert!(mark.note.as_ref().is_some_and(|note| note.starts_with(text)), "{step}: a note at {text}");
    }
}

/// Runs `check` with everything that can happen to a change of the disk, until there is no further one. Returns how many there are.
fn at_every_change(mut check: impl FnMut(usize, Stop, &str) -> bool) -> usize {
    let mut changes = 0;
    for stop in [Stop::Killed, Stop::Refused] {
        changes = (0..).take_while(|&at| check(at, stop, &format!("{stop:?} at change {at}"))).count();
    }
    changes
}

fn update(books: &FsDocumentRepository, from: u32, to: u32) -> AppResult<()> {
    books.replace(&text(to), PDF, &DocumentMeta::added(at(20)), &moved(from, to))
}

#[test]
fn an_update_that_is_cut_short_leaves_the_places_at_their_text() {
    for is_large in [false, true] {
        let changes = at_every_change(|change, stop, step| {
            let library = Library::with_book(is_large);
            let books = library.books();
            let Some(updated) = stop_at(change, stop, || update(&books, 1, 2)) else { return false };

            let version = library.version(&books, step);
            if stop == Stop::Refused {
                assert_eq!(version, if updated.is_ok() { 2 } else { 1 }, "{step}: it says what is so");
            }
            assert_eq!(library.version(&library.books(), step), version, "{step}: the next start");
            let books = library.clean_start(step);
            assert_eq!(library.version(&books, step), version, "{step}: after it");
            if version == 1 {
                update(&books, 1, 2).unwrap();
            }
            assert_eq!(library.version(&books, step), 2, "{step}: the next opening");
            true
        });
        assert!(changes >= 5, "{changes}");
    }
}

/// The text of the book is whole and its bookkeeping isn't, so the repair has to move the places from the one text to the other.
#[test]
fn a_repair_that_is_cut_short_can_be_made_again() {
    let repair = |books: &FsDocumentRepository| {
        let DamagedDocument { meta, document } = books.find_damaged(&id(), at(50))?.expect("it is damaged");
        let from = document.expect("its text is whole").cleaner_version;
        let new = text(from + 1);
        books.save(&new, PDF, &DocumentMeta::added(at(20)).merged_with_moved(&meta, new.sentence_count(), &moved(from, from + 1)))
    };
    let changes = at_every_change(|change, stop, step| {
        let library = Library::with_book(false);
        let whole = fs::read(library.file("meta.json")).unwrap();
        fs::write(library.file("meta.json"), &whole[..whole.len() - 1]).unwrap();
        let books = library.books();
        if stop_at(change, stop, || repair(&books)).is_none() {
            return false;
        }
        let books = library.start();
        if !books.list_damaged().unwrap().is_empty() {
            repair(&books).unwrap();
        }
        assert_eq!(library.version(&library.clean_start(step), step), 2, "{step}");
        true
    });
    assert!(changes >= 6, "{changes}");
}

#[test]
fn a_new_book_that_is_cut_short_is_there_with_its_places_or_not_at_all() {
    at_every_change(|change, stop, step| {
        let library = Library::empty();
        // As when a restored backup waited for this PDF.
        let import = || library.books().save(&text(1), PDF, &bookkeeping(9));
        if stop_at(change, stop, import).is_none() {
            return false;
        }
        let books = library.clean_start(step);
        if books.find_summary(&id()).unwrap().is_some() {
            assert_eq!(library.version(&books, step), 1, "{step}");
        } else {
            assert!(!library.file("").exists(), "{step}");
        }
        true
    });
}

/// Every change of the bookkeeping alone, also right after an update whose text hasn't taken its place.
#[test]
fn a_removal_an_undo_and_a_place_that_are_cut_short_leave_the_places_at_their_text() {
    let changes = at_every_change(|change, stop, step| {
        let library = Library::with_book(true);
        let books = library.books();
        let changed = stop_at(change, stop, || {
            let _ = update(&books, 1, 2);
            let version = books.find_summary(&id())?.unwrap().cleaner_version;
            books.set_removed(&id(), Some(at(30)))?;
            books.set_removed(&id(), None)?;
            set_place(&books, if version == 1 { 4 } else { 4 + NEW_AT_START })
        });
        if changed.is_none() {
            return false;
        }
        for books in [library.books(), library.clean_start(step)] {
            books.set_removed(&id(), None).unwrap();
            library.version(&books, step);
        }
        true
    });
    assert!(changes >= 12, "{changes}");
}

/// Another program holds `document.json`, so the new text can't take its place for a while.
#[test]
fn a_text_that_waits_for_its_place_counts_and_nothing_goes_over_it() {
    let library = Library::with_book(true);
    let books = library.books();
    let in_the_way = library.file("document.json");
    fs::remove_file(&in_the_way).unwrap();
    fs::create_dir_all(in_the_way.join("held")).unwrap();

    update(&books, 1, 2).unwrap();
    for change in ["", "a place", "a removal", "a start"] {
        match change {
            "a place" => set_place(&books, 4 + NEW_AT_START).unwrap(),
            "a removal" => {
                books.set_removed(&id(), Some(at(30))).unwrap();
                books.set_removed(&id(), None).unwrap();
            }
            "a start" => drop(library.start()),
            _ => {}
        }
        assert_eq!(library.version(&library.books(), change), 2, "after {change:?}");
        assert!(library.file("document.next.json").exists());
    }
    assert!(update(&books, 2, 3).is_err() && library.version(&books, "a second update") == 2);
    let figure = FigureImage { id: ImageId::from_digest(&[1; 32], ImageFormat::Png), width: 3, height: 2, column_share: 0.5 };
    let add_image = || books.add_images(&id(), 2, &[(0, figure.clone())], None);
    assert!(add_image().is_err());

    fs::remove_dir_all(&in_the_way).unwrap();
    add_image().unwrap();
    assert!(in_the_way.is_file() && !library.file("document.next.json").exists());
    assert_eq!(books.find(&id()).unwrap().unwrap().blocks[0].image, Some(figure));
    update(&books, 2, 3).unwrap();
    set_place(&books, 4 + 2 * NEW_AT_START).unwrap();
    assert_eq!(library.version(&library.clean_start("free again"), "free again"), 3);
}

/// The bookkeeping that names a waiting text is damaged before that takes its place.
#[test]
fn a_repair_finds_the_text_that_waits_for_its_place() {
    let cut_short = |change| {
        let library = Library::with_book(false);
        stop_at(change, Stop::Killed, || update(&library.books(), 1, 2)).map(|_| library)
    };
    // Cut short at the change by which the text would have taken its place.
    let library = (0..).map_while(cut_short).filter(|library| library.file("document.next.json").exists()).last().unwrap();
    let whole = fs::read(library.file("meta.json")).unwrap();
    fs::write(library.file("meta.json"), &whole[..whole.len() - 1]).unwrap();

    let found = library.books().find_damaged(&id(), at(50)).unwrap().unwrap();
    assert_places(&found.document.unwrap(), &found.meta, "damaged");
}

#[test]
fn what_a_cut_short_restore_left_behind_goes_with_the_next_change_of_the_waiting_places() {
    let library = Library::empty();
    let data_dir = library.data_dir.path();
    let waiting = FsWaitingPlaces::new(data_dir);
    let book = BackupBook::new(id(), "Tides".into(), &bookkeeping(9), Some(&text(1)));
    let add = || {
        waiting.update(&mut |books| {
            add_waiting(books, [book.clone()]);
        })
    };
    let names = || fs::read_dir(data_dir).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
    fs::write(data_dir.join(".tmpAnother"), "of someone else").unwrap();
    let mut left_behind = 0;
    for change in 0.. {
        if stop_at(change, Stop::Killed, add).is_none() {
            break;
        }
        left_behind += names().len() - 1;
        assert!(waiting.all().unwrap().is_empty());
        waiting.forget_all().unwrap();
        assert_eq!(names(), [".tmpAnother"], "change {change}");
    }
    assert_eq!(left_behind, 2);
    assert!(waiting.all().unwrap() == [book]);
}
