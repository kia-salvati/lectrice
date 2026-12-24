//! A guard for everything that an import does after the PDF is read: cleaning, sentences, contents, pictures' places, saving. Twice the
//! document may take about twice the work, and the same texts on fewer pages about as much. A step that goes through the whole document
//! for each thing in it takes four times as long, which shows here long before it is slow: a PDF of some kilobytes can hold a million
//! texts.
//!
//! `cleaning_growth.rs` in `lectrice-domain` looks at single pages and at the words that come out. A step that is new, or that looks for
//! something not drawn below, needs a document here.

#[path = "../../lectrice-domain/tests/invented_pages/mod.rs"]
mod invented_pages;
mod read_pdf;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use invented_pages::{BODY, FONTS, LAYOUTS, Layout, Sheets, this_thread, work_of};
use lectrice_domain::{ErrorName, GraphicKind, OutlineItem, PdfContent};
use read_pdf::import;

/// Twice the document may take this many times the work…
const MAX_GROWTH: f64 = 2.4;
/// …and this much more: what a computer does beside the test.
const NOISE: Duration = Duration::from_millis(60);
/// A document that seems to take too long is measured again so often, and its least work counts.
const TRIES: usize = 3;
const TEXTS: usize = 20_000;
const TEXTS_ON_A_PAGE: usize = 1_000;
/// Of lines with some hundred letters.
const LONG_LINES_ON_A_PAGE: usize = 50;

// ---- documents ----

/// Each fills one page after the other with about so many texts.
type Pages = fn(&mut Sheets, usize);

const DOCUMENTS: [(&str, Pages); 12] = [
    ("one listing", listing),
    ("one listing of numbered lines", numbered_listing),
    ("one paragraph with notes and pictures beside it", endless_paragraph),
    ("one paragraph with citations in every sentence", cited_paragraph),
    ("one paragraph with quotes that never close", open_quotes),
    ("one paragraph of tiny sentences", tiny_sentences),
    ("headings named like lists of references", reference_headings),
    ("headings and bookmarks, each with a name and a size of its own", named_headings),
    ("bookmarks to pages without headings", bookmarks_to_text),
    ("bookmarks that all name the same", equal_bookmarks),
    ("chapters named by the running heads", chapters_in_heads),
    ("one table over all pages", long_table),
];

/// Pages high enough for their lines, which stay clear of the edges, where running heads are.
fn tall_page(sheets: &mut Sheets, lines: usize) {
    let height = lines as f32 * 16.0;
    let page = sheets.content.pages.last_mut().unwrap();
    (page.height, sheets.y) = (height, height * 0.85);
}

/// The document's pages, `lines` on each. The first one is there already.
fn each_page(sheets: &mut Sheets, texts: usize, texts_on_a_page: usize, mut fill: impl FnMut(&mut Sheets, usize)) {
    for page in 0..texts / texts_on_a_page {
        if page > 0 {
            sheets.page();
        }
        fill(sheets, page);
    }
}

fn lines(sheets: &mut Sheets, count: usize, on_a_page: usize, (font, size): (&str, f32), mut text: impl FnMut(&mut Sheets, usize) -> String) {
    each_page(sheets, count, on_a_page, |sheets, _| {
        tall_page(sheets, on_a_page);
        for line in 0..on_a_page {
            let (baseline, text) = (sheets.room(12.0), text(sheets, line));
            sheets.set(54.0, baseline, size, font, &text);
        }
    });
}

/// In small type of one width, under text that is long enough to be the document's own.
fn listing_of(sheets: &mut Sheets, texts: usize, text: impl FnMut(&mut Sheets, usize) -> String) {
    tall_page(sheets, TEXTS_ON_A_PAGE);
    sheets.paragraph(54.0, texts / 100, 200);
    sheets.page();
    lines(sheets, texts, TEXTS_ON_A_PAGE, (FONTS[4], 8.0), text);
}

fn listing(sheets: &mut Sheets, texts: usize) {
    listing_of(sheets, texts * 2, |sheets, line| format!("{} = {line};", sheets.new_words(1)));
}

/// Each line looks like an item of a list, inside one text.
fn numbered_listing(sheets: &mut Sheets, texts: usize) {
    listing_of(sheets, texts / 5, |_, _| "1. Aa.".into());
}

/// Sentences end inside the lines, which are all full, so the paragraph goes on over every page.
fn endless_paragraph(sheets: &mut Sheets, texts: usize) {
    const NOTES: usize = 400;
    each_page(sheets, texts * 3, TEXTS_ON_A_PAGE, |sheets, _| {
        tall_page(sheets, TEXTS_ON_A_PAGE);
        for line in 0..TEXTS_ON_A_PAGE - NOTES {
            let (baseline, text) = (sheets.room(12.0), format!("{}. Q{}", sheets.new_words(3), &sheets.new_words(3)[1..]));
            sheets.set(54.0, baseline, 10.0, BODY, &text);
            if line % 20 == 0 {
                sheets.set(434.0, baseline + 3.0, 6.0, BODY, &(1 + line / 20).to_string());
            }
            if line % 4 == 0 {
                let fingerprint = sheets.content.graphics.len() as u64;
                sheets.shape(GraphicKind::Image { fingerprint }, 500.0, baseline, 30.0, 30.0);
            }
        }
        for note in 0..NOTES {
            let (baseline, text) = (sheets.room(10.0), sheets.sentence(5));
            sheets.set(54.0, baseline, 8.0, BODY, &format!("{} {text}", 1 + note));
        }
    });
}

fn cited_paragraph(sheets: &mut Sheets, texts: usize) {
    lines(sheets, texts / 25, LONG_LINES_ON_A_PAGE, (BODY, 10.0), |_, _| format!("so {}it", "it is [1]. As it was [2]. ".repeat(12)));
}

fn open_quotes(sheets: &mut Sheets, texts: usize) {
    lines(sheets, texts / 50, LONG_LINES_ON_A_PAGE, (BODY, 10.0), |_, _| format!("so {}it", "\u{201c}it is. As it was. ".repeat(15)));
}

fn tiny_sentences(sheets: &mut Sheets, texts: usize) {
    lines(sheets, texts / 25, LONG_LINES_ON_A_PAGE, (BODY, 10.0), |_, _| format!("so {}it", "a! ".repeat(100)));
}

fn headings(sheets: &mut Sheets, texts: usize, mut heading: impl FnMut(&mut Sheets, usize) -> (f32, String)) {
    let mut count = 0;
    each_page(sheets, texts, TEXTS_ON_A_PAGE, |sheets, _| {
        tall_page(sheets, TEXTS_ON_A_PAGE * 4);
        for _ in 0..TEXTS_ON_A_PAGE / 2 {
            let (baseline, (size, title)) = (sheets.room(60.0), heading(sheets, count));
            sheets.set(54.0, baseline, size, FONTS[1], &title);
            sheets.room(20.0);
            sheets.paragraph(54.0, 1, 6);
            count += 1;
        }
    });
}

fn reference_headings(sheets: &mut Sheets, texts: usize) {
    headings(sheets, texts, |_, _| (16.0, "1. References".into()));
}

fn named_headings(sheets: &mut Sheets, texts: usize) {
    headings(sheets, texts, |sheets, count| {
        let title = sheets.new_words(3);
        let pdf_page = Some(sheets.content.pages.len() as u32);
        sheets.content.outline.push(OutlineItem { title: format!("{title} {}", ["", "more"][count % 2]), level: 1 + (count % 3) as u8, pdf_page });
        (16.0 + count as f32 * 0.5, title)
    });
}

fn bookmarks_to_text(sheets: &mut Sheets, texts: usize) {
    headings(sheets, texts, |sheets, _| (16.0, sheets.new_words(3)));
    let last = sheets.content.pages.len() as u32 + 1;
    sheets.page();
    let items = (0..texts / 4).map(|item| OutlineItem { title: format!("Plate {item}"), level: 1, pdf_page: Some(last) });
    sheets.content.outline = items.collect();
}

fn equal_bookmarks(sheets: &mut Sheets, texts: usize) {
    headings(sheets, texts, |_, _| (16.0, "What the keeper wrote".into()));
    let items = (0..texts / 4).map(|item| OutlineItem { title: "What the keeper wrote".into(), level: 1, pdf_page: Some(100_000 + item as u32) });
    sheets.content.outline = items.collect();
}

fn chapters_in_heads(sheets: &mut Sheets, texts: usize) {
    each_page(sheets, texts, 20, |sheets, page| {
        sheets.y = 700.0;
        sheets.set(54.0, 770.0, 8.0, BODY, &format!("Chapter {} The keeper wrote", 1 + page / 3 % 999));
        sheets.set(54.0, 650.0, 16.0, FONTS[1], "What the keeper wrote");
        sheets.room(70.0);
        sheets.paragraph(54.0, 18, 6);
    });
}

fn long_table(sheets: &mut Sheets, texts: usize) {
    each_page(sheets, texts, TEXTS_ON_A_PAGE, |sheets, _| {
        tall_page(sheets, TEXTS_ON_A_PAGE);
        for _ in 0..TEXTS_ON_A_PAGE / 4 {
            let baseline = sheets.room(14.0);
            for column in 0..4 {
                let text = sheets.new_words(1);
                sheets.set(54.0 + column as f32 * 110.0, baseline, 9.0, FONTS[2], &text);
            }
        }
    });
}

/// One of the layouts of [`LAYOUTS`], again and again.
fn repeated(sheets: &mut Sheets, texts: usize, texts_on_a_page: usize, layout: Layout) {
    each_page(sheets, texts, texts_on_a_page, |sheets, _| layout(sheets, texts_on_a_page));
}

// ---- the import ----

/// What this thread has done so far; where nobody tells, what the clock says.
fn work_so_far(started: Instant) -> Duration {
    let work = work_of(&this_thread());
    if work.is_zero() { started.elapsed() } else { work }
}

/// How long it takes to clean and save the document.
fn work_to_import(content: PdfContent) -> Duration {
    let started = Instant::now();
    let before = work_so_far(started);
    // The same few letters at the edge of every page are no text.
    let outcome = import(content).map_err(|error| error.primary());
    assert!(matches!(outcome, Ok(()) | Err(ErrorName::PdfNoText)), "{outcome:?}");
    work_so_far(started) - before
}

type Document = Box<dyn Fn() -> PdfContent + Sync>;

/// Two documents, of which the second may take [`MAX_GROWTH`] times the work of the first.
struct Pair {
    name: String,
    first: Document,
    second: Document,
}

impl Pair {
    fn new(name: String, first: impl Fn(&mut Sheets) + Sync + 'static, second: impl Fn(&mut Sheets) + Sync + 'static) -> Self {
        fn document(fill: impl Fn(&mut Sheets) + Sync + 'static) -> Document {
            Box::new(move || {
                let mut sheets = Sheets::new(7);
                fill(&mut sheets);
                sheets.content
            })
        }
        Self { name, first: document(first), second: document(second) }
    }

    /// `None` when the second takes no longer than it may, else what was measured.
    fn too_long(&self) -> Option<String> {
        let least = |document: &Document, tries: usize| (0..tries).map(|_| work_to_import(document())).min().unwrap();
        let is_too_much = |first: Duration, second: Duration| second > first.mul_f64(MAX_GROWTH) + NOISE;
        let (mut first, mut second) = (least(&self.first, 1), least(&self.second, 1));
        if is_too_much(first, second) {
            (first, second) = (first.min(least(&self.first, TRIES - 1)), second.min(least(&self.second, TRIES - 1)));
        }
        let report = format!("{}: {first:.2?}, then {second:.2?}", self.name);
        println!("{report}");
        is_too_much(first, second).then_some(report)
    }
}

fn check_growth(pairs: &[Pair]) {
    const AT_A_TIME: usize = 3;
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..AT_A_TIME {
            scope.spawn(|| {
                while let Some(pair) = pairs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let report = pair.too_long();
                    failed.lock().unwrap().extend(report);
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "these grow faster than their documents:\n{}", failed.join("\n"));
}

#[test]
fn twice_the_document_takes_about_twice_the_work() {
    let long = DOCUMENTS.map(|(name, pages)| Pair::new(name.into(), move |sheets| pages(sheets, TEXTS), move |sheets| pages(sheets, TEXTS * 2)));
    let of_layouts = LAYOUTS.map(|(name, layout)| {
        let pages = move |texts: usize| move |sheets: &mut Sheets| repeated(sheets, texts, TEXTS_ON_A_PAGE, layout);
        Pair::new(format!("pages of {name}"), pages(TEXTS), pages(TEXTS * 2))
    });
    check_growth(&long.into_iter().chain(of_layouts).collect::<Vec<_>>());
}

/// No step may go through whole pages again for each text on them.
#[test]
fn the_same_texts_on_a_few_full_pages_take_no_longer() {
    const FULL_PAGE: usize = 9_000;
    const PAGES: usize = 6;
    let pairs = LAYOUTS.map(|(name, layout)| {
        let pages_with = move |texts: usize| move |sheets: &mut Sheets| repeated(sheets, FULL_PAGE * PAGES, texts, layout);
        Pair::new(format!("full pages of {name}"), pages_with(TEXTS_ON_A_PAGE), pages_with(FULL_PAGE))
    });
    check_growth(&pairs);
}
