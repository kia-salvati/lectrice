//! PDFs built to exhaust the import, read through PDFium: each one is a few kilobytes of invented content that once
//! cost hours of work, gigabytes of memory, or a picture no reader can lay out.
#![cfg(feature = "pdfium")]

mod pdf_support;

use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use lectrice_domain::cleaning::{RuleBasedCleaner, clean_content};
use lectrice_domain::{
    AppError, BlockKind, BoundingBox, Cancellation, Deadline, DocumentCleaner, EncodedImage, ErrorName, FigureRegion, PdfFigureSource, PdfTextSource,
};
use pdf_support::text_source;

const FIRST_PAGE_OBJECT: usize = 7;
const BODY: [&str; 4] = [
    "Plain invented words about lamps and rivers fill this line of the page",
    "and the quiet garden paths go on behind the copper kettle of the house",
    "while a silver ladder leans on the orchard wall beside the old bridge",
    "until the winter candle is put out and the harbor signal shows again.",
];
/// Far above what the fixed code needs, far below what the unfixed code took.
const PATIENCE: Duration = Duration::from_secs(60);

/// One page per `(width, height, content)`. Fonts `/F1` and `/F2`. `shared` is one more stream: `/X0` draws it, and font
/// `/F3` has it as its letter map.
fn pdf_of(pages: &[(f32, f32, String)], shared: &str) -> Vec<u8> {
    let stream = |dictionary: &str, content: &str| format!("<< {dictionary} /Length {} >>\nstream\n{content}\nendstream", content.len());
    let kids: String = (0..pages.len()).map(|index| format!("{} 0 R ", FIRST_PAGE_OBJECT + index * 2)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>".to_string(),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 5000 5000]", shared),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /ToUnicode 5 0 R >>".to_string(),
    ];
    for (index, (width, height, content)) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Contents {} 0 R /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 6 0 R >> /XObject << /X0 5 0 R >> >> >>",
            FIRST_PAGE_OBJECT + index * 2 + 1
        ));
        objects.push(stream("", content));
    }
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        write!(pdf, "{} 0 obj\n{body}\nendobj\n", index + 1).unwrap();
    }
    let xref = pdf.len();
    write!(pdf, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).unwrap();
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").unwrap();
    }
    write!(pdf, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).unwrap();
    pdf.into_bytes()
}

/// The body lines, set from `top` down.
fn body(left: f32, top: f32) -> String {
    BODY.iter().enumerate().fold(String::new(), |mut content, (row, line)| {
        writeln!(content, "BT /F1 10 Tf {left} {} Td ({line}) Tj ET", top - row as f32 * 12.0).unwrap();
        content
    })
}

/// The text matrix stretches each word to a type size of a million points. Every such run made the reading order look at
/// two million rows: 20 000 of them (a 57 kB file) kept the import busy for hours.
#[test]
fn words_in_a_type_size_of_a_million_points_do_not_hold_the_cleaner() {
    let mut content = body(54.0, 700.0);
    for index in 0..20_000 {
        let (font, left, bottom) = (1 + index % 2, 20 + index % 280 * 2, 10.0 + (index / 280) as f32 * 0.5);
        writeln!(content, "BT /F{font} 100 Tf 0.01 0 0 10000 {left} {bottom} Tm (w{}) Tj ET", index % 10).unwrap();
    }
    let read = text_source().read_runs(&pdf_of(&[(612.0, 792.0, content)], ""), &Cancellation::default()).unwrap();
    assert!(read.runs.iter().filter(|run| run.font_size > 100_000.0).count() > 10_000, "PDFium reports the huge runs");

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    let shown: String = cleaned.blocks.iter().flat_map(|block| &block.spans).map(|span| span.text.as_str()).collect();
    assert!(shown.contains("quiet garden paths"), "the page's own text is still read");
}

/// One letter above the other, each near the next only, beside a column of small drawings: every drawing followed the
/// whole chain, one letter per pass over all of them.
#[test]
fn a_chain_of_labels_beside_many_drawings_does_not_hold_the_cleaner() {
    let labels = 12_000;
    let height = labels as f32 * 1.5 + 600.0;
    let mut content = body(300.0, height - 20.0);
    for index in 0..labels {
        writeln!(content, "BT /F2 1 Tf 20 {} Td (k) Tj ET", 50.0 + index as f32 * 1.5).unwrap();
    }
    for bottom in (50..labels * 3 / 2).step_by(40) {
        let top = bottom + 30;
        writeln!(content, "30 {bottom} m 35 {top} 50 {top} 54 {bottom} c S\n30 {} m 35 {} 50 {} 54 {} c S", bottom + 2, top - 2, top - 2, bottom + 2).unwrap();
    }
    let read = text_source().read_runs(&pdf_of(&[(612.0, height, content)], ""), &Cancellation::default()).unwrap();

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    assert!(cleaned.blocks.iter().any(|block| block.kind == BlockKind::Figure));
}

/// One form of 5 000 curves, shown on every page: 1.5 MB of PDF made the import hold a gigabyte, 7 MB ended the app.
#[test]
fn a_drawing_shown_on_hundreds_of_pages_stays_within_the_graphics_limit() {
    let (per_page, limit, pages) = (5_000, 1_000_000, 204);
    let mut form = String::new();
    for index in 0..per_page {
        let (left, bottom) = (index % 100 * 40, index / 100 * 40);
        writeln!(form, "{left} {bottom} m {} {} {} {} {} {bottom} c S", left + 5, bottom + 30, left + 20, bottom + 30, left + 25).unwrap();
    }
    let shown_moved = |index: usize| format!("q 1 0 0 1 {} {} cm /X0 Do Q\nBT /F1 10 Tf 20 20 Td (invented words) Tj ET\n", index % 50 * 5, index / 50 * 5);
    let pdf = pdf_of(&(0..pages).map(|index| (5000.0, 3000.0, shown_moved(index))).collect::<Vec<_>>(), &form);

    let read = text_source().read_runs(&pdf, &Cancellation::default()).unwrap();

    assert_eq!(read.pages.len(), pages);
    let graphics_on = |page: usize| read.graphics.iter().filter(move |graphic| graphic.pdf_page as usize == page).map(|graphic| graphic.bbox);
    let full_pages = limit / per_page;
    assert!((1..=full_pages).all(|page| graphics_on(page).count() == per_page));
    // The pages after the limit have the same drawing in fewer pieces.
    assert!((full_pages + 1..=pages).all(|page| (1..per_page).contains(&graphics_on(page).count())));
    let whole = |page: usize| graphics_on(page).reduce(BoundingBox::union).unwrap();
    // The first drawing after the limit stands where that of page 1 does, a little higher.
    let (first, last) = (whole(1), whole(full_pages + 1));
    assert!((first.width() - last.width()).abs() < 1.0 && (first.height() - last.height()).abs() < 1.0, "{first:?}, {last:?}");
}

/// A cloud of dots, each drawn by itself, and a drawing after it. A page kept only what it drew first.
#[test]
fn a_page_of_thousands_of_drawings_keeps_the_last_ones() {
    let mut content = body(60.0, 760.0);
    for index in 0..7_000 {
        writeln!(content, "{} {} 2 2 re f", 60 + index * 7_919 % 480, 460 + index * 104_729 % 200).unwrap();
    }
    writeln!(content, "BT /F1 9 Tf 60 440 Td (Figure 5.1. Every house is a dot.) Tj ET\n200 330 m 200 420 330 420 330 330 c S\n330 330 m 420 400 l S").unwrap();
    writeln!(content, "BT /F1 9 Tf 60 310 Td (Figure 5.2. Tank and station.) Tj ET").unwrap();
    let read = text_source().read_runs(&pdf_of(&[(612.0, 792.0, content)], ""), &Cancellation::default()).unwrap();
    let cleaned = clean_content(&read);
    let figures: Vec<BoundingBox> = cleaned.blocks.iter().filter_map(|block| block.figure).map(|figure| figure.bbox).collect();
    assert_eq!(figures.len(), 2, "{figures:?}");
    assert!(figures[0].height() >= 195.0 && figures[0].bottom > 440.0, "all dots: {figures:?}");
    assert!(figures[1].bottom >= 320.0 && figures[1].top <= 440.0 && figures[1].width() >= 215.0, "the drawing under them: {figures:?}");
}

/// 30 points wide and almost 14 000 high: it used to become a picture of 6 x 2400 pixels.
#[test]
fn a_drawing_far_longer_than_wide_gets_no_picture() {
    let height = 14_000.0;
    let content = format!("{}40 20 m 70 13980 l S\n45 20 m 40 7000 70 7000 68 13980 c S\n", body(200.0, height - 50.0));
    let pdf = pdf_of(&[(612.0, height, content)], "");
    let cleaned = clean_content(&text_source().read_runs(&pdf, &Cancellation::default()).unwrap());
    let regions: Vec<_> = cleaned.blocks.iter().filter_map(|block| block.figure).collect();
    assert_eq!(regions.len(), 1, "the drawing is still a figure block, shown as a note");

    let mut images: Vec<EncodedImage> = Vec::new();
    text_source()
        .render_figures(&pdf, &regions, &mut || Ok(Deadline::never()), &Cancellation::default(), &mut |_, image| {
            images.push(image);
            Ok(())
        })
        .unwrap();

    assert!(images.is_empty(), "{:?}", images.iter().map(|image| (image.width, image.height)).collect::<Vec<_>>());
}

/// A letter map that makes thousands of characters of each letter: those texts are left out, also when the map builds on
/// a predefined one, and the page is read with the letters the font has.
#[test]
fn a_letter_map_that_makes_thousands_of_characters_of_each_letter_is_not_followed() {
    let long_text = format!("1 beginbfrange\n<00> <FF> <{}>\nendbfrange\n", "0041".repeat(5_000));
    let content = body(54.0, 700.0).replace("/F1", "/F3");
    for map in [long_text.clone(), format!("/Adobe-Japan1-UCS2 usecmap\n{long_text}")] {
        let read = text_source().read_runs(&pdf_of(&[(612.0, 792.0, content.clone())], &map), &Cancellation::default()).unwrap();

        let characters: usize = read.runs.iter().map(|run| run.text.chars().count()).sum();
        assert!(characters < 1_000, "{characters} characters");
    }
}

/// All characters of a page are in memory at once, so a page may hold only so many.
#[test]
fn a_page_with_more_characters_than_any_book_has_is_refused() {
    let line = "lamp ".repeat(40);
    let content = (0..1_100).fold(String::new(), |mut content, row| {
        writeln!(content, "BT /F1 1 Tf 20 {} Td ({line}) Tj ET", 20.0 + row as f32 * 1.2).unwrap();
        content
    });

    let error = text_source().read_runs(&pdf_of(&[(612.0, 1400.0, content)], ""), &Cancellation::default()).unwrap_err();

    assert_eq!(error.primary(), ErrorName::PdfTooComplex, "{error}");
}

/// The cleaner stops at its deadline, and when its caller gives up, each with its own name.
#[test]
fn cleaning_ends_at_the_deadline_and_when_it_is_cancelled() {
    let read = text_source().read_runs(&pdf_of(&[(612.0, 792.0, body(54.0, 700.0))], ""), &Cancellation::default()).unwrap();

    let late = RuleBasedCleaner.clean(read.clone(), &Deadline::after(Duration::ZERO), &Cancellation::default()).unwrap_err();
    assert_eq!(late.primary(), ErrorName::PdfTooComplex, "{late}");

    let cancellation = Cancellation::default();
    cancellation.cancel();
    let cancelled = RuleBasedCleaner.clean(read, &Deadline::never(), &cancellation).unwrap_err();
    assert_eq!(cancelled.primary(), ErrorName::RequestCancelled, "{cancelled}");
}

/// Rows of prose with the page's number at the foot.
fn numbered_page(top: f32, rows: usize, number: usize) -> String {
    let mut content = String::new();
    for row in 0..rows {
        writeln!(content, "BT /F1 10 Tf 54 {} Td ({}) Tj ET", top - row as f32 * 12.0, BODY[row % BODY.len()]).unwrap();
    }
    writeln!(content, "BT /F1 8 Tf 300 30 Td ({number}) Tj ET").unwrap();
    content
}

/// A line at the top of a page that repeats the page's own number: every repeat was kept as a copy of the whole line.
#[test]
fn a_line_at_the_edge_that_repeats_its_page_number_is_kept_once() {
    let numbers = "1 ".repeat(10_000);
    let line: String = (0..6).map(|_| format!("({numbers}) Tj ")).collect();
    let first = format!("BT /F1 2 Tf 20 770 Td (lamp ) Tj {line}ET\n{}", numbered_page(700.0, 6, 1));
    let pages = [(612.0, 792.0, first), (612.0, 792.0, numbered_page(700.0, 6, 2)), (612.0, 792.0, numbered_page(700.0, 6, 3))];
    let read = text_source().read_runs(&pdf_of(&pages, ""), &Cancellation::default()).unwrap();
    assert!(read.runs.iter().map(|run| run.text.len()).sum::<usize>() > 100_000, "PDFium reports the long line");

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    let shown: String = cleaned.blocks.iter().flat_map(|block| &block.spans).map(|span| span.text.as_str()).collect();
    assert!(shown.contains("quiet garden paths"), "the page's own text is still read");
}

/// Notes at the foot of every page, each with a mark that no text carries: every note read the whole book backwards.
#[test]
fn tens_of_thousands_of_footnotes_are_put_in_their_places_in_time() {
    const SIGNS: [&str; 5] = ["*", "\\206", "\\207", "\\247", "\\266"];
    let (notes, rows) = (2_000, 700);
    let height = 400.0 + notes as f32 * 8.0 + rows as f32 * 12.0;
    let page = |index: usize| {
        let mut content = numbered_page(height - 40.0, rows, index + 1);
        for note in 0..notes {
            let mut mark = String::new();
            let mut left = index * notes + note + 1;
            while left > 0 {
                mark.push_str(SIGNS[left % SIGNS.len()]);
                left /= SIGNS.len();
            }
            writeln!(content, "BT /F1 7 Tf 54 {} Td ({mark} lamp) Tj ET", 40 + (notes - note) * 8).unwrap();
        }
        (612.0, height, content)
    };
    let pages: Vec<(f32, f32, String)> = (0..20).map(page).collect();
    let read = text_source().read_runs(&pdf_of(&pages, ""), &Cancellation::default()).unwrap();

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    let found = cleaned.blocks.iter().filter(|block| block.kind == BlockKind::Footnote).count();
    assert!(found > notes * 19, "{found} notes");
}

/// Captions over labels on one page: every caption asked every line under it whether it is one of the page's labels.
#[test]
fn thousands_of_captions_over_thousands_of_labels_do_not_hold_the_cleaner() {
    let count = 9_000;
    let height = 400.0 + count as f32 * 24.0;
    let mut content = body(54.0, height - 20.0);
    for index in 0..count {
        writeln!(content, "BT /F1 10 Tf 54 {} Td (Figure {} Lamp) Tj ET", height - 80.0 - index as f32 * 12.0, index + 1).unwrap();
        writeln!(content, "BT /F2 7 Tf {} {} Td (ab) Tj ET", 60 + index % 3 * 40, 40 + (count - index) * 12).unwrap();
    }
    writeln!(content, "300 40 m 305 68 350 68 354 40 c S\n300 42 m 320 66 l S").unwrap();
    let read = text_source().read_runs(&pdf_of(&[(612.0, height, content)], ""), &Cancellation::default()).unwrap();

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    assert!(cleaned.blocks.len() > count, "{} blocks", cleaned.blocks.len());
}

/// The same line at the top of every page, made of thousands of short texts set far apart: every cell was a copy of the
/// whole line, once when the page was built and once more when its running head was looked for.
#[test]
fn a_head_of_thousands_of_cells_on_every_page_is_copied_once() {
    let cells = 19_000;
    let mut content = String::from("BT /F1 1 Tf 20 770 Td (Lamp) Tj ET\n");
    for cell in 0..cells {
        writeln!(content, "BT /F1 0.2 Tf {:.2} 770 Td (ab) Tj ET", 40.0 + f64::from(cell) * 0.72).unwrap();
    }
    content.push_str(&body(54.0, 600.0));
    let pages: Vec<(f32, f32, String)> = (0..4).map(|_| (13_800.0, 792.0, content.clone())).collect();
    let read = text_source().read_runs(&pdf_of(&pages, ""), &Cancellation::default()).unwrap();
    assert!(read.runs.len() > cells as usize * pages.len(), "{} runs", read.runs.len());

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    let shown: String = cleaned.blocks.iter().flat_map(|block| &block.spans).map(|span| span.text.as_str()).collect();
    assert!(shown.contains("quiet garden paths"), "the page's own text is still read");
}

/// One line of letters, each with a raised letter after it: every piece asked the whole line before it which run is its
/// largest, and every raised letter read back to the start of the line.
#[test]
fn a_line_of_tens_of_thousands_of_raised_letters_is_read_once() {
    // As many texts as a page may have.
    let pairs = 14_900;
    let (size, raised_size, advance) = (0.15_f64, 0.09, 0.556);
    let mut content = body(54.0, 700.0);
    let mut left = 20.0;
    for _ in 0..pairs {
        writeln!(content, "BT /F1 {size} Tf {left:.3} 400 Td (a) Tj ET").unwrap();
        left += size * advance;
        writeln!(content, "BT /F1 {raised_size} Tf {left:.3} 400.05 Td (n) Tj ET").unwrap();
        left += raised_size * advance;
    }
    let pages: Vec<(f32, f32, String)> = (0..8).map(|_| (left as f32 + 100.0, 792.0, content.clone())).collect();
    let read = text_source().read_runs(&pdf_of(&pages, ""), &Cancellation::default()).unwrap();
    assert!(read.runs.len() > pairs * pages.len(), "{} runs", read.runs.len());

    let started = Instant::now();
    let cleaned = clean_content(&read);

    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
    let shown: String = cleaned.blocks.iter().flat_map(|block| &block.spans).map(|span| span.text.as_str()).collect();
    assert!(shown.contains("quiet garden paths") && shown.contains("aⁿ"), "a raised letter after one letter is a power");
}

/// More figures than fit into memory together: each is handed over before many more are drawn.
#[test]
fn many_large_figures_are_never_in_memory_together() {
    let pages: Vec<_> = (0..40).map(|page| (800.0, 800.0, format!("{page} 0 m 790 790 l 0 790 l h f"))).collect();
    let regions: Vec<_> = (1..=40)
        .map(|pdf_page| FigureRegion { pdf_page, bbox: BoundingBox { left: 0.0, bottom: 0.0, right: 800.0, top: 800.0 }, quarter_turns: 0, column_share: 1.0 })
        .collect();
    let pdf = pdf_of(&pages, "");
    let mut stored = Vec::new();
    text_source()
        .render_figures(&pdf, &regions, &mut || Ok(Deadline::never()), &Cancellation::default(), &mut |index, image| {
            stored.push((index, image.width));
            Ok(())
        })
        .unwrap();
    stored.sort_unstable();
    assert_eq!(stored.iter().map(|(index, _)| *index).collect::<Vec<_>>(), (0..40).collect::<Vec<_>>());

    let mut calls = 0;
    let failed = text_source().render_figures(&pdf, &regions, &mut || Ok(Deadline::never()), &Cancellation::default(), &mut |_, _| {
        calls += 1;
        Err(AppError::new(ErrorName::StorageFull))
    });
    assert_eq!((failed.unwrap_err().primary(), calls), (ErrorName::StorageFull, 1), "an error ends the work at once");
    let late = text_source().render_figures(&pdf, &regions, &mut || Ok(Deadline::after(Duration::ZERO)), &Cancellation::default(), &mut |_, _| {
        panic!("nothing is drawn after the deadline")
    });
    assert_eq!(late.unwrap(), (0..40).collect::<Vec<_>>(), "all are left to a later try");
}

/// PDFium is made for one thread. While one PDF is read or drawn, the next one waits for its turn.
#[test]
fn a_second_pdf_waits_while_pdfium_works_on_the_first() {
    let pdf = pdf_of(&[(800.0, 800.0, format!("{}0 0 m 790 600 l 0 600 l h f", body(54.0, 760.0)))], "");
    let region = FigureRegion { pdf_page: 1, bbox: BoundingBox { left: 0.0, bottom: 0.0, right: 800.0, top: 600.0 }, quarter_turns: 0, column_share: 1.0 };
    let (drawing, is_drawing) = mpsc::channel();
    let first_is_done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let drawn = text_source().render_figures(&pdf, &[region], &mut || Ok(Deadline::never()), &Cancellation::default(), &mut |_, _| {
                drawing.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(300));
                first_is_done.store(true, Ordering::SeqCst);
                Ok(())
            });
            drawn.unwrap();
        });
        is_drawing.recv().unwrap();

        text_source().read_runs(&pdf, &Cancellation::default()).unwrap();

        assert!(first_is_done.load(Ordering::SeqCst), "the second PDF was read while the first was still being drawn");
    });
}
