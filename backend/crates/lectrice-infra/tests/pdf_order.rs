//! The order check on the user's books: how many blocks are misplaced, scrambled, missing or doubled compared with
//! the PDF's drawing order and with poppler's reading order.
//! `cargo test -p lectrice-infra --test pdf_order -- --ignored --nocapture`;
//! `LECTRICE_ORDER_PDFS=<a.pdf>:<b.pdf>` checks more files the same way; `LECTRICE_ORDER_DETAILS=<dir>` also
//! writes each finding with its page (book text: keep that folder out of git).

mod order_support;
mod pdf_support;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use lectrice_domain::cleaning::clean_content;
use lectrice_domain::{Cancellation, PdfTextSource};
use order_support::places::{drawn_text, lost_words, misplaced_figures};
use order_support::{Findings, check, drawing_order, poppler_order, poppler_text, removed_by_rule};
use pdf_support::{books, text_source};

const MORE_PDFS_ENV: &str = "LECTRICE_ORDER_PDFS";
const DETAILS_ENV: &str = "LECTRICE_ORDER_DETAILS";

/// The files of `LECTRICE_ORDER_PDFS`; none when it is not set.
fn more_pdfs() -> impl Iterator<Item = PathBuf> {
    let more = std::env::var_os(MORE_PDFS_ENV).unwrap_or_default();
    std::env::split_paths(&more).filter(|path| !path.as_os_str().is_empty()).collect::<Vec<_>>().into_iter()
}

#[test]
#[ignore = "reads local books"]
fn every_book_keeps_its_order() {
    let Some(books) = books() else { return };
    println!("{:<8} {:<9} {:>8} {:>9} {:>9} {:>8} {:>8}", "book", "against", "compared", "misplaced", "scrambled", "missing", "doubled");
    let mut files: Vec<(String, PathBuf)> = books.iter().map(|book| (book.key.to_string(), book.path())).collect();
    files.extend(more_pdfs().map(|path| (path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path)));
    for (key, path) in &files {
        let content = text_source().read_runs(&std::fs::read(path).unwrap(), &Cancellation::default()).unwrap();
        let cleaned = clean_content(&content);
        let mut references = vec![("drawing", drawing_order(&content))];
        references.extend(poppler_order(path).map(|order| ("poppler", order)));
        for (name, reference) in &references {
            let findings = check(&cleaned, reference);
            let [compared, misplaced, scrambled, missing, doubled] = findings.counts();
            println!("{:<8} {name:<9} {compared:>8} {misplaced:>9} {scrambled:>9} {missing:>8} {doubled:>8}", key);
            if let Some(directory) = std::env::var_os(DETAILS_ENV) {
                write_details(Path::new(&directory), key, name, &findings);
            }
        }
        println!("{:<8} removed   {:?}", key, removed_by_rule(&cleaned));
    }
}

/// No figure on the wrong side of its neighbours and no lost word, on every real book.
#[test]
#[ignore = "reads local books"]
fn every_book_keeps_its_figures_in_place_and_its_words() {
    let Some(books) = books() else { return };
    let mut files: Vec<(String, PathBuf)> = books.iter().map(|book| (book.key.to_string(), book.path())).collect();
    files.extend(more_pdfs().map(|path| ("more".to_string(), path)));
    let mut faults = Vec::new();
    for (key, path) in &files {
        let content = text_source().read_runs(&std::fs::read(path).unwrap(), &Cancellation::default()).unwrap();
        let cleaned = clean_content(&content);
        let misplaced = misplaced_figures(&cleaned, &content);
        let mut lost = lost_words(&cleaned, &drawn_text(&content));
        // A word only one of the two readers sees can be that reader's own mistake (a missing space).
        let by_poppler = poppler_text(path).map(|text| lost_words(&cleaned, &text));
        if let Some(by_poppler) = by_poppler {
            lost.retain(|word| by_poppler.contains(word));
        }
        println!(
            "{key:<8} figures out of place: {misplaced:?}; lost words: {} on pages {:?}",
            lost.len(),
            lost.iter().map(|(page, _)| *page).collect::<BTreeSet<_>>()
        );
        if let Some(directory) = std::env::var_os(DETAILS_ENV) {
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                Path::new(&directory).join(format!("{key}-words.tsv")),
                lost.iter().map(|(page, word)| format!("{page}\t{word}\n")).collect::<String>(),
            )
            .unwrap();
        }
        if !misplaced.is_empty() || !lost.is_empty() {
            faults.push(key.clone());
        }
    }
    assert!(faults.is_empty(), "figures out of place or words lost in {faults:?}");
}

fn write_details(directory: &Path, book: &str, against: &str, findings: &Findings) {
    let mut report = String::new();
    let lists = [("misplaced", &findings.misplaced), ("scrambled", &findings.scrambled), ("missing", &findings.missing), ("doubled", &findings.doubled)];
    for (name, list) in lists {
        for (page, text) in list {
            writeln!(report, "{name}\t{page}\t{text}").unwrap();
        }
    }
    std::fs::create_dir_all(directory).unwrap();
    std::fs::write(directory.join(format!("{book}-{against}.tsv")), report).unwrap();
}
