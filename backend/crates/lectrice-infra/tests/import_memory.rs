//! What it takes to clean and save a document, against what [`PdfContent::cleaning_bytes`] says before anything is cleaned: with less free
//! memory than that, a PDF is refused, and past it the system would end the app. In a process of its own, because the peak counts everything
//! a process does.
#![cfg(target_os = "linux")]

#[path = "../../lectrice-domain/tests/invented_pages/mod.rs"]
mod invented_pages;
mod read_pdf;

use invented_pages::{BODY, Sheets, memory_mb};
use lectrice_domain::{Document, GraphicKind, OutlineItem, PdfContent, PdfPage};
use read_pdf::import;

const MEGABYTE: u64 = 1024 * 1024;
/// What the system rounds and the allocator keeps.
const SLACK_MB: u64 = 30;

/// The most this process held since the last call.
fn peak_mb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmHWM:")).unwrap();
    let peak = line.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024;
    std::fs::write("/proc/self/clear_refs", "5").unwrap();
    peak
}

/// `count` lines on pages of a hundred.
fn lines(count: usize, text: &str) -> Sheets {
    let mut sheets = Sheets::new(7);
    for line in 0..count {
        if line % 100 == 0 {
            if line > 0 {
                sheets.page();
            }
            sheets.content.pages.last_mut().unwrap().height = 2_000.0;
            sheets.y = 1_700.0;
        }
        let baseline = sheets.room(12.0);
        sheets.set(54.0, baseline, 10.0, BODY, text);
    }
    sheets
}

/// As many sentences as a document can have, in few texts.
fn sentences() -> PdfContent {
    let of_a_line = 1_000;
    lines(Document::MAX_SENTENCES / of_a_line - 1, &format!("so {}it", "a! ".repeat(of_a_line))).content
}

fn labels_and_bookmarks() -> PdfContent {
    const COUNT: u32 = 20_000;
    let mut content = lines(100, "The lamp burned all night.").content;
    let first = content.pages.len() as u32;
    let page = content.pages[0].clone();
    content.pages.extend((first..COUNT).map(|index| PdfPage { index: index + 1, ..page.clone() }));
    content.pages.iter_mut().for_each(|page| page.label = Some("x".repeat(PdfPage::MAX_LABEL_CHARS)));
    let item = |index: u32| OutlineItem { title: "word ".repeat(OutlineItem::MAX_TITLE_CHARS / 5), level: 1, pdf_page: Some(index % 9 + 1) };
    content.outline = (0..COUNT).map(item).collect();
    content
}

/// None at the place of another.
fn drawings() -> PdfContent {
    const PAGES: usize = 200;
    const ON_A_PAGE: usize = 5_000;
    const IN_A_ROW: usize = 70;
    let mut sheets = lines(100 * PAGES, "The lamp burned all night.");
    let mut graphics = std::mem::take(&mut sheets.content.graphics);
    for page in 0..PAGES {
        for index in 0..ON_A_PAGE {
            let (left, bottom) = ((index % IN_A_ROW) as f32 * 8.0, (index / IN_A_ROW) as f32 * 8.0);
            sheets.shape(GraphicKind::Straight, left, bottom, 4.0 + page as f32 * 8.0, 4.0);
        }
        graphics.extend(sheets.content.graphics.drain(..).map(|graphic| lectrice_domain::PageGraphic { pdf_page: page as u32 + 1, ..graphic }));
    }
    sheets.content.graphics = graphics;
    sheets.content
}

#[test]
fn an_import_takes_no_more_memory_than_it_says() {
    let documents = [
        ("labels and bookmarks", labels_and_bookmarks()),
        ("prose", lines(40_000, "The lamp burned all night, and the keeper wrote it down. Then he slept.").content),
        ("texts of a letter", lines(200_000, "k").content),
        ("sentences", sentences()),
        ("drawings", drawings()),
    ];
    for (name, content) in documents {
        let (estimate_mb, before) = (content.cleaning_bytes() / MEGABYTE, memory_mb());
        peak_mb();
        import(content).unwrap();
        let used_mb = peak_mb().saturating_sub(before);
        println!("{name}: {used_mb} MB, said {estimate_mb} MB");
        assert!(used_mb <= estimate_mb + SLACK_MB, "{name}: {used_mb} MB, said {estimate_mb} MB");
    }
}
