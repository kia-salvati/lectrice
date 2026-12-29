use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use lectrice_domain::{
    AppError, AppResult, Block, BlockKind, BookLength, Bookmark, BoundingBox, Document, DocumentId, DocumentMeta, DocumentReader, DocumentWriter, EncodedImage,
    ErrorName, FailedUpdate, FigureImage, FigureRegion, ImageFormat, ImageId, ListOptions, PageLabel, PendingFigure, PendingFigures, Sentence, SentenceId,
    Timestamp, TocEntry,
};
use lectrice_infra::FsDocumentRepository;
use tempfile::TempDir;

const PDF_BYTES: &[u8] = b"%PDF-1.7 fake";

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_timestamp(seconds, 0).unwrap()
}

fn id_for(n: u8) -> DocumentId {
    DocumentId::parse(&format!("{n:064x}")).unwrap()
}

fn sentence(id: u32, text: &str) -> Sentence {
    Sentence { id: SentenceId(id), text: text.to_string(), page_index: 3, speech_text: None }
}

fn document(id: DocumentId) -> Document {
    Document {
        id,
        title: "A Book".into(),
        source_file_name: "a-book.pdf".into(),
        page_count: 12,
        cleaner_version: 1,
        pages: vec![PageLabel { index: 3, label: "1".into() }],
        toc: vec![TocEntry { id: 0, title: "Chapter 1".into(), level: 1, sentence_id: SentenceId(0), page_index: 3 }],
        blocks: vec![
            Block {
                id: 0,
                kind: BlockKind::Paragraph,
                level: None,
                page_index: 3,
                spoken: true,
                text: None,
                sentences: vec![sentence(0, "One."), sentence(1, "Two.")],
                cue: None,
                image: None,
            },
            Block {
                id: 1,
                kind: BlockKind::Code,
                level: None,
                page_index: 3,
                spoken: false,
                text: Some("x = 1".into()),
                sentences: vec![sentence(2, "x = 1")],
                cue: Some(sentence(3, "Code example.")),
                image: None,
            },
        ],
    }
}

fn meta(opened: i64) -> DocumentMeta {
    DocumentMeta { last_opened_at: at(opened), ..DocumentMeta::added(at(1)) }
}

type Place = (SentenceId, Option<Timestamp>);

fn moved_to(sentence: u32) -> Place {
    (SentenceId(sentence), None)
}

fn save_position(repository: &FsDocumentRepository, id: &DocumentId, (sentence_id, listened_at): Place) -> AppResult<()> {
    repository.update_meta(id, &mut |meta| {
        (meta.last_sentence_id, meta.listened_at) = (Some(sentence_id), listened_at);
        Ok(())
    })
}

fn file_names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn unfinished_imports_are_deleted_and_books_stay_removed_ones_too() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    assert_eq!(repository.delete_unfinished(Duration::ZERO).unwrap(), 0, "no library yet");
    for id in [1, 2] {
        repository.save(&document(id_for(id)), PDF_BYTES, &meta(5)).unwrap();
    }
    repository.set_removed(&id_for(2), Some(at(9))).unwrap();
    repository.save_image(&id_for(3), &picture(1)).unwrap();

    assert_eq!(repository.delete_unfinished(Duration::from_secs(600)).unwrap(), 0, "another app may be writing it");
    assert_eq!(repository.delete_unfinished(Duration::ZERO).unwrap(), 1);

    assert_eq!(file_names(&data_dir.path().join("library")), [id_for(1).to_string(), id_for(2).to_string()]);
}

#[test]
fn the_pictures_of_an_unfinished_update_go_without_a_trace() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    let folder = data_dir.path().join("library").join(saved.id.as_str());
    let before = file_names(&folder);
    repository.save_image(&saved.id, &picture(1)).unwrap();

    repository.delete_unused_images(&saved).unwrap();

    assert_eq!(file_names(&folder), before);
}

#[test]
fn saved_document_round_trips() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));

    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();

    assert_eq!(repository.find(&saved.id).unwrap(), Some(saved.clone()));
    assert_eq!(repository.find_original_pdf(&saved.id).unwrap().as_deref(), Some(PDF_BYTES));
    let summary = repository.find_summary(&saved.id).unwrap().unwrap();
    assert_eq!(summary.title, "A Book");
    assert_eq!(summary.source_file_name, "a-book.pdf");
    assert_eq!(summary.page_count, 12);
    assert_eq!(summary.sentence_count, 4);
    assert_eq!(summary.added_at, at(1));
    assert_eq!(summary.last_opened_at, at(5));
    assert_eq!(summary.last_sentence_id, None);
}

#[test]
fn unknown_document_is_none() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());

    assert_eq!(repository.find(&id_for(9)).unwrap(), None);
    assert_eq!(repository.find_summary(&id_for(9)).unwrap(), None);
    assert_eq!(repository.find_original_pdf(&id_for(9)).unwrap(), None);
}

#[test]
fn library_layout_has_only_the_four_files() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));

    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &saved.id, moved_to(2)).unwrap();
    repository.mark_opened(&saved.id, at(8)).unwrap();

    let directory = data_dir.path().join("library").join(saved.id.as_str());
    assert_eq!(file_names(&directory), ["document.json", "length.json", "meta.json", "original.pdf"]);
}

#[test]
fn failed_write_leaves_no_partial_or_temp_files() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    let directory = data_dir.path().join("library").join(saved.id.as_str());
    fs::create_dir_all(directory.join("document.next.json")).unwrap();

    let error = repository.save(&saved, PDF_BYTES, &meta(5)).unwrap_err();

    assert_eq!(error.primary(), ErrorName::StorageFailed);
    assert_eq!(file_names(&directory), ["document.next.json", "original.pdf"]);
    assert!(directory.join("document.next.json").is_dir());
    assert_eq!(repository.find_summary(&saved.id).unwrap(), None);
}

#[test]
fn position_and_opened_at_are_saved() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();

    save_position(&repository, &saved.id, moved_to(3)).unwrap();
    repository.mark_opened(&saved.id, at(42)).unwrap();

    let summary = FsDocumentRepository::new(data_dir.path()).find_summary(&saved.id).unwrap().unwrap();
    assert_eq!(summary.last_sentence_id, Some(SentenceId(3)));
    assert_eq!(summary.last_opened_at, at(42));
    assert_eq!(summary.added_at, at(1));
}

#[test]
fn updating_meta_of_unknown_document_is_not_found() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());

    let error = repository.mark_opened(&id_for(7), at(1)).unwrap_err();

    assert_eq!(error.primary(), ErrorName::DocumentNotFound);
}

#[test]
fn list_recent_is_empty_without_a_library() {
    let data_dir = TempDir::new().unwrap();
    let page = FsDocumentRepository::new(data_dir.path()).list_recent(ListOptions::default()).unwrap();

    assert!(page.items.is_empty());
    assert_eq!((page.total, page.limit, page.offset), (0, 20, 0));
}

#[test]
fn list_recent_orders_by_last_opened_and_paginates() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    for (n, opened) in [(1, 10), (2, 30), (3, 20), (4, 40), (5, 5)] {
        repository.save(&document(id_for(n)), PDF_BYTES, &meta(opened)).unwrap();
    }
    repository.mark_opened(&id_for(5), at(50)).unwrap();
    fs::create_dir_all(data_dir.path().join("library").join("not-a-document")).unwrap();

    let first = repository.list_recent(ListOptions { limit: Some(2), offset: None }).unwrap();
    let second = repository.list_recent(ListOptions { limit: Some(2), offset: Some(2) }).unwrap();
    let last = repository.list_recent(ListOptions { limit: Some(2), offset: Some(4) }).unwrap();

    let ids = |page: &lectrice_domain::Page<lectrice_domain::DocumentSummary>| page.items.iter().map(|item| item.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&first), [id_for(5), id_for(4)]);
    assert_eq!(ids(&second), [id_for(2), id_for(3)]);
    assert_eq!(ids(&last), [id_for(1)]);
    assert_eq!((first.total, first.limit, first.offset), (5, 2, 0));
    assert_eq!((last.total, last.offset), (5, 4));
}

#[test]
fn document_without_meta_is_not_in_the_library() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    fs::remove_file(data_dir.path().join("library").join(saved.id.as_str()).join("meta.json")).unwrap();

    assert_eq!(repository.find_summary(&saved.id).unwrap(), None);
    assert_eq!(repository.list_recent(ListOptions::default()).unwrap().total, 0);
}

/// Review L5: re-cleaning read the meta, worked for seconds, then saved it whole, losing a position saved meanwhile.
#[test]
fn saving_again_keeps_a_position_and_open_recorded_meanwhile() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    let read_before_recleaning = meta(5);
    repository.save(&saved, PDF_BYTES, &read_before_recleaning).unwrap();

    save_position(&repository, &saved.id, moved_to(2)).unwrap();
    repository.mark_opened(&saved.id, at(42)).unwrap();
    repository.save(&saved, PDF_BYTES, &read_before_recleaning).unwrap();

    let summary = repository.find_summary(&saved.id).unwrap().unwrap();
    assert_eq!((summary.last_sentence_id, summary.last_opened_at, summary.added_at), (Some(SentenceId(2)), at(42), at(1)));
}

#[test]
fn saving_again_drops_a_saved_position_the_new_document_lacks() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let mut saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &saved.id, moved_to(3)).unwrap();

    saved.blocks.truncate(1);
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();

    assert_eq!(repository.find_summary(&saved.id).unwrap().unwrap().last_sentence_id, None);
}

/// A removed document is hidden everywhere but `list_removed`, keeps its files and comes back when restored.
#[test]
fn a_removed_document_is_hidden_until_restored() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    repository.save(&document(id_for(2)), PDF_BYTES, &meta(6)).unwrap();

    repository.set_removed(&saved.id, Some(at(9))).unwrap();

    assert_eq!(repository.find(&saved.id).unwrap(), None);
    assert_eq!(repository.find_summary(&saved.id).unwrap(), None);
    assert_eq!(repository.list_recent(ListOptions::default()).unwrap().total, 1);
    assert_eq!(repository.list_removed().unwrap(), std::slice::from_ref(&saved.id));
    assert_eq!(repository.library_usage().unwrap().iter().map(|usage| usage.document_id.clone()).collect::<Vec<_>>(), [id_for(2)]);
    repository.save(&saved, PDF_BYTES, &meta(7)).unwrap();
    assert_eq!(repository.find_summary(&saved.id).unwrap(), None, "saving keeps it removed");

    repository.set_removed(&saved.id, None).unwrap();

    assert_eq!(repository.find(&saved.id).unwrap(), Some(saved.clone()));
    assert!(repository.list_removed().unwrap().is_empty());
}

#[test]
fn a_deleted_document_is_gone_with_its_folder() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();

    repository.delete(&saved.id).unwrap();

    assert!(!data_dir.path().join("library").join(saved.id.as_str()).exists());
    assert_eq!(repository.find_summary(&saved.id).unwrap(), None);
    repository.delete(&saved.id).unwrap();
}

/// A document's disk use is its four files.
#[test]
fn library_usage_is_the_size_of_the_four_files() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    let folder = data_dir.path().join("library").join(saved.id.as_str());
    let expected: u64 = ["original.pdf", "document.json", "meta.json", "length.json"].iter().map(|file| fs::metadata(folder.join(file)).unwrap().len()).sum();

    assert_eq!(repository.library_usage().unwrap()[0].bytes, expected);
}

/// The summary tells the cleaner version; a `meta.json` from before v0.2 gets it from `document.json`.
#[test]
fn the_summary_has_the_cleaner_version_also_for_old_meta_files() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = Document { cleaner_version: 4, ..document(id_for(1)) };
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    assert_eq!(repository.find_summary(&saved.id).unwrap().unwrap().cleaner_version, 4);

    let meta_path = data_dir.path().join("library").join(saved.id.as_str()).join("meta.json");
    let mut stored: serde_json::Value = serde_json::from_slice(&fs::read(&meta_path).unwrap()).unwrap();
    stored.as_object_mut().unwrap().remove("cleanerVersion");
    fs::write(&meta_path, serde_json::to_vec(&stored).unwrap()).unwrap();

    assert_eq!(repository.find_summary(&saved.id).unwrap().unwrap().cleaner_version, 4);
    assert_eq!(repository.list_recent(ListOptions::default()).unwrap().items[0].cleaner_version, 4);
}

fn picture(n: u8) -> EncodedImage {
    EncodedImage { id: ImageId::from_digest(&[n; 32], ImageFormat::Png), width: 30, height: 20, bytes: vec![n; 100] }
}

fn document_with(id: DocumentId, image: &EncodedImage) -> Document {
    let mut document = document(id);
    let image = FigureImage { id: image.id.clone(), width: image.width, height: image.height, column_share: 1.0 };
    document.blocks.push(Block {
        id: 2,
        kind: BlockKind::Figure,
        level: None,
        page_index: 3,
        spoken: false,
        text: None,
        sentences: Vec::new(),
        cue: None,
        image: Some(image),
    });
    document
}

#[test]
fn figures_are_files_of_their_book_and_go_when_unused_or_deleted() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let id = id_for(1);
    let (old, new) = (picture(1), picture(2));
    repository.save_image(&id, &old).unwrap();
    assert_eq!(repository.find_image(&id, &old.id).unwrap(), None, "the book isn't in the library yet");
    repository.save(&document_with(id.clone(), &old), PDF_BYTES, &meta(5)).unwrap();
    assert_eq!(repository.find_image(&id, &old.id).unwrap(), Some(old.bytes.clone()));
    let with_one = repository.library_usage().unwrap()[0].bytes;

    repository.save_image(&id, &new).unwrap();
    repository.save(&document_with(id.clone(), &new), PDF_BYTES, &meta(6)).unwrap();
    assert_eq!(repository.find_image(&id, &old.id).unwrap(), None);
    assert_eq!(repository.find_image(&id, &new.id).unwrap(), Some(new.bytes.clone()));
    assert!(with_one > 100 && repository.library_usage().unwrap()[0].bytes == with_one, "images count as disk use");

    repository.set_removed(&id, Some(at(9))).unwrap();
    assert_eq!(repository.find_image(&id, &new.id).unwrap(), None, "hidden with its book");
    repository.delete(&id).unwrap();
    assert!(!data_dir.path().join("library").join(id.as_str()).exists());
}

#[test]
fn a_picture_that_was_cut_off_is_whole_when_it_is_saved_again() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let (id, image) = (id_for(1), picture(1));
    repository.save_image(&id, &image).unwrap();
    repository.save(&document_with(id.clone(), &image), PDF_BYTES, &meta(5)).unwrap();
    let file = data_dir.path().join("library").join(id.as_str()).join("images").join(image.id.as_str());
    fs::write(&file, &image.bytes[..3]).unwrap();

    repository.save_image(&id, &image).unwrap();

    assert_eq!(repository.find_image(&id, &image.id).unwrap(), Some(image.bytes));
}

#[test]
fn a_figure_drawn_later_gets_its_image_in_the_saved_book() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let id = id_for(1);
    let drawn = picture(1);
    let complete = document_with(id.clone(), &drawn);
    let mut incomplete = complete.clone();
    let image = incomplete.blocks[2].image.take().unwrap();
    let bbox = BoundingBox { left: 1.0, bottom: 2.0, right: 3.0, top: 4.0 };
    let region = FigureRegion { pdf_page: 3, bbox, quarter_turns: 0, column_share: 1.0 };
    let pending = PendingFigures { cleaner_version: 1, redraws: 0, drawn_bytes: 7, figures: vec![PendingFigure { block: 2, region }] };
    repository.save_pending_figures(&id, Some(&pending)).unwrap();
    repository.save(&incomplete, PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &id, moved_to(2)).unwrap();
    assert_eq!(repository.find_pending_figures(&id).unwrap(), Some(pending.clone()));

    repository.save_image(&id, &drawn).unwrap();
    repository.add_images(&id, 2, &[(2, image.clone())], None).unwrap();
    assert_eq!(repository.find(&id).unwrap(), Some(incomplete), "the images of another cleaning belong elsewhere");
    repository.add_images(&id, 1, &[(2, image.clone())], None).unwrap();

    assert_eq!(repository.find(&id).unwrap(), Some(complete));
    assert_eq!(repository.find_image(&id, &drawn.id).unwrap(), Some(drawn.bytes));
    assert_eq!(repository.find_pending_figures(&id).unwrap(), None);
    assert_eq!(repository.find_summary(&id).unwrap().unwrap().last_sentence_id, Some(SentenceId(2)));

    repository.delete(&id).unwrap();
    repository.add_images(&id, 1, &[(2, image)], Some(&pending)).unwrap();
    assert!(!data_dir.path().join("library").join(id.as_str()).exists(), "a deleted book doesn't come back");
}

#[test]
fn replacing_a_cleaned_again_document_moves_the_position_saved_by_then() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &saved.id, moved_to(3)).unwrap();

    repository.replace(&saved, PDF_BYTES, &meta(6), &|id| id.0.checked_sub(2).map(SentenceId)).unwrap();

    assert_eq!(repository.find_summary(&saved.id).unwrap().unwrap().last_sentence_id, Some(SentenceId(1)));
}

/// The library folder of a book saved by v0.4.0, written out as that version did.
fn saved_by_0_4_0(data_dir: &Path, book: &Document) -> std::path::PathBuf {
    let folder = data_dir.join("library").join(book.id.as_str());
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("original.pdf"), PDF_BYTES).unwrap();
    fs::write(folder.join("document.json"), serde_json::to_vec(book).unwrap()).unwrap();
    let meta = r#"{"addedAt":"2026-11-01T08:00:00Z","lastOpenedAt":"2026-12-01T09:30:00Z","lastSentenceId":2,"title":"A Book",
        "sourceFileName":"a-book.pdf","pageCount":12,"sentenceCount":4,"cleanerVersion":1}"#;
    fs::write(folder.join("meta.json"), meta).unwrap();
    folder.join("meta.json")
}

/// Its text has no numbers yet: the list doesn't wait for them, and they are kept once they were counted.
#[test]
fn a_book_of_an_older_version_gets_its_length_afterwards() {
    let data_dir = TempDir::new().unwrap();
    let book = document(id_for(1));
    saved_by_0_4_0(data_dir.path(), &book);
    let repository = FsDocumentRepository::new(data_dir.path());
    let reading = || repository.list_recent(ListOptions::default()).unwrap().items[0].reading.clone();
    assert_eq!(reading(), None);

    let of_another_text = BookLength::of(&Document { cleaner_version: 2, ..book.clone() });
    repository.save_length(&book.id, &of_another_text).unwrap();
    assert_eq!(reading(), None);

    let length = BookLength::of(&book);
    repository.save_length(&book.id, &length).unwrap();
    assert_eq!(reading(), Some(length.progress_at(Some(SentenceId(2)))));
    assert!(reading().unwrap().left.text.chars == 0 && reading().unwrap().is_finished, "the place is the last line of the code");

    repository.save_length(&id_for(7), &length).unwrap();
    assert!(!data_dir.path().join("library").join(id_for(7).as_str()).exists(), "a book that is gone doesn't come back");
}

#[test]
fn what_is_left_follows_the_place_and_a_new_text() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    let chars_left = || repository.find_summary(&saved.id).unwrap().unwrap().reading.unwrap().left.text.chars;
    assert_eq!(chars_left(), 8);
    save_position(&repository, &saved.id, moved_to(1)).unwrap();
    assert_eq!(chars_left(), 4);

    let mut newer = Document { cleaner_version: 2, ..saved.clone() };
    newer.blocks[0].sentences[1].text = "Two and a half.".into();
    repository.replace(&newer, PDF_BYTES, &meta(6), &Some).unwrap();
    assert_eq!(chars_left(), 15);
}

/// Only a number less to show, and it is counted again.
#[test]
fn a_damaged_length_file_costs_only_the_length() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let saved = document(id_for(1));
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    let path = data_dir.path().join("library").join(saved.id.as_str()).join("length.json");
    let whole = fs::read(&path).unwrap();
    for damaged in [&whole[..whole.len() / 2], b"", b"[]", b"{}"] {
        fs::write(&path, damaged).unwrap();
        let summary = repository.find_summary(&saved.id).unwrap().unwrap();
        assert_eq!((summary.title.as_str(), summary.reading), ("A Book", None));
        assert!(repository.list_damaged().unwrap().is_empty() && repository.find(&saved.id).unwrap().is_some());
    }
    repository.save_length(&saved.id, &BookLength::of(&saved)).unwrap();
    assert_eq!(fs::read(&path).unwrap(), whole);
}

#[test]
fn books_are_listed_by_a_rule_for_their_names() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    for number in 1..=5 {
        repository.save(&document(id_for(number)), PDF_BYTES, &meta(i64::from(number))).unwrap();
    }
    repository.set_custom_title(&id_for(2), Some("Shore Birds")).unwrap();
    repository.set_custom_title(&id_for(4), Some("Shore Lines")).unwrap();
    let shore = |title: &str, file_name: &str| title.starts_with("Shore") && file_name == "a-book.pdf";

    let page = repository.list_named(ListOptions { limit: Some(1), offset: Some(1) }, &shore).unwrap();

    assert_eq!((page.total, page.items.len(), page.items[0].title.as_str()), (2, 1, "Shore Birds"), "the newest first");
    assert_eq!(repository.list_recent(ListOptions::default()).unwrap().total, 5);
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn a_book_saved_by_0_4_0_loads_and_is_written_back_whole() {
    let data_dir = TempDir::new().unwrap();
    let book = document(id_for(1));
    let meta_path = saved_by_0_4_0(data_dir.path(), &book);
    let before = json(&meta_path);
    let repository = FsDocumentRepository::new(data_dir.path());

    let summary = repository.find_summary(&book.id).unwrap().unwrap();
    assert_eq!((summary.title.as_str(), summary.pdf_title.as_str()), ("A Book", "A Book"));
    assert_eq!((summary.last_sentence_id, summary.listened_at), (Some(SentenceId(2)), None));

    repository.mark_opened(&book.id, summary.last_opened_at).unwrap();
    assert_eq!(json(&meta_path), before, "nothing is added until there is something to say");

    repository.set_custom_title(&book.id, Some("Shore Birds")).unwrap();
    save_position(&repository, &book.id, (SentenceId(3), Some(at(77)))).unwrap();
    let mark = Bookmark { note: Some("Tides".into()), noted_at: Some(at(79)), ..Bookmark::new(SentenceId(1), at(78)) };
    repository
        .update_meta(&book.id, &mut |meta| {
            meta.bookmarks.push(mark.clone());
            Ok(())
        })
        .unwrap();
    let mut expected = before;
    expected["bookmarks"] = serde_json::json!([{ "sentenceId": 1, "createdAt": "1970-01-01T00:01:18Z", "note": "Tides", "notedAt": "1970-01-01T00:01:19Z" }]);
    expected["customTitle"] = "Shore Birds".into();
    expected["lastSentenceId"] = 3.into();
    expected["listenedAt"] = "1970-01-01T00:01:17Z".into();
    assert_eq!(json(&meta_path), expected);
}

#[test]
fn a_book_shows_its_own_name_and_its_document_keeps_the_pdfs() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let image = picture(1);
    let id = id_for(1);
    let complete = document_with(id.clone(), &image);
    let mut saved = complete.clone();
    let drawn_later = saved.blocks[2].image.take().unwrap();
    repository.save(&saved, PDF_BYTES, &meta(5)).unwrap();
    let document_path = data_dir.path().join("library").join(id.as_str()).join("document.json");

    repository.set_custom_title(&id, Some("Shore Birds")).unwrap();

    let assert_named = |step: &str| {
        assert_eq!(repository.find(&id).unwrap().unwrap().title, "Shore Birds", "{step}");
        assert_eq!(repository.find_shared(&id).unwrap().unwrap().title, "Shore Birds", "{step}");
        let summary = repository.find_summary(&id).unwrap().unwrap();
        assert_eq!((summary.title.as_str(), summary.pdf_title.as_str()), ("Shore Birds", "A Book"), "{step}");
        assert_eq!(repository.list_recent(ListOptions::default()).unwrap().items[0].title, "Shore Birds", "{step}");
        assert_eq!(json(&document_path)["title"], "A Book", "{step}");
    };
    assert_named("renamed");
    repository.save_image(&id, &image).unwrap();
    repository.add_images(&id, 1, &[(2, drawn_later)], None).unwrap();
    assert_named("a picture drawn later");
    repository.replace(&complete, PDF_BYTES, &meta(6), &Some).unwrap();
    assert_named("cleaned again");
    repository.set_removed(&id, Some(at(9))).unwrap();
    repository.set_removed(&id, None).unwrap();
    assert_named("removed and brought back");

    repository.set_custom_title(&id, None).unwrap();
    assert_eq!(repository.find(&id).unwrap().unwrap().title, "A Book");
}

/// The cleaning reads the bookkeeping, works for seconds, and then saves: what was saved meanwhile must win.
#[test]
fn a_name_and_a_place_saved_while_the_book_was_cleaned_again_are_kept() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    let read_before = DocumentMeta { custom_title: Some("First Name".into()), ..meta(5) };
    repository.save(&book, PDF_BYTES, &read_before).unwrap();
    save_position(&repository, &book.id, (SentenceId(3), Some(at(77)))).unwrap();
    repository.set_custom_title(&book.id, None).unwrap();

    repository.replace(&book, PDF_BYTES, &read_before, &|id| id.0.checked_sub(2).map(SentenceId)).unwrap();

    let summary = repository.find_summary(&book.id).unwrap().unwrap();
    assert_eq!((summary.last_sentence_id, summary.listened_at, summary.title.as_str()), (Some(SentenceId(1)), Some(at(77)), "A Book"));
}

#[test]
fn moving_without_listening_clears_the_time() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &book.id, (SentenceId(1), Some(at(77)))).unwrap();

    save_position(&repository, &book.id, moved_to(3)).unwrap();

    assert_eq!(repository.find_summary(&book.id).unwrap().unwrap().listened_at, None);
}

#[test]
fn the_original_pdf_is_read_piece_by_piece() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();

    let mut pdf = repository.open_original_pdf(&book.id).unwrap().unwrap();

    let mut read = Vec::new();
    pdf.reader.read_to_end(&mut read).unwrap();
    assert_eq!((pdf.length, read.as_slice()), (PDF_BYTES.len() as u64, PDF_BYTES));
    assert!(repository.open_original_pdf(&id_for(9)).unwrap().is_none());
}

/// Bookmarks and a place saved while the book was cleaned again all move in the one write that replaces it.
#[test]
fn bookmarks_move_with_a_book_that_was_cleaned_again_and_stay_through_an_undo() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    let mark =
        |sentence, note: Option<&str>| Bookmark { note: note.map(String::from), noted_at: note.map(|_| at(9)), ..Bookmark::new(SentenceId(sentence), at(9)) };
    let set = |bookmarks: Vec<Bookmark>| {
        repository.update_meta(&book.id, &mut |meta| {
            meta.bookmarks = bookmarks.clone();
            Ok(())
        })
    };
    set(vec![mark(0, Some("Ebb")), mark(2, Some("Tides")), mark(3, None)]).unwrap();

    repository.replace(&book, PDF_BYTES, &meta(6), &|id| id.0.checked_sub(2).map(SentenceId)).unwrap();
    repository.set_removed(&book.id, Some(at(9))).unwrap();
    assert_eq!(repository.find_meta(&book.id).unwrap(), None);
    repository.set_removed(&book.id, None).unwrap();

    let kept = [mark(0, Some("Ebb\n\nTides")), mark(1, None)];
    assert_eq!(repository.find_meta(&book.id).unwrap().unwrap().bookmarks, kept);
    let refused = repository.update_meta(&book.id, &mut |meta| {
        meta.bookmarks.clear();
        Err(AppError::new(ErrorName::RequestInvalid))
    });
    assert!(refused.is_err());
    assert_eq!(repository.find_meta(&book.id).unwrap().unwrap().bookmarks, kept, "a refused change writes nothing");
}

/// The most notes of the most and longest characters that one book can have.
fn full_of_notes() -> Vec<Bookmark> {
    let mark = |id| Bookmark { note: Some("🐦".repeat(1_000)), noted_at: Some(at(9)), ..Bookmark::new(SentenceId(id), at(8)) };
    (0..500).map(mark).collect()
}

/// A place is saved about once a sentence, so it must not write the notes each time.
#[test]
fn a_place_in_a_book_full_of_notes_is_saved_alone() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let id = id_for(1);
    let folder = data_dir.path().join("library").join(id.as_str());
    let written_whole = || fs::read(folder.join("meta.json")).unwrap();
    let place = || {
        let summary = FsDocumentRepository::new(data_dir.path()).find_summary(&id).unwrap().unwrap();
        (summary.last_sentence_id.unwrap(), summary.listened_at)
    };
    repository.save(&document(id.clone()), PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &id, moved_to(1)).unwrap();
    assert!(!folder.join("place.json").exists(), "a small file is written as a whole");
    let set_notes = |bookmarks: &[Bookmark]| {
        repository.update_meta(&id, &mut |meta| {
            meta.bookmarks = bookmarks.to_vec();
            Ok(())
        })
    };
    let notes = full_of_notes();
    set_notes(&notes).unwrap();
    let whole = written_whole();
    assert!(whole.len() > 2_000_000 && place() == moved_to(1));

    for sentence in [2, 3, 0] {
        save_position(&repository, &id, (SentenceId(sentence), Some(at(77)))).unwrap();
        assert_eq!(place(), (SentenceId(sentence), Some(at(77))));
    }
    assert!(written_whole() == whole && fs::metadata(folder.join("place.json")).unwrap().len() < 200);
    assert_eq!(repository.find_meta(&id).unwrap().unwrap().bookmarks, notes);
    let old_place = fs::read(folder.join("place.json")).unwrap();

    repository.mark_opened(&id, at(100)).unwrap();
    assert_eq!((json(&folder.join("meta.json"))["lastSentenceId"].as_u64(), place()), (Some(0), (SentenceId(0), Some(at(77)))), "the next whole write has it");
    save_position(&repository, &id, moved_to(3)).unwrap();
    fs::write(folder.join("place.json"), &old_place).unwrap();
    assert_eq!(place(), (SentenceId(0), Some(at(77))), "one that belongs to another meta.json says nothing");
    for torn in [&old_place[..old_place.len() / 2], b""] {
        fs::write(folder.join("place.json"), torn).unwrap();
        assert_eq!(place(), (SentenceId(0), Some(at(77))), "nor does a damaged one");
    }

    save_position(&repository, &id, moved_to(3)).unwrap();
    repository.set_removed(&id, Some(at(200))).unwrap();
    repository.set_removed(&id, None).unwrap();
    assert_eq!(place(), moved_to(3));
    save_position(&repository, &id, moved_to(2)).unwrap();
    repository.replace(&document(id.clone()), PDF_BYTES, &meta(6), &|id| id.0.checked_sub(1).map(SentenceId)).unwrap();
    assert_eq!(place(), moved_to(1), "cleaned again");
    save_position(&repository, &id, moved_to(2)).unwrap();
    repository.save(&document(id.clone()), PDF_BYTES, &meta(6)).unwrap();
    assert_eq!(place(), moved_to(2), "added again");
    set_notes(&[]).unwrap();
    assert_eq!((place(), folder.join("place.json").exists()), (moved_to(2), false));
}

/// As on a bad sector, with the wrong rights, or while another program has it: a folder can be neither read, replaced nor deleted as a file.
#[test]
fn a_file_of_the_place_that_cannot_be_used_costs_at_most_the_place() {
    let data_dir = TempDir::new().unwrap();
    let id = id_for(1);
    let folder = data_dir.path().join("library").join(id.as_str());
    let first = FsDocumentRepository::new(data_dir.path());
    first.save(&document(id.clone()), PDF_BYTES, &DocumentMeta { bookmarks: full_of_notes(), ..meta(5) }).unwrap();
    save_position(&first, &id, moved_to(1)).unwrap();
    first.mark_opened(&id, at(6)).unwrap();
    save_position(&first, &id, moved_to(2)).unwrap();
    fs::remove_file(folder.join("place.json")).unwrap();
    fs::create_dir_all(folder.join("place.json/held")).unwrap();

    let repository = FsDocumentRepository::new(data_dir.path());
    let place = || repository.find_summary(&id).unwrap().unwrap().last_sentence_id;
    assert_eq!((repository.list_recent(ListOptions::default()).unwrap().total, repository.list_damaged().unwrap().len()), (1, 0));
    assert_eq!(place(), Some(SentenceId(1)), "the one before");
    assert!(repository.find(&id).unwrap().is_some() && repository.find_damaged(&id, at(50)).unwrap().is_none());
    save_position(&repository, &id, (SentenceId(3), Some(at(77)))).unwrap();
    assert_eq!(place(), Some(SentenceId(3)), "it is saved with the notes then");
    repository.set_removed(&id, Some(at(200))).unwrap();
    repository.set_removed(&id, None).unwrap();
    assert_eq!((place(), repository.find_meta(&id).unwrap().unwrap().bookmarks), (Some(SentenceId(3)), full_of_notes()));
}

#[test]
fn a_damaged_meta_file_costs_only_its_own_book() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    for id in [1, 2, 3] {
        repository.save(&document(id_for(id)), PDF_BYTES, &meta(5)).unwrap();
    }
    repository.set_removed(&id_for(3), Some(at(9))).unwrap();
    let damaged = data_dir.path().join("library").join(id_for(2).as_str()).join("meta.json");
    fs::write(&damaged, r#"{"title":["secret"]}"#).unwrap();

    let listed = repository.list_recent(ListOptions::default()).unwrap();
    assert_eq!((listed.total, listed.items[0].id.clone()), (1, id_for(1)));
    assert_eq!(repository.list_removed().unwrap(), [id_for(3)]);
    assert_eq!(repository.library_usage().unwrap().len(), 1);
    let error = repository.find_summary(&id_for(2)).unwrap_err();
    assert_eq!(error.primary(), ErrorName::DocumentDamaged);
    let told = format!("{error} {:?} {:?}", error.detail(), std::error::Error::source(&error).map(ToString::to_string));
    assert!(!told.contains("secret"), "the log must not quote the file: {told}");
    repository.delete_unfinished(Duration::ZERO).unwrap();
    assert!(damaged.is_file(), "it is never deleted by itself");
}

#[test]
fn a_cleaned_again_document_that_was_deleted_meanwhile_does_not_come_back() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    repository.delete(&book.id).unwrap();

    let error = repository.replace(&book, PDF_BYTES, &meta(5), &Some).unwrap_err();

    assert_eq!(error.primary(), ErrorName::DocumentNotFound);
    assert!(!data_dir.path().join("library").join(book.id.as_str()).exists());
}

/// Saved before titles were cut when a PDF is added.
#[test]
fn an_endless_title_in_an_old_library_is_shown_cut() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = Document { title: "é".repeat(100_000), ..document(id_for(1)) };
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();

    let cut = "é".repeat(200);
    let summary = repository.find_summary(&book.id).unwrap().unwrap();
    assert_eq!((&summary.title, &summary.pdf_title), (&cut, &cut));
    assert_eq!(repository.list_recent(ListOptions::default()).unwrap().items[0].title, cut);
    assert_eq!(repository.find(&book.id).unwrap().unwrap().title, cut);
    repository.mark_opened(&book.id, at(9)).unwrap();
    let meta_file = data_dir.path().join("library").join(book.id.as_str()).join("meta.json");
    assert!(fs::metadata(meta_file).unwrap().len() < 1_000, "opening it once is enough");
}

/// What an import of the same PDF does with a damaged book.
#[test]
fn a_damaged_book_is_saved_anew_with_one_copy_of_what_was_damaged() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    save_position(&repository, &book.id, moved_to(2)).unwrap();
    assert!(repository.find_damaged(&book.id, at(50)).unwrap().is_none() && repository.find_damaged(&id_for(9), at(50)).unwrap().is_none());
    let folder = data_dir.path().join("library").join(book.id.as_str());
    let whole = fs::read(folder.join("meta.json")).unwrap();

    for cut in [20, 5] {
        let torn = &whole[..whole.len() - cut];
        fs::write(folder.join("meta.json"), torn).unwrap();
        let found = repository.find_damaged(&book.id, at(50)).unwrap().unwrap();
        assert_eq!((found.meta.last_sentence_id, found.meta.added_at, found.document.as_ref()), (Some(SentenceId(2)), at(1), Some(&book)));

        repository.save(&book, PDF_BYTES, &found.meta).unwrap();

        assert_eq!(repository.find_summary(&book.id).unwrap().unwrap().last_sentence_id, Some(SentenceId(2)));
        assert_eq!(fs::read(folder.join("meta.damaged.json")).unwrap(), torn);
        assert_eq!(file_names(&folder), ["document.json", "length.json", "meta.damaged.json", "meta.json", "original.pdf"]);
        assert!(repository.list_damaged().unwrap().is_empty());
    }

    let text = folder.join("document.json");
    for damage in [|text: &Path| fs::write(text, "{ damaged").unwrap(), |text: &Path| fs::remove_file(text).unwrap()] {
        damage(&text);
        assert_eq!(repository.find(&book.id).unwrap_err().names(), [ErrorName::DocumentDamaged]);
        let found = repository.find_damaged(&book.id, at(50)).unwrap().unwrap();
        assert_eq!((found.meta.last_sentence_id, found.document), (Some(SentenceId(2)), None));
        repository.save(&book, PDF_BYTES, &found.meta).unwrap();
        assert!(repository.find_damaged(&book.id, at(50)).unwrap().is_none());
    }
}

#[test]
fn a_file_that_the_disk_cannot_read_is_no_damage() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    let text = data_dir.path().join("library").join(book.id.as_str()).join("document.json");
    // Reading a folder fails like reading a bad disk.
    fs::remove_file(&text).unwrap();
    fs::create_dir(&text).unwrap();
    assert_eq!(repository.find(&book.id).unwrap_err().names(), [ErrorName::StorageFailed]);
    assert_eq!(repository.find_damaged(&book.id, at(50)).err().unwrap().names(), [ErrorName::StorageFailed], "nothing is made again over it");
}

#[test]
fn a_damaged_copy_of_the_pdf_is_replaced_by_the_whole_one() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let id = id_for(1);
    // Longer than what is compared at a time.
    let pdf: Vec<u8> = (0..200_000_u32).map(|index| index as u8).collect();
    repository.save(&document(id.clone()), &pdf, &meta(5)).unwrap();
    let copy = data_dir.path().join("library").join(id.as_str()).join("original.pdf");
    assert!(!repository.mend_original_pdf(&id, &pdf).unwrap(), "a whole copy stays");

    let mut changed = pdf.clone();
    changed[199_999] ^= 1;
    for damaged in [Some(&pdf[..9]), Some(&changed[..]), None] {
        damaged.map_or_else(|| fs::remove_file(&copy), |bytes| fs::write(&copy, bytes)).unwrap();
        assert!(repository.mend_original_pdf(&id, &pdf).unwrap());
        assert_eq!(repository.find_original_pdf(&id).unwrap().as_ref(), Some(&pdf));
    }
}

#[test]
fn a_failed_update_is_kept_with_the_text_it_belongs_to() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    let failed = Some(FailedUpdate { cleaner_version: 2, tries: 3 });
    let set = repository.update_meta(&book.id, &mut |meta| {
        meta.failed_update = failed;
        Ok(())
    });
    set.unwrap();
    repository.mark_opened(&book.id, at(9)).unwrap();
    assert_eq!(FsDocumentRepository::new(data_dir.path()).find_meta(&book.id).unwrap().unwrap().failed_update, failed);
    repository.replace(&Document { cleaner_version: 3, ..book.clone() }, PDF_BYTES, &meta(5), &Some).unwrap();
    assert_eq!(repository.find_meta(&book.id).unwrap().unwrap().failed_update, None);
}

#[test]
fn a_change_that_names_sentences_is_refused_for_another_cleaning() {
    let data_dir = TempDir::new().unwrap();
    let repository = FsDocumentRepository::new(data_dir.path());
    let book = document(id_for(1));
    repository.save(&book, PDF_BYTES, &meta(5)).unwrap();
    let set = |cleaner_version| {
        repository.update_meta_of(&book.id, cleaner_version, &mut |meta| {
            meta.last_sentence_id = Some(SentenceId(cleaner_version));
            Ok(())
        })
    };
    assert!(!set(2).unwrap());
    assert!(set(1).unwrap());
    assert_eq!(repository.find_summary(&book.id).unwrap().unwrap().last_sentence_id, Some(SentenceId(1)));
}
