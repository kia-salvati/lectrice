//! Builds the cleaner's `TextRun` fixtures in `backend/test-data/books/` (or under `LECTRICE_TEST_DATA`) from the books.
//! That folder is gitignored: the fixtures hold book text and must never be committed.
//! By default the ignored test only checks that the local fixtures still match the books (read-only).
//! To rewrite them (after changing `FIXTURE_PAGES` or the PDF reader), run explicitly:
//! `LECTRICE_REGEN_FIXTURES=1 cargo test -p lectrice-infra --test pdf_fixtures -- --ignored`.
//! Format: line 1 is `{ title, pages, outline }`, then one run per line:
//! `[page, left, bottom, right, top, baseline, size, lineEndHyphen, font, text]`.

mod pdf_support;

use std::fmt::Write as _;

use lectrice_domain::{Cancellation, PdfContent, PdfTextSource};
use pdf_support::{book, book_fixture_dir, text_source};
use serde_json::json;

const FIXTURE_PAGES: [(&str, &[u32]); 5] = [
    // Book E's p282 spells a word unbroken that the book vocabulary needs to join its syllable break on p9.
    ("book-e", &[1, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 36, 60, 61, 68, 99, 121, 122, 123, 124, 228, 282, 299, 308]),
    ("book-b", &[4, 5, 15, 18, 23, 25, 26, 27, 29, 153, 159]),
    ("book-c", &[2, 11, 12, 13, 15, 21, 69, 100, 397, 416]),
    ("book-a", &[5, 6, 20, 21, 25, 27, 28, 29, 32, 39, 53, 54, 74, 94, 169, 200, 335, 375]),
    ("book-d", &[1, 3, 4, 5, 6, 7, 8, 9, 10, 56, 92, 107, 212, 222, 368]),
];

/// Set to `1` to rewrite the local fixtures instead of comparing against them.
const REGEN_ENV: &str = "LECTRICE_REGEN_FIXTURES";

#[test]
#[ignore = "reads local books"]
fn cleaner_fixtures_match_the_books() {
    let regenerate = std::env::var(REGEN_ENV).is_ok_and(|value| value == "1");
    let source = text_source();
    let mut stale = Vec::new();
    for (key, pages) in FIXTURE_PAGES {
        let Some(book) = book(key) else { return };
        let content = source.read_runs(&book.bytes(), &Cancellation::default()).unwrap();
        let path = book_fixture_dir().join(format!("{key}.jsonl"));
        let expected = fixture_text(&content, pages);
        if regenerate {
            std::fs::create_dir_all(book_fixture_dir()).unwrap();
            std::fs::write(&path, expected).unwrap();
            println!("{} written", path.display());
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(expected.as_str()) {
            stale.push(path.display().to_string());
        }
    }
    assert!(stale.is_empty(), "fixtures differ from the books: {stale:?}; rerun with {REGEN_ENV}=1 to rewrite them");
}

fn fixture_text(content: &PdfContent, pages: &[u32]) -> String {
    let kept_pages: Vec<_> = content
        .pages
        .iter()
        .filter(|page| pages.contains(&page.index))
        .map(|page| json!({ "index": page.index, "width": page.width, "height": page.height, "label": page.label }))
        .collect();
    let header = json!({ "title": content.title, "pages": kept_pages, "outline": content.outline });
    let mut text = format!("{header}\n");
    for run in content.runs.iter().filter(|run| pages.contains(&run.pdf_page)) {
        let bbox = run.bbox;
        let row = json!([
            run.pdf_page,
            round(bbox.left),
            round(bbox.bottom),
            round(bbox.right),
            round(bbox.top),
            round(run.baseline),
            round(run.font_size),
            run.line_end_hyphen,
            run.font_name,
            run.text.trim_end()
        ]);
        writeln!(text, "{row}").unwrap();
    }
    text
}

fn round(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}
