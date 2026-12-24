//! Import limits: a PDF past the page, character or time budget fails with `PdfTooComplex`
//! instead of holding the import thread or the memory.

mod pdf_support;

use std::fmt::Write as _;
use std::time::Duration;

use lectrice_domain::{Cancellation, ErrorName, PdfTextSource};
use lectrice_infra::PdfLimits;
use pdf_support::text_source;

const FIRST_PAGE_OBJECT: usize = 3;

/// `pages` pages that share one content stream showing `line`.
fn pdf_with_pages(pages: usize, line: &str) -> Vec<u8> {
    pdf_of_pages(pages, line, false)
}

/// With `tagged`, a tag tree with one paragraph on each page.
fn pdf_of_pages(pages: usize, line: &str, tagged: bool) -> Vec<u8> {
    let contents_id = FIRST_PAGE_OBJECT + pages;
    let font_id = contents_id + 1;
    let tree_id = font_id + 1;
    let kids: String = (0..pages).map(|page| format!("{} 0 R ", FIRST_PAGE_OBJECT + page)).collect();
    let catalog = if tagged {
        format!("<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot {tree_id} 0 R >>")
    } else {
        "<< /Type /Catalog /Pages 2 0 R >>".to_string()
    };
    let mut objects = vec![catalog, format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>")];
    for page in 0..pages {
        let parents = if tagged { format!("/StructParents {page} ") } else { String::new() };
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R {parents}/MediaBox [0 0 612 792] /Contents {contents_id} 0 R /Resources << /Font << /F1 {font_id} 0 R >> >> >>"
        ));
    }
    let stream = format!("/P << /MCID 0 >> BDC BT /F1 12 Tf 72 720 Td ({line}) Tj ET EMC");
    objects.push(format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());
    if tagged {
        // As a word processor writes them: one element for the whole document holds every paragraph.
        let (whole, first_paragraph) = (tree_id + 1, tree_id + 2);
        let paragraphs: String = (0..pages).map(|page| format!("{} 0 R ", first_paragraph + page)).collect();
        let parent_tree: String = (0..pages).map(|page| format!("{page} [{} 0 R] ", first_paragraph + page)).collect();
        objects.push(format!("<< /Type /StructTreeRoot /K {whole} 0 R /ParentTree << /Nums [{parent_tree}] >> >>"));
        objects.push(format!("<< /Type /StructElem /S /Document /P {tree_id} 0 R /K [{paragraphs}] >>"));
        for page in 0..pages {
            objects.push(format!("<< /Type /StructElem /S /P /P {whole} 0 R /Pg {} 0 R /K 0 >>", FIRST_PAGE_OBJECT + page));
        }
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

fn limits(max_pages: usize, max_chars: usize, max_duration: Duration) -> PdfLimits {
    PdfLimits { max_pages, max_chars, max_duration, ..PdfLimits::DEFAULT }
}

const NO_HURRY: Duration = Duration::from_secs(60);

/// A read in the app's own process stops at the next page, too.
#[test]
fn a_cancelled_read_ends() {
    let cancellation = Cancellation::default();
    cancellation.cancel();
    let error = text_source().read_runs(&pdf_with_pages(3, "Hello"), &cancellation).unwrap_err();
    assert_eq!(error.primary(), ErrorName::RequestCancelled);
}

#[test]
fn a_pdf_within_the_limits_is_read() {
    let content = text_source().read_runs_within(&pdf_with_pages(3, "Hello"), &limits(3, 15, NO_HURRY), &Cancellation::default()).unwrap();
    assert_eq!(content.pages.len(), 3);
    assert_eq!(text_source().read_runs(&pdf_with_pages(3, "Hello"), &Cancellation::default()).unwrap().pages.len(), 3, "the default limits allow a normal PDF");
}

#[test]
fn too_many_pages_is_refused_before_any_page_is_read() {
    let error = text_source().read_runs_within(&pdf_with_pages(4, "Hello"), &limits(3, usize::MAX, NO_HURRY), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfTooComplex);
    assert!(error.detail().unwrap().contains("4 pages"), "{error}");
}

#[test]
fn too_many_characters_is_refused() {
    let error = text_source().read_runs_within(&pdf_with_pages(3, "Hello"), &limits(10, 14, NO_HURRY), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfTooComplex);
    let one_big_page = pdf_with_pages(1, &"word ".repeat(400));
    let error = text_source().read_runs_within(&one_big_page, &limits(10, 1000, NO_HURRY), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfTooComplex);
}

/// A text can be one letter, so the characters alone say little about what it costs to clean them.
#[test]
fn too_many_texts_on_a_page_or_in_a_document_are_refused() {
    // Each word is a text of its own, for the gap after it.
    let words = pdf_with_pages(3, ") Tj 99 0 Td (Hello) Tj 99 0 Td (Hello");
    let texts = |max_page_texts, max_texts| {
        let limits = PdfLimits { max_page_texts, max_texts, ..PdfLimits::DEFAULT };
        text_source().read_runs_within(&words, &limits, &Cancellation::default())
    };
    assert_eq!(texts(2, 6).unwrap().runs.len(), 6);
    for (error, named) in [(texts(1, 6).unwrap_err(), "page 1 has 2 texts"), (texts(2, 5).unwrap_err(), "more than 5 texts")] {
        assert_eq!(error.primary(), ErrorName::PdfTooComplex);
        assert!(error.detail().unwrap().contains(named), "{error}");
    }
}

#[test]
fn a_read_past_its_time_budget_stops() {
    let error = text_source().read_runs_within(&pdf_with_pages(50, "Hello"), &limits(100, usize::MAX, Duration::ZERO), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfTooComplex);
    assert!(error.detail().unwrap().contains("longer than"), "{error}");
}

/// PDFium walks the whole tag tree whenever it opens a page that has tags, so their cost grew with pages times tags.
#[test]
fn the_tags_of_a_long_pdf_cost_no_time() {
    const PAGES: usize = 8000;
    let tagged = pdf_of_pages(PAGES, "Hello", true);
    let content = text_source().read_runs_within(&tagged, &limits(PAGES, usize::MAX, Duration::from_secs(3)), &Cancellation::default()).unwrap();
    assert_eq!(content.pages.len(), PAGES);
}

#[test]
fn the_error_is_operational_with_its_own_message() {
    let spec = ErrorName::PdfTooComplex.spec();
    assert_eq!((spec.code, spec.status, spec.operational), (1010, 422, true));
}
