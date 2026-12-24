//! What it takes to look at a backup file, in a process of its own: the peak counts everything a process did.
#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use lectrice_app::backup::{InspectBackup, MAX_BACKUP_BYTES};
use lectrice_app::{RequestContext, UseCase};
use lectrice_infra::{FsDocumentRepository, SystemClock};
use tempfile::TempDir;

const MEGABYTE: usize = 1024 * 1024;

/// From here on the peak is counted anew: making a file takes memory, too.
fn forget_peak() {
    std::fs::write("/proc/self/clear_refs", "5").unwrap();
}

fn peak_memory() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmHWM:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<usize>().unwrap() * 1024
}

/// One book whose place and bookmark have a field nobody knows, filled up to the limit with `element`.
fn file_filled_with(element: &str) -> Vec<u8> {
    let anchor = r#""sentenceId":1,"pageIndex":1,"textHash":"0000abcd","cleanerVersion":1"#;
    let start = format!(
        r#"{{"format":"lectrice-backup","version":1,"createdAt":"2026-12-23T00:00:00Z","app":{{"kind":"desktop","version":"1"}},"books":[{{"id":"{:064x}","title":"T","lastOpenedAt":"2026-12-22T00:00:00Z","bookmarks":[],"place":{{{anchor},"unknown":["#,
        7
    );
    let end = format!("{element}]}}}}]}}");
    let mut file = start.into_bytes();
    while file.len() + element.len() + 1 + end.len() < MAX_BACKUP_BYTES {
        file.extend_from_slice(element.as_bytes());
        file.push(b',');
    }
    file.extend_from_slice(end.as_bytes());
    file
}

/// Books of 500 bookmarks with this note, filled up to the limit. Returns how many books it has, too.
fn file_full_of_notes(note: &str) -> (Vec<u8>, usize) {
    let mark = format!(r#"{{"sentenceId":1,"pageIndex":1,"textHash":"0000abcd","cleanerVersion":1,"createdAt":"2026-12-22T00:00:00Z","note":"{note}"}}"#);
    let marks = vec![mark; (MAX_BACKUP_BYTES / 2 / (note.len() + 140)).clamp(1, 500)].join(",");
    let mut books = Vec::new();
    let mut length = 0;
    while length + marks.len() + 1_000 < MAX_BACKUP_BYTES {
        books.push(format!(r#"{{"id":"{:064x}","title":"T","lastOpenedAt":"2026-12-22T00:00:00Z","bookmarks":[{marks}]}}"#, books.len()));
        length += marks.len() + 200;
    }
    let file = format!(
        r#"{{"format":"lectrice-backup","version":1,"createdAt":"2026-12-23T00:00:00Z","app":{{"kind":"desktop","version":"1"}},"books":[{}]}}"#,
        books.join(",")
    );
    (file.into_bytes(), books.len())
}

#[test]
fn looking_at_the_largest_backup_takes_little_more_than_the_file() {
    let data_dir = TempDir::new().unwrap();
    let inspect = InspectBackup::new(Arc::new(FsDocumentRepository::new(data_dir.path())), Arc::new(SystemClock));
    for element in ["[0]", r#"{"":0}"#, "0"] {
        let file = file_filled_with(element);
        forget_peak();
        let before = peak_memory();

        let summary = inspect.run(&RequestContext::new("test"), file).unwrap();

        assert_eq!((summary.books_missing, summary.books_skipped), (1, 0), "a field nobody knows is no mistake");
        let used = peak_memory().saturating_sub(before);
        assert!(used < 40 * MEGABYTE, "{element}: {} MB", used / MEGABYTE);
    }
    for note in [String::new(), "n".repeat(1_000), "\u{202e}".repeat(1_000), "\\n".repeat(5_000), "n".repeat(MAX_BACKUP_BYTES / 2)] {
        let (file, books) = file_full_of_notes(&note);
        forget_peak();
        let (before, started) = (peak_memory(), Instant::now());

        let summary = inspect.run(&RequestContext::new("test"), file).unwrap();

        assert_eq!((summary.books_missing, summary.books_skipped), (books, 0));
        let used = peak_memory().saturating_sub(before);
        assert!(used < 40 * MEGABYTE, "notes of {} bytes: {} MB", note.len(), used / MEGABYTE);
        assert!(started.elapsed() < Duration::from_secs(10), "notes of {} bytes: {:?}", note.len(), started.elapsed());
    }
}
