//! A guard for every rule of the cleaning, also for those that are written later. A PDF is untrusted input: a few kilobytes can put
//! thousands of texts and shapes at any place of a page. Pages that no book has, made from fixed seeds, go through the whole cleaning.
//! None may take long, take much memory, lose a word or give one twice.
//!
//! A new rule that compares everything on a page with everything else, copies text for each thing it finds, or waits for a number that
//! never comes, fails here. A rule that looks for a layout not drawn in [`invented_pages`] needs that layout added to [`LAYOUTS`]. What
//! is as long as the whole document, and what comes after the cleaning, is for `import_growth.rs` in `lectrice-infra`.

mod invented_pages;

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use invented_pages::{BODY, FONTS, LAYOUTS, Sheets, TEXTS_THAT_RULES_COMPARE, WORD_LENGTH, WORD_START, memory_mb, tall_pictures, this_thread, work_of};
use lectrice_domain::cleaning::{RuleBasedCleaner, clean_content};
use lectrice_domain::{Cancellation, CleanedDocument, Deadline, DocumentCleaner, ErrorName, OutlineItem, PdfContent};

/// For one document, in time of the processor: on a busy computer the clock says little. None needs a third of it.
const MAX_WORK: Duration = Duration::from_millis(2_500);
/// On the clock, for a rule that waits instead of working, and for systems that don't tell the work of a thread.
const MAX_TIME: Duration = Duration::from_secs(30);
/// Of the whole test program, which needs about half of it.
const MAX_MEMORY_MB: u64 = 600;
const WATCH_TICK: Duration = Duration::from_millis(10);

// ---- the limits ----

/// Cleans the document. Over its time or memory the whole test program ends at once: nothing else stops a rule that goes on for ever,
/// and one that takes all memory would take the computer along.
fn clean_in_time(name: &str, content: &PdfContent) -> CleanedDocument {
    let (done, answer) = mpsc::channel();
    let (starts, thread) = mpsc::channel();
    let started = Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            starts.send(this_thread()).unwrap();
            // The other end only goes with the whole test.
            let _ = done.send(clean_content(content));
        });
        let thread = thread.recv().unwrap();
        loop {
            match answer.recv_timeout(WATCH_TICK) {
                Ok(cleaned) => return cleaned,
                Err(RecvTimeoutError::Disconnected) => panic!("the cleaning failed on {name}"),
                Err(RecvTimeoutError::Timeout) => {}
            }
            let (work, memory_mb) = (work_of(&thread), memory_mb());
            if work > MAX_WORK || started.elapsed() > MAX_TIME || memory_mb > MAX_MEMORY_MB {
                let (texts, shapes, time) = (content.runs.len(), content.graphics.len(), started.elapsed());
                // Written past the test's own capture, which is lost here.
                let _ =
                    writeln!(std::io::stderr(), "\nTOO EXPENSIVE: {name} ({texts} texts, {shapes} shapes): {work:.1?} of work in {time:.1?}, {memory_mb} MB");
                std::process::exit(1);
            }
        }
    })
}

fn count_words<'a>(texts: impl Iterator<Item = &'a str>) -> HashMap<String, usize> {
    let mut words = HashMap::new();
    for text in texts.map(str::to_lowercase) {
        for (start, _) in text.match_indices(WORD_START) {
            let word: String = text[start..].chars().take(WORD_LENGTH).collect();
            *words.entry(word).or_default() += 1;
        }
    }
    words
}

/// Every word comes out once: shown, or named among what was removed. And little else does, such as the marks between cells.
fn check(name: &str, content: &PdfContent) {
    const MAX_ADDED_TO_A_TEXT: usize = 300;
    let cleaned = clean_in_time(name, content);
    let shown = cleaned.blocks.iter().flat_map(|block| &block.spans).map(|span| span.text.as_str());
    let out: Vec<&str> = shown.chain(cleaned.removed.iter().map(|line| line.text.as_str())).collect();
    let (letters_in, letters_out) = (content.runs.iter().map(|run| run.text.len()).sum::<usize>(), out.iter().map(|text| text.len()).sum::<usize>());
    assert!(letters_out <= letters_in * 2 + content.runs.len() * MAX_ADDED_TO_A_TEXT, "{name}: {letters_in} bytes in, {letters_out} out");
    let came_out = count_words(out.into_iter());
    let went_in = count_words(content.runs.iter().map(|run| run.text.as_str()));
    let differs = |word: &&String| came_out.get(*word) != went_in.get(*word);
    let wrong: Vec<(&String, Option<&usize>)> = went_in.keys().filter(differs).map(|word| (word, came_out.get(word))).take(5).collect();
    assert!(wrong.is_empty() && came_out.len() == went_in.len(), "{name}: not once each: {wrong:?}, {} words in, {} out", went_in.len(), came_out.len());
}

/// The tests take turns: each looks at the time and the memory of the whole program.
static TURN: Mutex<()> = Mutex::new(());

/// Some at a time, so that the tests take seconds: few enough that they don't take each other's time and memory.
fn check_all(count: usize, document: impl Fn(usize) -> (String, PdfContent) + Sync) {
    const AT_A_TIME: usize = 4;
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..AT_A_TIME {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= count {
                        break;
                    }
                    let (name, content) = document(index);
                    check(&name, &content);
                }
            });
        }
    });
}

// ---- the documents ----

#[test]
fn a_page_full_of_one_layout_is_cheap() {
    let amounts = [TEXTS_THAT_RULES_COMPARE, TEXTS_THAT_RULES_COMPARE, PdfContent::MAX_PAGE_TEXTS];
    check_all(LAYOUTS.len() * amounts.len(), |seed| {
        let ((name, layout), texts) = (LAYOUTS[seed % LAYOUTS.len()], amounts[seed / LAYOUTS.len()]);
        let mut sheets = Sheets::new(seed as u64);
        layout(&mut sheets, texts);
        (format!("{name}, {texts} texts, seed {seed}"), sheets.content)
    });
}

/// What goes on from page to page (a table, a listing, a paragraph) is put together for the whole document.
#[test]
fn a_layout_that_goes_on_over_many_pages_is_cheap() {
    const PAGES: usize = 12;
    check_all(LAYOUTS.len(), |index| {
        let (name, layout) = LAYOUTS[index];
        let mut sheets = Sheets::new(500 + index as u64);
        for page in 0..PAGES {
            if page > 0 {
                sheets.page();
            }
            layout(&mut sheets, 1_500);
        }
        (format!("{name}, on {PAGES} pages"), sheets.content)
    });
}

/// Some layouts together on each of a few pages, with odd numbers in some documents.
fn mixed(seed: usize) -> (String, PdfContent) {
    let mut sheets = Sheets::new(1_000 + seed as u64);
    for page in 0..1 + sheets.random.below(3) {
        if page > 0 {
            sheets.page();
        }
        let layouts = 1 + sheets.random.below(4);
        for _ in 0..layouts {
            let (_, layout) = sheets.random.pick(&LAYOUTS);
            layout(&mut sheets, TEXTS_THAT_RULES_COMPARE / layouts);
        }
    }
    let every = [0, 3_000, 200, 12][seed % 4];
    if every > 0 {
        sheets.twist(every);
    }
    (format!("mixed layouts, seed {seed}"), sheets.content)
}

#[test]
fn layouts_together_and_numbers_no_page_has_are_cheap() {
    check_all(40, mixed);
}

#[test]
#[ignore = "takes minutes: for a new rule, before it is merged"]
fn many_more_layouts_together_are_cheap() {
    check_all(1_000, |seed| mixed(40 + seed));
}

fn tall_pictures_on(pages: usize, texts: usize) -> PdfContent {
    let mut sheets = Sheets::new(11);
    for page in 0..pages {
        if page > 0 {
            sheets.page();
        }
        tall_pictures(&mut sheets, texts);
    }
    sheets.content
}

/// What repeats is looked for on several pages, and the pages of the layouts above that are this full stand alone.
#[test]
fn pictures_that_repeat_on_full_pages_are_cheap() {
    check_all(1, |_| ("one small picture on several full pages".to_string(), tall_pictures_on(3, 28_000)));
}

/// One picture alone can keep the rule that compares it with its pages busy for long.
#[test]
fn comparing_what_repeats_ends_with_the_time_of_the_import() {
    const TIME: Duration = Duration::from_millis(1_500);
    const MAX_LATE: Duration = Duration::from_secs(1);
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let content = tall_pictures_on(45, 2_900);
    let (thread, started) = (this_thread(), Instant::now());
    let before = work_of(&thread);
    let outcome = RuleBasedCleaner.clean(content, &Deadline::after(TIME), &Cancellation::default());
    let work = work_of(&thread) - before;
    assert_eq!(outcome.map(|_| ()).map_err(|error| error.primary()), Err(ErrorName::PdfTooComplex));
    assert!(work < TIME + MAX_LATE, "{work:.1?} of work in {:.1?}", started.elapsed());
}

/// Rules that compare the pages, headings, notes and bookmarks of the whole document with each other.
#[test]
fn a_long_document_is_cheap() {
    const PAGES: usize = 3_000;
    let mut sheets = Sheets::new(7);
    for index in 0..PAGES {
        if index > 0 {
            sheets.page();
        }
        sheets.y = 760.0;
        let (header, heading) = (sheets.new_words(2), sheets.new_words(3));
        sheets.set(54.0, 770.0, 8.0, BODY, &header);
        sheets.set(500.0, 770.0, 8.0, BODY, &(index + 1).to_string());
        let baseline = sheets.room(30.0);
        sheets.set(54.0, baseline, 16.0, FONTS[1], &heading);
        sheets.paragraph(54.0, 3, 9);
        sheets.set(400.0, sheets.y + 3.0, 6.0, BODY, &(1 + index % 900).to_string());
        let note = sheets.sentence(5);
        sheets.set(54.0, 40.0, 8.0, BODY, &format!("{} {note}", 1 + index % 900));
        for item in 0..4 {
            let title = if item == 0 { heading.clone() } else { "What the keeper wrote".to_string() };
            sheets.content.outline.push(OutlineItem { title, level: 1 + item, pdf_page: Some(sheets.page_index()) });
        }
    }
    check_all(1, |_| ("a long document".to_string(), sheets.content.clone()));
}
