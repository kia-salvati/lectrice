//! Backup and restore with fakes, and files nobody would write by accident.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use lectrice_domain::{
    BackupApp, BackupCorrections, BackupDevice, BackupSettings, Bookmark, Cancellation, CorrectionStore, Document, DocumentId, DocumentMeta, DocumentWriter,
    ErrorName, MAX_BOOKMARKS, SentenceId, WaitingPlaces,
};
use serde_json::{Value, json};

use super::*;
use crate::documents::fakes::{FakeHasher, Library, PDF_BYTES, at, id_for};
use crate::documents::{ImportPdf, ImportPdfArgs};
use crate::library::DeleteUnfinishedImports;
use crate::{RequestContext, UseCase};

fn ctx() -> RequestContext {
    RequestContext::new("test")
}

fn settings() -> BackupSettings {
    BackupSettings { voice_id: Some("af_heart".into()), speed_percent: Some(110), read_footnotes: Some(true), ..BackupSettings::default() }
}

fn make(library: &Library) -> Vec<u8> {
    made(library).bytes
}

fn made(library: &Library) -> MadeBackup {
    made_after(library, None)
}

fn made_after(library: &Library, previous: Option<Vec<u8>>) -> MadeBackup {
    let service = MakeBackup::new(library.reader(), library.waiting.clone(), library.corrections.clone(), library.openings(), library.clock());
    let app = BackupApp { kind: BackupDevice::Android, version: "0.2.0".into() };
    service.run(&ctx(), MakeBackupArgs { app, settings: settings(), previous }).unwrap()
}

fn service(library: &Library) -> RestoreBackup {
    RestoreBackup::new(RestoreBackupDeps {
        reader: library.reader(),
        writer: library.writer(),
        waiting: library.waiting.clone(),
        corrections: library.corrections.clone(),
        openings: library.openings(),
        jobs: library.jobs(),
        clock: library.clock(),
    })
}

fn restore(library: &Library, bytes: &[u8]) -> lectrice_domain::AppResult<RestoreReport> {
    service(library).run(&ctx(), RestoreBackupArgs { bytes: bytes.to_vec(), with_settings: true, open_books: Vec::new() })
}

/// The core keeps the choices, so whatever a shell hands in, the backup has those of the core.
#[test]
fn the_choice_of_corrections_travels_with_the_settings() {
    let (old, new) = (library(), library());
    old.corrections.update(&mut |choices| ["money", "of-tomorrow"].iter().for_each(|id| choices.switch(id, false))).unwrap();
    new.corrections.update(&mut |choices| choices.switch("rulers", false)).unwrap();
    let bytes = make(&old);
    let off = |library: &Library| library.corrections.choices().for_backup().off;

    let without_settings = RestoreBackupArgs { bytes: bytes.clone(), with_settings: false, open_books: Vec::new() };
    assert_eq!(service(&new).run(&ctx(), without_settings).unwrap().settings, None);
    assert_eq!(off(&new), ["rulers"], "nobody asked for the settings");

    let report = restore(&new, &bytes).unwrap();
    assert_eq!(report.settings.unwrap().corrections.unwrap().off, ["money", "of-tomorrow"]);
    assert_eq!(off(&new), ["money", "of-tomorrow"]);

    // One of an older version doesn't say.
    let mut older: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    older["settings"].as_object_mut().unwrap().remove("corrections").unwrap();
    restore(&new, &serde_json::to_vec(&older).unwrap()).unwrap();
    assert_eq!(off(&new), ["money", "of-tomorrow"]);
    restore(&new, &make(&library())).unwrap();
    assert!(off(&new).is_empty(), "all were on there");
}

/// A library whose clock is late, so that no time of the tests is in its future.
fn library() -> Library {
    let library = Library::new(1);
    library.clock.set(at(5_000));
    library
}

/// The fake book, read up to its fourth sentence at 1000, with two bookmarks and a name.
fn used_library() -> (Library, DocumentId) {
    let library = library();
    let id = library.add_book();
    change(&library, &id, |meta| {
        (meta.last_opened_at, meta.last_sentence_id, meta.listened_at) = (at(900), Some(SentenceId(3)), Some(at(1000)));
        meta.bookmarks = vec![bookmark(1, None), bookmark(2, Some("Ebb\nTides"))];
        meta.custom_title = Some("Shore Birds".into());
    });
    (library, id)
}

fn bookmark(sentence: u32, note: Option<&str>) -> Bookmark {
    Bookmark { note: note.map(String::from), noted_at: note.map(|_| at(960)), ..Bookmark::new(SentenceId(sentence), at(950)) }
}

fn change(library: &Library, id: &DocumentId, change: impl Fn(&mut DocumentMeta)) {
    library
        .writer()
        .update_meta(id, &mut |meta| {
            change(meta);
            Ok(())
        })
        .unwrap();
}

fn meta(library: &Library, id: &DocumentId) -> DocumentMeta {
    library.reader().find_meta(id).unwrap().unwrap()
}

/// What a backup brings.
fn brought(meta: &DocumentMeta) -> (Option<SentenceId>, Option<lectrice_domain::Timestamp>, Vec<Bookmark>, Option<String>) {
    (meta.last_sentence_id, meta.listened_at, meta.bookmarks.clone(), meta.custom_title.clone())
}

#[test]
fn a_backup_brings_a_book_back_to_its_place_and_twice_is_the_same() {
    let (phone, id) = used_library();
    let bytes = make(&phone);
    let desktop = library();
    desktop.add_book();

    let summary = InspectBackup::new(desktop.reader(), desktop.clock()).run(&ctx(), bytes.clone()).unwrap();
    assert_eq!((summary.device, summary.books_here, summary.books_missing, summary.books_skipped), (BackupDevice::Android, 1, 0, 0));
    assert!(summary.has_settings && summary.created_at == at(5_000));
    assert_eq!(meta(&desktop, &id).last_sentence_id, None, "looking changes nothing");

    let report = restore(&desktop, &bytes).unwrap();
    let settings = BackupSettings { corrections: Some(BackupCorrections::default()), ..settings() };
    assert_eq!((report.books_updated, report.books_unchanged, report.settings.clone()), (1, 0, Some(settings)));
    assert_eq!(brought(&meta(&desktop, &id)), brought(&meta(&phone, &id)));

    let before = meta(&desktop, &id);
    let again = restore(&desktop, &bytes).unwrap();
    assert_eq!((again.books_updated, again.books_unchanged), (0, 1));
    assert_eq!(meta(&desktop, &id), before);
}

#[test]
fn the_file_can_be_read_and_holds_no_text_of_the_book() {
    let (phone, id) = used_library();
    let file: Value = serde_json::from_slice(&make(&phone)).unwrap();
    assert_eq!((&file["format"], &file["version"], &file["app"]), (&json!("lectrice-backup"), &json!(1), &json!({ "kind": "android", "version": "0.2.0" })));
    assert_eq!(file["settings"], json!({ "voiceId": "af_heart", "speedPercent": 110, "readFootnotes": true, "corrections": { "off": [] } }));
    let book = &file["books"][0];
    assert_eq!((&book["id"], &book["title"], &book["customTitle"]), (&json!(id), &json!("Shore Birds"), &json!(true)));
    assert_eq!((&book["place"]["sentenceId"], &book["place"]["pageIndex"], &book["place"]["cleanerVersion"]), (&json!(3), &json!(2), &json!(1)));
    let mark = &book["bookmarks"][1];
    assert_eq!((&mark["note"], &mark["notedAt"]), (&json!("Ebb\nTides"), &json!("1970-01-01T00:16:00Z")));
    assert_eq!(book["place"]["listenedAt"], json!("1970-01-01T00:16:40Z"));
    assert!(!file.to_string().contains("let x"));
}

fn import(library: &Library, cancellation: &Cancellation) -> lectrice_domain::AppResult<DocumentId> {
    let service = ImportPdf::new(Arc::new(FakeHasher), library.deps(), library.restored_places(), 1024);
    let args = ImportPdfArgs { file_name: "Another Name.pdf".into(), bytes: PDF_BYTES.to_vec() };
    service.run(&RequestContext::cancellable("test", cancellation.clone()), args).map(|imported| imported.summary.id)
}

#[test]
fn places_wait_for_a_pdf_that_is_added_later_and_are_passed_on_until_then() {
    let phone = library();
    let id = import(&phone, &Cancellation::default()).unwrap();
    change(&phone, &id, |meta| {
        (meta.last_sentence_id, meta.listened_at) = (Some(SentenceId(3)), Some(at(1000)));
        meta.bookmarks = vec![bookmark(2, Some("Tides"))];
        meta.custom_title = Some("Shore Birds".into());
    });
    let (middle, last) = (library(), library());

    assert_eq!(restore(&middle, &make(&phone)).unwrap().books_waiting, 1);
    assert_eq!(restore(&last, &make(&middle)).unwrap().books_waiting, 1, "a chain of devices");

    // Cleaned by a newer version by now.
    last.cleaner.set_version(2);
    let given_up = Cancellation::default();
    given_up.cancel();
    assert!(import(&last, &given_up).is_err());
    assert_eq!(last.waiting.all().unwrap().len(), 1, "a cancelled import takes nothing");
    assert_eq!(import(&last, &Cancellation::default()).unwrap(), id);
    assert_eq!(brought(&meta(&last, &id)), brought(&meta(&phone, &id)));
    assert!(last.waiting.all().unwrap().is_empty());
}

#[test]
fn what_an_import_left_waiting_goes_at_the_next_start() {
    let (phone, id) = used_library();
    let library = library();
    restore(&library, &make(&phone)).unwrap();
    library.add_book();
    let start = DeleteUnfinishedImports::new(library.writer(), library.restored_places());

    start.run(&ctx(), Duration::ZERO).unwrap();

    assert!(library.waiting.all().unwrap().iter().all(|book| book.id != id));
}

/// One can be heard while another is on the screen.
#[test]
fn an_open_book_keeps_its_place_and_gets_the_rest() {
    let (phone, id) = used_library();
    for (open_books, place) in [(vec![id_for(9), id.clone()], None), (vec![id.clone()], None), (vec![id_for(9)], Some(SentenceId(3)))] {
        let desktop = library();
        desktop.add_book();
        let args = RestoreBackupArgs { bytes: make(&phone), with_settings: false, open_books };

        let report = service(&desktop).run(&ctx(), args).unwrap();

        assert_eq!((report.open_book_kept_place, report.settings), (place.is_none(), None));
        let meta = meta(&desktop, &id);
        assert_eq!((meta.last_sentence_id, meta.bookmarks.len(), meta.custom_title.as_deref()), (place, 2, Some("Shore Birds")));
    }
}

#[test]
fn only_books_with_a_new_place_are_read_when_the_last_backup_is_at_hand() {
    let (library, id) = used_library();
    let texts_read = || library.store.texts_read.load(Ordering::SeqCst);
    let texts_read_after = |previous: &[u8]| {
        let before = texts_read();
        let bytes = made_after(&library, Some(previous.to_vec())).bytes;
        let read = texts_read() - before;
        assert!(bytes == make(&library), "the same file as without the last one");
        read
    };
    let first = make(&library);
    assert_eq!(texts_read_after(&first), 0);

    change(&library, &id, |meta| (meta.last_opened_at, meta.custom_title) = (at(1100), Some("Birds of the Shore".into())));
    assert_eq!(texts_read_after(&first), 0, "a new name needs no text");
    change(&library, &id, |meta| meta.bookmarks.truncate(1));
    assert_eq!(texts_read_after(&first), 0, "nor does a bookmark that is gone");
    change(&library, &id, |meta| meta.last_sentence_id = Some(SentenceId(0)));
    let second = make(&library);
    assert_eq!((texts_read_after(&first), texts_read_after(&second)), (1, 0));
    change(&library, &id, |meta| meta.bookmarks[0] = bookmark(1, Some("Ask Ada")));
    assert_eq!(texts_read_after(&second), 0, "nor does a new note");
    assert!(String::from_utf8(made_after(&library, Some(second.clone())).bytes).unwrap().contains("Ask Ada"));

    let of_another_cleaning = String::from_utf8(second).unwrap().replace("\"cleanerVersion\":1", "\"cleanerVersion\":9");
    assert_eq!((texts_read_after(of_another_cleaning.as_bytes()), texts_read_after(b"torn")), (1, 1));
}

#[test]
fn a_removed_book_is_not_in_the_backup() {
    let (phone, id) = used_library();
    phone.writer().set_removed(&id, Some(at(2_000))).unwrap();
    let file: Value = serde_json::from_slice(&make(&phone)).unwrap();
    assert_eq!(file["books"], json!([]));
}

fn error_of(bytes: &[u8]) -> ErrorName {
    let library = library();
    let error = restore(&library, bytes).map(drop).unwrap_err();
    assert!(error.detail().is_none_or(|detail| !detail.contains("secret")), "the log must not quote the file: {error}");
    assert!(library.waiting.all().unwrap().is_empty());
    error.primary()
}

fn file_with(books: Value) -> Value {
    json!({ "format": "lectrice-backup", "version": 1, "createdAt": "1970-01-01T01:00:00Z", "app": { "kind": "toaster", "version": "9" }, "books": books })
}

#[test]
fn files_that_are_no_backup_are_refused_as_a_whole() {
    let valid = file_with(json!([]));
    let with = |key: &str, value: Value| {
        let mut file = valid.clone();
        file[key] = value;
        file.to_string().into_bytes()
    };
    assert!(restore(&library(), valid.to_string().as_bytes()).is_ok());
    let mut marked = b"\xEF\xBB\xBF".to_vec();
    marked.extend(valid.to_string().bytes());
    assert!(restore(&library(), &marked).is_ok(), "an editor put its mark before it");
    for (what, bytes) in [
        ("empty", Vec::new()),
        ("no JSON", b"secret".to_vec()),
        ("cut off", valid.to_string().into_bytes()[..60].to_vec()),
        ("another format", with("format", json!("secret"))),
        ("version 0", with("version", json!(0))),
        ("a version in words", with("version", json!("secret"))),
        ("settings of a wrong type", with("settings", json!({ "speedPercent": "secret" }))),
        ("a time that is none", with("createdAt", json!("secret"))),
        ("not a number", with("settings", json!({ "textSize": -1 }))),
        ("books that are none", with("books", json!({ "secret": 1 }))),
        ("too many books", with("books", json!(vec![0; 5_001]))),
        ("brackets without an end", vec![b'['; 10 * 1024 * 1024]),
        ("deep inside", valid.to_string().replace("[]", &"[".repeat(200_000)).into_bytes()),
        ("too large", vec![b' '; 10 * 1024 * 1024 + 1]),
        ("NaN", valid.to_string().replace("\"version\":1", "\"version\":NaN").into_bytes()),
    ] {
        assert_eq!(error_of(&bytes), ErrorName::BackupInvalid, "{what}");
    }
    let newer = json!({ "format": "lectrice-backup", "version": 2, "books": "all different" });
    assert_eq!(error_of(newer.to_string().as_bytes()), ErrorName::BackupTooNew);
}

#[test]
fn a_bad_book_costs_only_itself() {
    let (phone, id) = used_library();
    let good = serde_json::from_slice::<Value>(&make(&phone)).unwrap()["books"][0].clone();
    let with = |path: &str, value: Value| {
        let mut book = good.clone();
        *book.pointer_mut(path).unwrap() = value;
        book
    };
    let deep = serde_json::from_str::<Value>(&format!("{}{}", "[".repeat(100), "]".repeat(100))).unwrap();
    let bad = [
        with("/id", json!("../../../etc/passwd")),
        with("/id", json!("0".repeat(63))),
        with("/place/textHash", json!("../../..")),
        with("/place/sentenceId", json!(-1)),
        with("/place/pageIndex", json!(1.5)),
        with("/bookmarks/0/createdAt", json!("yesterday")),
        with("/bookmarks", json!(vec![good["bookmarks"][0].clone(); MAX_BOOKMARKS + 1])),
        with("/bookmarks", deep),
        json!(null),
        good.clone(),
    ];
    let count = bad.len();
    let mut books = vec![good.clone()];
    books.extend(bad);
    let mut unknown = with("/title", json!("\u{202e}\u{200b}"));
    (unknown["id"], unknown["newInVersionOne"]) = (json!(id_for(7)), json!({ "words": [1, 2] }));
    books.push(unknown);
    let desktop = library();
    desktop.add_book();

    let report = restore(&desktop, file_with(json!(books)).to_string().as_bytes()).unwrap();

    assert_eq!((report.books_updated, report.books_waiting, report.books_skipped), (1, 1, count));
    assert_eq!(brought(&meta(&desktop, &id)), brought(&meta(&phone, &id)));
    assert!(!desktop.waiting.all().unwrap()[0].custom_title, "a name without a visible sign is none");
}

/// Written by hand: a note that is too long, one with hidden characters, the name of a test build, and one that is no text.
#[test]
fn notes_in_a_file_are_claims_too() {
    let (phone, id) = used_library();
    let good = serde_json::from_slice::<Value>(&make(&phone)).unwrap()["books"][0].clone();
    let restored = |change: &dyn Fn(&mut Value)| {
        let mut book = good.clone();
        change(&mut book["bookmarks"][1]);
        let desktop = library();
        desktop.add_book();
        let report = restore(&desktop, file_with(json!([book])).to_string().as_bytes()).unwrap();
        (report.books_skipped, meta(&desktop, &id).bookmarks.get(1).cloned())
    };
    let noted = |note: &str, noted_at| (0, Some(Bookmark { note: Some(note.into()), noted_at, ..bookmark(2, None) }));
    assert_eq!(restored(&|mark| mark["note"] = json!("x".repeat(5_000))), noted(&"x".repeat(1_000), Some(at(960))));
    assert_eq!(restored(&|mark| mark["note"] = json!("\u{202e}Tides\u{0}\r\n\r\n\r\n rise\u{200b}")), noted("Tides\n\nrise", Some(at(960))));
    assert_eq!(restored(&|mark| mark["notedAt"] = json!("9999-01-01T00:00:00Z")), noted("Ebb\nTides", Some(at(3_600))));
    let as_a_test_build_wrote_it = |mark: &mut Value| {
        let fields = mark.as_object_mut().unwrap();
        fields.remove("note");
        fields.remove("notedAt");
        fields.insert("name".into(), json!("Tides"));
    };
    assert_eq!(restored(&as_a_test_build_wrote_it), noted("Tides", None));
    for bad in [json!(7), json!(["Tides"]), json!({})] {
        assert_eq!(restored(&|mark| mark["note"] = bad.clone()), (1, None), "{bad}");
    }
    assert_eq!(restored(&|mark| mark["name"] = json!("Tides")), (1, None), "a name and a note");
}

#[test]
fn a_note_wins_that_was_changed_later_and_none_goes_because_the_other_side_has_none() {
    let (phone, id) = used_library();
    let bytes = make(&phone);
    let desktop = library();
    desktop.add_book();
    let restored_onto = |mark: Bookmark| {
        change(&desktop, &id, |meta| meta.bookmarks = vec![mark.clone()]);
        let report = restore(&desktop, &bytes).unwrap();
        let once = meta(&desktop, &id);
        assert_eq!(restore(&desktop, &bytes).unwrap().books_unchanged, 1);
        assert_eq!(meta(&desktop, &id), once);
        let note = once.bookmarks.iter().find(|known| known.sentence_id == mark.sentence_id).unwrap().note.clone().unwrap();
        (note, report.notes_replaced, report.notes_not_used)
    };
    let told = |note: &str, replaced, not_used| (note.to_string(), replaced, not_used);
    let mine = |changed| Bookmark { noted_at: Some(at(changed)), ..bookmark(2, Some("Mine")) };
    assert_eq!(
        [restored_onto(mine(959)), restored_onto(mine(960)), restored_onto(mine(961))],
        [told("Ebb\nTides", 1, 0), told("Mine", 0, 1), told("Mine", 0, 1)]
    );
    assert_eq!(restored_onto(bookmark(1, Some("Only here"))), told("Only here", 0, 0));
}

#[test]
fn a_book_that_cannot_be_written_stays_and_the_others_go_on() {
    let (phone, id) = used_library();
    let other = id_for(2);
    let book = |id: &DocumentId| Document { id: id.clone(), ..phone.store.document(&id_for(1)).unwrap() };
    phone.store.save(&book(&other), PDF_BYTES, &DocumentMeta { bookmarks: vec![bookmark(0, None)], ..DocumentMeta::added(at(1)) }).unwrap();
    let bytes = make(&phone);
    let desktop = library();
    desktop.add_book();
    desktop.store.save(&book(&other), PDF_BYTES, &DocumentMeta::added(at(1))).unwrap();
    desktop.store.refuse_changes_of(&id);
    let before = meta(&desktop, &id);

    let report = restore(&desktop, &bytes).unwrap();

    assert_eq!((report.books_failed, report.books_updated), (1, 1));
    assert_eq!(meta(&desktop, &id), before);
    assert_eq!(meta(&desktop, &other).bookmarks, [bookmark(0, None)]);
}

/// The same numbers on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % limit.max(1)
    }
}

/// Damages a file the way an editor, a bad disk or someone who means harm would.
fn damaged(valid: &[u8], dice: &mut Dice) -> Vec<u8> {
    const PIECES: [&str; 25] = [
        "[",
        "{",
        "}",
        "]",
        "\"",
        ",",
        ":",
        "null",
        "-1",
        "1e999",
        "4294967295",
        "4294967296",
        "0.5",
        "\"../../x\"",
        "\"\\u202e\"",
        "\"\\ud800\"",
        "true",
        "\\",
        "\"id\":",
        "\"9999-12-31T23:59:59Z\"",
        "\"bookmarks\":[],",
        "\"note\":\"a\u{202e}b\",",
        "\"name\":",
        "\\r\\n\\n\\n",
        "\u{0}",
    ];
    let mut bytes = valid.to_vec();
    for _ in 0..=dice.below(4) {
        let from = dice.below(bytes.len());
        let to = (from + dice.below(40)).min(bytes.len());
        match dice.below(6) {
            0 => bytes.truncate(from),
            1 => drop(bytes.drain(from..to)),
            2 => bytes[from] = dice.below(256) as u8,
            3 => {
                let copy = bytes[from..to].to_vec();
                bytes.splice(from..from, copy);
            }
            4 => {
                let digits: Vec<usize> = (0..bytes.len()).filter(|&index| bytes[index].is_ascii_digit()).collect();
                if let Some(&index) = digits.get(dice.below(digits.len())) {
                    bytes[index] = b'0' + dice.below(10) as u8;
                }
            }
            _ => drop(bytes.splice(from..to, PIECES[dice.below(PIECES.len())].bytes())),
        }
        if bytes.is_empty() {
            break;
        }
    }
    bytes
}

/// Whatever the file says: the restore ends, the book that is here stays whole, and what waits is fit to be kept.
#[test]
fn thousands_of_damaged_files_do_no_harm() {
    const FILES: usize = 4_000;
    let (phone, id) = used_library();
    let mut full = serde_json::from_slice::<Value>(&make(&phone)).unwrap();
    let mut missing = full["books"][0].clone();
    missing["id"] = json!(id_for(7));
    full["books"].as_array_mut().unwrap().push(missing);
    let valid = full.to_string().into_bytes();
    let desktop = library();
    desktop.add_book();
    let restoring = service(&desktop);
    let mine = Bookmark { noted_at: Some(at(5_000)), ..bookmark(4, Some("Mine")) };
    change(&desktop, &id, |meta| meta.bookmarks = vec![mine.clone()]);
    let clean = meta(&desktop, &id);
    let mut dice = Dice(20_261_223);
    let (mut taken, mut refused) = (0, 0);
    let started = Instant::now();

    for file in 0..FILES {
        let bytes = damaged(&valid, &mut dice);
        desktop.waiting.update(&mut Vec::clear).unwrap();
        change(&desktop, &id, |meta| *meta = clean.clone());

        match restoring.run(&ctx(), RestoreBackupArgs { bytes: bytes.clone(), with_settings: true, open_books: Vec::new() }) {
            Ok(report) => {
                taken += 1;
                let settings = report.settings.unwrap();
                assert!(settings.speed_percent.is_none_or(|percent| (75..=200).contains(&percent) && percent % 5 == 0), "file {file}");
            }
            Err(error) => {
                refused += 1;
                assert!(matches!(error.primary(), ErrorName::BackupInvalid | ErrorName::BackupTooNew), "file {file}: {error}");
            }
        }

        let now = meta(&desktop, &id);
        assert!(now.bookmarks.contains(&mine) && now.added_at == clean.added_at, "file {file}: what is here is never lost");
        assert!(now.bookmarks.is_sorted_by(|a, b| a.sentence_id < b.sentence_id), "file {file}");
        assert!(now.bookmarks.iter().map(|mark| mark.sentence_id).chain(now.last_sentence_id).all(|sentence| sentence.0 < 5), "file {file}");
        assert!(now.last_opened_at <= at(5_000) && now.listened_at.is_none_or(|time| time <= at(5_000)), "file {file}: nothing is in the future");
        assert!(now.custom_title.is_none_or(|name| lectrice_domain::clean_name(&name, 200) == Some(name)), "file {file}");
        assert!(now.bookmarks.iter().all(|mark| mark.noted_at.is_none_or(|time| mark.note.is_some() && time <= at(5_000))), "file {file}");
        let mut notes = now.bookmarks.iter().filter_map(|mark| mark.note.as_ref());
        assert!(notes.all(|note| lectrice_domain::clean_note(note, 1_000).as_ref() == Some(note)), "file {file}");
        for book in desktop.waiting.all().unwrap() {
            assert!(book.id != id && book.clone().checked(at(5_000)).is_some_and(|checked| checked == book), "file {file}");
        }
    }

    assert!(taken > FILES / 20 && refused > FILES / 20, "{taken} taken, {refused} refused: the damage must reach both ways");
    assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());
}

/// Adds book `n`, opened at `opened`, whose PDF calls itself `title`.
fn add_titled(library: &Library, template: &Document, n: u8, opened: i64, title: &str) {
    let book = Document { id: id_for(n), title: title.into(), ..template.clone() };
    library.store.save(&book, PDF_BYTES, &DocumentMeta { last_opened_at: at(opened), ..DocumentMeta::added(at(1)) }).unwrap();
}

#[test]
fn a_book_that_does_not_fit_costs_only_itself() {
    let library = library();
    let id = library.add_book();
    let template = library.store.document(&id).unwrap();
    for n in 2..=9 {
        add_titled(&library, &template, n, i64::from(n), "Shore Birds");
    }
    add_titled(&library, &template, 10, 4_000, &"x".repeat(MAX_BACKUP_BYTES));

    let backup = made(&library);

    let file: Value = serde_json::from_slice(&backup.bytes).unwrap();
    assert_eq!(file["books"].as_array().unwrap().len(), 9);
    assert_eq!((backup.books, backup.books_left_out, backup.waiting_left_out), (9, 1, 0));
}

#[test]
fn places_that_wait_are_counted_apart_when_they_do_not_fit() {
    let library = library();
    library.add_book();
    let huge = |n: u32| lectrice_domain::BackupBook {
        id: DocumentId::parse(&format!("{n:064x}")).unwrap(),
        title: "x".repeat(MAX_BACKUP_BYTES / 2),
        custom_title: true,
        last_opened_at: at(1),
        place: None,
        bookmarks: Vec::new(),
    };
    library.waiting.update(&mut |waiting| waiting.extend([huge(8), huge(9)])).unwrap();

    let backup = made(&library);

    assert_eq!((backup.books, backup.books_left_out, backup.waiting_left_out), (1, 0, 1));
    assert!(backup.bytes.len() <= MAX_BACKUP_BYTES);
}

#[test]
fn a_book_whose_bookkeeping_is_damaged_costs_only_itself() {
    let (phone, id) = used_library();
    let template = phone.store.document(&id).unwrap();
    add_titled(&phone, &template, 2, 800, "Tide Tables");
    let bytes = make(&phone);
    phone.store.damage(&id);

    let backup = made(&phone);
    assert_eq!((backup.books, backup.books_left_out), (1, 1));

    let summary = InspectBackup::new(phone.reader(), phone.clock()).run(&ctx(), bytes.clone()).unwrap();
    assert_eq!((summary.books_here, summary.books_missing), (2, 0));

    let report = restore(&phone, &bytes).unwrap();
    assert_eq!((report.books_unchanged, report.books_failed, report.books_waiting), (1, 1, 0));
}

/// A file of `books` made-up books, `first` and up, with `bookmarks` bookmarks each.
fn file_of(first: u32, books: u32, bookmarks: u32, opened: &str) -> Vec<u8> {
    let anchor = |line: u32| json!({ "sentenceId": line, "pageIndex": 1, "textHash": format!("{line:08x}"), "cleanerVersion": 1, "createdAt": opened });
    let book = |n: u32| json!({ "id": format!("{n:064x}"), "title": "T", "lastOpenedAt": opened, "place": anchor(0), "bookmarks": (0..bookmarks).map(anchor).collect::<Vec<_>>() });
    file_with(json!((first..first + books).map(book).collect::<Vec<_>>())).to_string().into_bytes()
}

#[test]
fn the_question_before_a_restore_counts_as_the_report_after_it() {
    let (phone, id) = used_library();
    let template = phone.store.document(&id).unwrap();
    for n in 2..=4 {
        add_titled(&phone, &template, n, 800, "Tide Tables");
    }
    change(&phone, &id_for(2), |meta| meta.bookmarks = vec![bookmark(1, None)]);
    change(&phone, &id_for(3), |meta| meta.custom_title = Some("Ebb".into()));
    let bytes = make(&phone);
    let desktop = library();
    desktop.add_book();
    let count = || {
        let summary = InspectBackup::new(desktop.reader(), desktop.clock()).run(&ctx(), bytes.clone()).unwrap();
        (summary.books_here, summary.books_missing, summary.books_with_nothing)
    };

    assert_eq!(count(), (1, 2, 1));
    let report = restore(&desktop, &bytes).unwrap();
    assert_eq!((report.books_updated, report.books_waiting + report.books_left_out, report.books_with_nothing), (1, 2, 1));

    assert_eq!(count(), (1, 2, 1), "those that wait are still missing");
    let again = restore(&desktop, &bytes).unwrap();
    assert_eq!((again.books_unchanged, again.books_waiting, again.books_with_nothing), (1, 2, 1));
}

#[test]
fn what_waits_already_never_makes_room_for_another_file() {
    let library = library();
    assert_eq!(restore(&library, &file_of(1_000, 30, 1, "1970-01-01T00:00:01Z")).unwrap().books_waiting, 30);

    let report = restore(&library, &file_of(2_000, 41, 500, "1970-01-01T00:59:00Z")).unwrap();
    assert_eq!((report.books_waiting, report.books_left_out, report.bookmarks_left_out), (41, 0, 30 + 500));

    let waiting = library.waiting.all().unwrap();
    let own = |book: &&lectrice_domain::BackupBook| (1_000..1_030).any(|n: u32| book.id.as_str() == format!("{n:064x}"));
    assert_eq!(waiting.iter().filter(own).count(), 30);
}

#[test]
fn the_report_says_how_many_books_found_no_room_to_wait() {
    let library = library();
    assert_eq!(restore(&library, &file_of(10_000, 4_990, 0, "1970-01-01T00:00:01Z")).unwrap().books_waiting, 4_990);

    let report = restore(&library, &file_of(20_000, 36, 0, "1970-01-01T00:59:00Z")).unwrap();

    assert_eq!((report.books_waiting, report.books_left_out), (10, 26));
    assert_eq!(library.waiting.all().unwrap().len(), 5_000);
}

/// As many as may wait: 5,000 books with a place, 20,000 bookmarks and 500,000 characters of notes, with sizes as in a real library.
#[test]
fn the_filled_room_of_waiting_places_fits_into_a_backup() {
    let time = "2026-12-24T18:30:15.123456789Z";
    let anchor = |line: u32| {
        json!({
            "sentenceId": 10_000 + line, "pageIndex": 100 + line, "textHash": format!("{line:08x}"), "cleanerVersion": 17,
            "around": { "before": 4_000_000_000_u32, "after": 4_000_000_000_u32, "sameBefore": 0, "sameAfter": 0, "lettersBefore": 1_000 },
        })
    };
    let with = |line: u32, more: Value| {
        let mut fields = anchor(line);
        fields.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        fields
    };
    let file = |first: u32, bookmarks: u32, note: &str| {
        let marks: Vec<Value> = (0..bookmarks).map(|line| with(line, json!({ "createdAt": time, "note": note, "notedAt": time }))).collect();
        let book = |n: u32| {
            let marks = if (n - first) * bookmarks < 20_000 { &marks[..] } else { &[] };
            json!({ "id": format!("{n:064x}"), "title": "A Guide to the Birds of the Northern Shore", "lastOpenedAt": time, "place": with(0, json!({ "listenedAt": time })), "bookmarks": marks })
        };
        let books: Vec<Value> = (first..first + 2_500).map(book).collect();
        json!({ "format": "lectrice-backup", "version": 1, "createdAt": time, "app": { "kind": "desktop", "version": "0.3.0" }, "books": books })
            .to_string()
            .into_bytes()
    };
    let library = library();
    library.clock.set(lectrice_domain::Timestamp::from_timestamp(1_800_000_000, 0).unwrap());

    let notes_fit = restore(&library, &file(0, 500, "Ask Ada about ebb & tide.")).unwrap();
    assert_eq!((notes_fit.books_waiting, notes_fit.bookmarks_left_out, notes_fit.notes_left_out), (2_500, 0, 0));
    let full = restore(&library, &file(10_000, 0, "")).unwrap();
    assert_eq!((full.books_waiting, library.waiting.all().unwrap().len()), (2_500, 5_000));
    let mut later = file_with(
        json!([{ "id": format!("{:064x}", 0), "title": "T", "lastOpenedAt": time, "bookmarks": [with(0, json!({ "createdAt": time, "note": "n".repeat(1_000), "notedAt": "2026-12-24T19:00:00Z" }))] }]),
    );
    later["createdAt"] = json!("2026-12-25T00:00:00Z");
    for _ in 0..2 {
        let report = restore(&library, later.to_string().as_bytes()).unwrap();
        assert_eq!((report.bookmarks_left_out, report.notes_left_out), (0, 1), "the note that is here stays");
    }

    let backup = made(&library);

    assert_eq!(backup.waiting_left_out, 0);
    assert!(backup.bytes.len() <= MAX_BACKUP_BYTES, "{} bytes", backup.bytes.len());
}

/// Restoring can bring many ids of corrections, which are kept for the next device.
#[test]
fn a_full_backup_can_be_read_again_also_with_the_longest_settings() {
    let library = library();
    library.corrections.update(&mut |choices| choices.restore(&BackupCorrections { off: (0..1_000).map(|id| format!("{id:x>128}")).collect() })).unwrap();
    let title = "\u{1f56f}".repeat(120);
    let book = |n: u32| json!({ "id": format!("{n:064x}"), "title": title, "customTitle": true, "lastOpenedAt": "1970-01-01T00:00:01Z", "bookmarks": [] });
    let mark = json!({ "sentenceId": 1, "pageIndex": 1, "textHash": "00000001", "cleanerVersion": 1, "createdAt": "1970-01-01T00:00:01Z", "note": "\u{1f56f}".repeat(100), "notedAt": "1970-01-01T00:00:01Z" });
    library
        .waiting
        .update(&mut |waiting| {
            let with_mark = (0..20).map(|line| {
                let mut mark = mark.clone();
                mark["sentenceId"] = json!(line);
                mark
            });
            let marks: Vec<Value> = with_mark.collect();
            *waiting = (0..5_000)
                .map(|n| {
                    let mut book = book(n);
                    if n < 1_000 {
                        book["bookmarks"] = json!(marks);
                    }
                    serde_json::from_value(book).unwrap()
                })
                .collect();
        })
        .unwrap();

    let backup = made(&library);

    assert!(backup.bytes.len() <= MAX_BACKUP_BYTES && backup.bytes.len() > MAX_BACKUP_BYTES - 2_000, "{}", backup.bytes.len());
    let report = restore(&self::library(), &backup.bytes).unwrap();
    assert_eq!((report.settings.unwrap().corrections.unwrap().off.len(), report.books_waiting), (1_000, 5_000 - backup.waiting_left_out));
}

#[test]
fn places_that_wait_are_counted_and_forgotten_together() {
    let library = library();
    let count = || CountWaitingPlaces::new(library.waiting.clone()).run(&ctx(), ()).unwrap();
    let forget = || ForgetWaitingPlaces::new(library.waiting.clone()).run(&ctx(), ()).unwrap();
    restore(&library, &file_of(1_000, 12, 1, "1970-01-01T00:00:01Z")).unwrap();
    assert_eq!((count(), forget(), count(), forget()), (12, 12, 0, 0));
    let file: Value = serde_json::from_slice(&make(&library)).unwrap();
    assert_eq!(file["books"], json!([]), "no backup passes them on");
}
