//! The two promises of the cleaner on generated PDFs, read through PDFium: nothing moves, and figures stay at their place.

mod order_support;
mod pdf_support;
mod pdf_writer;

use std::collections::BTreeMap;

use lectrice_domain::cleaning::clean_content;
use lectrice_domain::{BlockKind, Cancellation, CleanedBlock, CleanedDocument, EncodedImage, PdfContent, PdfFigureSource, PdfTextSource, RemovalRule};
use order_support::{check, letters};
use pdf_support::text_source;
use pdf_writer::{HEIGHT, PageDrawing, PdfWriter, WIDTH, prose};

const SIZE: f32 = 10.0;
const LEFT: f32 = 54.0;
const RIGHT_COLUMN: f32 = 318.0;
const COLUMN_CHARS: usize = 44;
const PAGE_CHARS: usize = 92;

fn read(pdf: &[u8]) -> (PdfContent, CleanedDocument) {
    let content = text_source().read_runs(pdf, &Cancellation::default()).unwrap();
    let cleaned = clean_content(&content);
    (content, cleaned)
}

fn clean(pdf: &[u8]) -> CleanedDocument {
    read(pdf).1
}

fn shown(block: &CleanedBlock) -> String {
    block.spans.iter().map(|span| span.text.as_str()).collect()
}

/// Each page's blocks must be exactly `pages`' texts, in that order, with nothing missing or doubled.
fn assert_order(cleaned: &CleanedDocument, pages: &[&[&[String]]]) {
    let reference: BTreeMap<u32, Vec<char>> = pages.iter().zip(1..).map(|(texts, page)| (page, letters(&texts.concat().join(" ")))).collect();
    let findings = check(cleaned, &reference);
    assert!(findings.compared > 0 && findings.is_clean(), "{findings:?}");
}

fn kinds(cleaned: &CleanedDocument) -> Vec<BlockKind> {
    cleaned.blocks.iter().map(|block| block.kind).collect()
}

fn render(pdf: &[u8], cleaned: &CleanedDocument) -> Vec<Option<EncodedImage>> {
    let regions: Vec<_> = cleaned.blocks.iter().filter_map(|block| block.figure).collect();
    let mut images = vec![None; regions.len()];
    let mut store = |index: usize, image: EncodedImage| {
        images[index] = Some(image);
        Ok(())
    };
    text_source().render_figures(pdf, &regions, &mut || Ok(lectrice_domain::Deadline::never()), &Cancellation::default(), &mut store).unwrap();
    images
}

// ---- order ----

/// Two columns under a full-width title, with `draw` choosing the drawing order of their lines.
fn two_columns(draw: impl Fn(&mut PageDrawing, &[String], &[String])) -> CleanedDocument {
    let (title, left, right) = (vec!["A Title Over Both Of The Columns Of This Page".to_string()], prose(1, 20, COLUMN_CHARS), prose(2, 20, COLUMN_CHARS));
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.text(120.0, 680.0, 16.0, &title[0]);
        draw(page, &left, &right);
    });
    let cleaned = clean(&pdf.finish());
    assert_order(&cleaned, &[&[&title, &left, &right]]);
    cleaned
}

fn row(index: usize) -> f32 {
    640.0 - index as f32 * 12.0
}

#[test]
fn columns_drawn_one_after_the_other() {
    two_columns(|page, left, right| {
        page.lines(LEFT, row(0), SIZE, left).lines(RIGHT_COLUMN, row(0), SIZE, right);
    });
}

#[test]
fn columns_drawn_right_side_first() {
    two_columns(|page, left, right| {
        page.lines(RIGHT_COLUMN, row(0), SIZE, right).lines(LEFT, row(0), SIZE, left);
    });
}

#[test]
fn columns_drawn_row_by_row() {
    two_columns(|page, left, right| {
        for index in 0..left.len() {
            page.text(LEFT, row(index), SIZE, &left[index]).text(RIGHT_COLUMN, row(index), SIZE, &right[index]);
        }
    });
}

#[test]
fn columns_drawn_from_the_bottom_up() {
    two_columns(|page, left, right| {
        for index in (0..left.len()).rev() {
            page.text(RIGHT_COLUMN, row(index), SIZE, &right[index]).text(LEFT, row(index), SIZE, &left[index]);
        }
    });
}

#[test]
fn a_paragraph_goes_on_in_the_next_column() {
    let text = prose(3, 40, COLUMN_CHARS);
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, row(0), SIZE, &text[..20]).lines(RIGHT_COLUMN, row(0), SIZE, &text[20..]);
    });
    let cleaned = clean(&pdf.finish());
    assert_order(&cleaned, &[&[&text]]);
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph]);
}

#[test]
fn full_width_text_between_columns() {
    let parts: Vec<Vec<String>> = (10..14).map(|seed| prose(seed, 8, COLUMN_CHARS)).collect();
    let across = prose(14, 4, PAGE_CHARS);
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 500.0, SIZE, &across);
        page.lines(LEFT, 620.0, SIZE, &parts[0]).lines(LEFT, 430.0, SIZE, &parts[2]);
        page.lines(RIGHT_COLUMN, 620.0, SIZE, &parts[1]).lines(RIGHT_COLUMN, 430.0, SIZE, &parts[3]);
    });
    assert_order(&clean(&pdf.finish()), &[&[&parts[0], &parts[1], &across, &parts[2], &parts[3]]]);
}

#[test]
fn a_side_note_stays_where_the_pdf_puts_it() {
    let (body, note) = (prose(20, 24, 60), prose(21, 8, 22));
    for note_first in [false, true] {
        let mut pdf = PdfWriter::default();
        pdf.page(|page| {
            if note_first {
                page.lines(430.0, 640.0, 9.0, &note);
            }
            page.lines(LEFT, 640.0, SIZE, &body);
            if !note_first {
                page.lines(430.0, 640.0, 9.0, &note);
            }
        });
        let expected: [&[String]; 2] = if note_first { [&note, &body] } else { [&body, &note] };
        assert_order(&clean(&pdf.finish()), &[&expected]);
    }
}

#[test]
fn footnotes_under_a_column_are_kept_out_of_the_text() {
    let text = prose(30, 40, COLUMN_CHARS);
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, row(0), SIZE, &text[..20]);
        // Numbered notes need their mark in the text; a sign needs none.
        page.text(LEFT, 100.0, 7.5, "* A short remark about the old lantern.");
        page.lines(RIGHT_COLUMN, row(0), SIZE, &text[20..]);
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Footnote]);
    assert_eq!(letters(&shown(&cleaned.blocks[0])), letters(&text.join(" ")));
}

#[test]
fn turned_pages_read_like_upright_ones() {
    let (first, second) = (prose(40, 6, PAGE_CHARS), prose(41, 6, PAGE_CHARS));
    let page_turned = |rotate: u16| {
        let mut pdf = PdfWriter::default();
        pdf.page(|page| {
            page.lines(LEFT, 640.0, SIZE, &first).lines(LEFT, 540.0, SIZE, &second).stored_turned(rotate);
        });
        read(&pdf.finish())
    };
    let (_, upright) = page_turned(0);
    assert_order(&upright, &[&[&first, &second]]);
    for rotate in [90, 180, 270] {
        let (content, turned) = page_turned(rotate);
        assert_eq!((content.pages[0].width, content.pages[0].height), (WIDTH, HEIGHT), "{rotate}");
        assert_eq!(turned.blocks, upright.blocks, "{rotate}");
    }
}

/// Some programs write a type of negative size, which is half a turn, and turn it back with the text matrix. It looks like any other
/// text; its letters were taken for a stamp on a page set upside down, and lost.
#[test]
fn text_in_a_type_of_negative_size_is_read_as_it_looks() {
    let (plain, negative) = (prose(45, 6, PAGE_CHARS), prose(46, 6, PAGE_CHARS));
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 640.0, SIZE, &plain).text(LEFT, 500.0, SIZE, "Lamp");
        page.turned_text(180.0, LEFT, 470.0, -SIZE, "Lantern");
        for (row, line) in negative.iter().enumerate() {
            page.turned_text(180.0, LEFT, 440.0 - row as f32 * SIZE * 1.2, -SIZE, line);
        }
    });
    pdf.page(|page| {
        page.turned_text(180.0, LEFT, 640.0, -SIZE, "A page with nothing else is not upside down.");
    });
    let (content, cleaned) = read(&pdf.finish());
    assert!(content.runs.iter().all(|run| !run.slanted && (run.font_size - SIZE).abs() < 0.01), "{:?}", content.runs);
    assert_eq!(content.pages[1].quarter_turns, 0);
    let one = |text: &str| vec![text.to_string()];
    let pages: [&[&[String]]; 2] = [&[&plain, &one("Lamp"), &one("Lantern"), &negative], &[&one("A page with nothing else is not upside down.")]];
    assert_order(&cleaned, &pages);
    assert_eq!(cleaned.removed, []);
}

#[test]
fn words_drawn_in_a_scattered_order() {
    let lines = prose(50, 6, 60);
    let mut words: Vec<(f32, f32, String)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let mut x = LEFT;
        for word in line.split(' ') {
            words.push((x, 640.0 - index as f32 * 12.0, word.to_string()));
            x += (word.len() as f32 + 0.8) * 5.2;
        }
    }
    // Every seventh word from the front, then the next start: far from reading order, and always the same.
    let scattered = (0..7).flat_map(|start| words.iter().skip(start).step_by(7));
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        for (x, y, word) in scattered {
            page.text(*x, *y, SIZE, word);
        }
    });
    assert_order(&clean(&pdf.finish()), &[&[&lines]]);
}

#[test]
fn watermarks_and_stamps_in_the_margin_go() {
    let texts: Vec<Vec<String>> = (60..63).map(|seed| prose(seed, 20, PAGE_CHARS)).collect();
    let mut pdf = PdfWriter::default();
    for (index, text) in texts.iter().enumerate() {
        pdf.page(|page| {
            page.turned_text(45.0, 150.0, 300.0, 90.0, "SAMPLE");
            if index == 0 {
                page.turned_text(90.0, 30.0, 200.0, 12.0, "lamp archive, shelf nine");
            }
            page.lines(LEFT, 640.0, SIZE, text);
        });
    }
    let cleaned = clean(&pdf.finish());
    let watermarks = cleaned.removed.iter().filter(|line| line.rule == RemovalRule::Watermark).count();
    assert_eq!(watermarks, 3);
    assert_eq!(cleaned.removed.iter().filter(|line| line.rule == RemovalRule::MarginText).count(), 1);
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph; 3]);
}

// ---- figures ----

#[test]
fn a_picture_stands_between_the_paragraphs_with_its_caption() {
    let (above, below) = (prose(70, 5, PAGE_CHARS), prose(71, 5, PAGE_CHARS));
    let mut pdf = PdfWriter::default();
    let photo = pdf.image(40, 30, 0x80);
    // The picture is drawn last, as many programs do.
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &above).text(200.0, 420.0, 9.0, "Figure 1. The lantern by the river.").lines(LEFT, 380.0, SIZE, &below);
        page.image(photo, 180.0, 440.0, 240.0, 180.0);
    });
    let pdf = pdf.finish();
    let cleaned = clean(&pdf);
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Caption, BlockKind::Paragraph]);
    let images = render(&pdf, &cleaned);
    let image = images[0].as_ref().unwrap();
    assert_eq!((image.width, image.height), (720, 540));
    assert!(image.bytes.starts_with(b"\x89PNG") || image.bytes.starts_with(&[0xFF, 0xD8]));
}

#[test]
fn a_drawn_diagram_is_one_picture_and_its_labels_are_not_text() {
    let (above, below) = (prose(72, 5, PAGE_CHARS), prose(73, 5, PAGE_CHARS));
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &above);
        for (index, label) in ["Keeper", "Lantern", "Harbor"].into_iter().enumerate() {
            let x = 90.0 + index as f32 * 150.0;
            page.box_outline(x, 540.0, 100.0, 40.0).text(x + 30.0, 556.0, 8.0, label);
        }
        page.line((190.0, 560.0), (240.0, 560.0)).line((340.0, 560.0), (390.0, 560.0));
        page.text(200.0, 515.0, 9.0, "Figure 2. Who carries the light.").lines(LEFT, 480.0, SIZE, &below);
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Caption, BlockKind::Paragraph]);
    let inside = cleaned.removed.iter().filter(|line| line.rule == RemovalRule::InsideFigure).count();
    assert!(inside >= 1, "{:?}", cleaned.removed);
    assert_eq!(cleaned.removed.len(), inside);
}

#[test]
fn a_float_does_not_cut_the_paragraph_around_it() {
    let text = prose(74, 12, PAGE_CHARS);
    let mut pdf = PdfWriter::default();
    let photo = pdf.image(40, 30, 0x20);
    pdf.page(|page| {
        page.lines(LEFT, 140.0, SIZE, &text[..5]);
    });
    pdf.page(|page| {
        page.image(photo, 180.0, 500.0, 240.0, 180.0).text(200.0, 480.0, 9.0, "Figure 3. A float at the top of a page.");
        page.lines(LEFT, 440.0, SIZE, &text[5..]);
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Caption]);
    assert_eq!(letters(&shown(&cleaned.blocks[0])), letters(&text.join(" ")));
}

#[test]
fn a_page_that_is_only_a_picture_is_shown() {
    let (before, after) = (prose(75, 5, PAGE_CHARS), prose(76, 5, PAGE_CHARS));
    let mut pdf = PdfWriter::default();
    let photo = pdf.image(60, 80, 0x60);
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &before);
    });
    pdf.page(|page| {
        page.image(photo, 0.0, 0.0, WIDTH, HEIGHT);
    });
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &after);
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph]);
    assert_eq!(cleaned.blocks[1].page_index, 2);
}

#[test]
fn a_logo_on_every_page_is_decoration() {
    let mut pdf = PdfWriter::default();
    let logo = pdf.image(20, 20, 0x10);
    for seed in 80..84 {
        pdf.page(|page| {
            page.image(logo, 500.0, 720.0, 50.0, 50.0).lines(LEFT, 640.0, SIZE, &prose(seed, 8, PAGE_CHARS));
        });
    }
    assert!(clean(&pdf.finish()).blocks.iter().all(|block| block.figure.is_none()));
}

#[test]
fn figures_on_turned_pages_come_out_upright() {
    let image_of = |rotate: u16| {
        let mut pdf = PdfWriter::default();
        let photo = pdf.image(40, 30, 0x80);
        pdf.page(|page| {
            page.lines(LEFT, 700.0, SIZE, &prose(90, 5, PAGE_CHARS)).image(photo, 180.0, 300.0, 240.0, 180.0).stored_turned(rotate);
        });
        let pdf = pdf.finish();
        let cleaned = clean(&pdf);
        render(&pdf, &cleaned).remove(0).unwrap()
    };
    for rotate in [0, 90, 180, 270] {
        let image = image_of(rotate);
        assert_eq!((image.width, image.height), (720, 540), "{rotate}");
    }
}

#[test]
fn a_hostile_image_costs_only_itself() {
    let text = prose(91, 5, PAGE_CHARS);
    let mut pdf = PdfWriter::default();
    let huge = pdf.raw_image(1_000_000, 1_000_000, "00ff00");
    let photo = pdf.image(40, 30, 0x80);
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &text).image(huge, 60.0, 400.0, 200.0, 150.0).image(photo, 60.0, 100.0, 200.0, 150.0);
    });
    let pdf = pdf.finish();
    let cleaned = clean(&pdf);
    let images = render(&pdf, &cleaned);
    assert!(images.iter().flatten().all(|image| image.width <= 2400 && image.height <= 2400));
    assert!(images.last().unwrap().is_some(), "the good picture is still there");
    assert_eq!(cleaned.blocks[0].kind, BlockKind::Paragraph);
}

// ---- faults once seen in real books, with invented text ----

#[test]
fn a_centered_picture_stays_above_the_short_line_under_it() {
    let (above, below) = (prose(100, 3, PAGE_CHARS), prose(101, 4, PAGE_CHARS));
    let mut pdf = PdfWriter::default();
    let photo = pdf.image(40, 30, 0x80);
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &above).image(photo, 220.0, 440.0, 170.0, 200.0);
        page.text(LEFT, 420.0, SIZE, "What is in it?").lines(LEFT, 396.0, SIZE, &below);
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph, BlockKind::Paragraph]);
    assert_eq!(shown(&cleaned.blocks[2]), "What is in it?");
}

#[test]
fn icons_beside_their_texts_come_before_them() {
    let mut pdf = PdfWriter::default();
    let icons = [pdf.image(30, 30, 0x20), pdf.image(30, 30, 0xA0)];
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(102, 4, PAGE_CHARS));
        for (icon, (bottom, text)) in
            icons.into_iter().zip([(560.0, "This icon stands for a tip about the lamp."), (480.0, "This icon warns of the deep river.")])
        {
            page.image(icon, 70.0, bottom, 46.0, 46.0).text(140.0, bottom + 20.0, SIZE, text);
        }
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph]);
}

#[test]
fn the_frame_of_a_note_doesnt_pull_text_into_the_picture() {
    let (text, note) = (prose(103, 5, PAGE_CHARS), prose(104, 3, 70));
    let mut pdf = PdfWriter::default();
    let photo = pdf.image(40, 30, 0x80);
    pdf.page(|page| {
        page.image(photo, 150.0, 560.0, 260.0, 160.0).lines(LEFT, 520.0, SIZE, &text).lines(90.0, 420.0, SIZE, &note);
        page.box_outline(80.0, 390.0, 440.0, 3000.0);
    });
    let pdf = pdf.finish();
    let cleaned = clean(&pdf);
    assert_eq!(cleaned.blocks[0].kind, BlockKind::Figure);
    assert_eq!(cleaned.blocks[0].figure.unwrap().bbox.bottom.round(), 560.0);
    assert_order(&cleaned, &[&[&text, &note]]);
}

#[test]
fn a_drawn_table_is_read_by_its_cells() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(105, 4, PAGE_CHARS));
        for (column, width) in [(60.0, 100.0), (160.0, 120.0), (280.0, 200.0)] {
            for (bottom, height) in [(580.0, 20.0), (540.0, 40.0), (500.0, 40.0)] {
                page.box_outline(column, bottom, width, height);
            }
        }
        page.text(95.0, 587.0, SIZE, "Kind").text(205.0, 587.0, SIZE, "Lamp").text(330.0, 587.0, SIZE, "What it is for");
        page.text(64.0, 566.0, SIZE, "Harbor").text(164.0, 566.0, SIZE, "Copper").text(284.0, 566.0, SIZE, "shows the way in at").text(
            284.0,
            552.0,
            SIZE,
            "night and in fog",
        );
        page.text(164.0, 526.0, SIZE, "Silver").text(284.0, 526.0, SIZE, "only for feasts");
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Table]);
    let rows = "Kind | Lamp | What it is for\nHarbor | Copper | shows the way in at night and in fog\n | Silver | only for feasts";
    assert_eq!(shown(&cleaned.blocks[1]), rows);
}

/// The columns are so narrow that PDFium gives most rows as one text (`Lamps 2 22`): 7 to 9 points between the cells, in type of 10.
const NARROW_ROWS: [(&str, &str); 4] = [("Item", "Count"), ("Lamps 2", "22"), ("Ropes 2", "14"), ("Sails 2", "31")];

fn narrow_table(borders: impl Fn(&mut PageDrawing, f32)) -> CleanedDocument {
    let paragraphs = [prose(31, 4, PAGE_CHARS), prose(32, 4, PAGE_CHARS)];
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &paragraphs[0]);
        for (row, (name, count)) in NARROW_ROWS.iter().enumerate() {
            let baseline = 620.0 - row as f32 * 18.0;
            page.text(60.0, baseline, SIZE, name).text(106.0, baseline, SIZE, count);
            borders(page, baseline - 6.0);
        }
        page.lines(LEFT, 520.0, SIZE, &paragraphs[1]);
    });
    clean(&pdf.finish())
}

#[test]
fn a_drawn_table_with_narrow_columns_is_read_by_its_cells() {
    let around_the_cells = narrow_table(|page, bottom| _ = page.box_outline(56.0, bottom, 46.0, 18.0).box_outline(102.0, bottom, 40.0, 18.0));
    let under_the_cells = narrow_table(|page, bottom| _ = page.line((56.0, bottom), (102.0, bottom)).line((102.0, bottom), (142.0, bottom)));
    for cleaned in [around_the_cells, under_the_cells] {
        assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Table, BlockKind::Paragraph]);
        assert_eq!(shown(&cleaned.blocks[1]), "Item | Count\nLamps 2 | 22\nRopes 2 | 14\nSails 2 | 31");
    }
}

/// The edges of the box behind some words stand in the spaces beside them.
#[test]
fn a_shade_behind_some_words_of_a_line_makes_no_cells() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(33, 3, PAGE_CHARS));
        for (row, left) in [82.0, 140.0, 111.0].into_iter().enumerate() {
            page.box_outline(left, 698.0 - row as f32 * SIZE * 1.2, 60.0, 11.0);
        }
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph]);
    assert_eq!(shown(&cleaned.blocks[0]), prose(33, 3, PAGE_CHARS).join(" "));
}

#[test]
fn a_power_and_an_index_drawn_apart_stay_with_their_number() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(106, 6, PAGE_CHARS));
        // The line's own text leaves a gap after the 2 and after the b.
        page.spaced_text(LEFT, 600.0, SIZE, &[("A lamp counts up to 2", 8.0), (" and the box b", 5.0), (" holds it.", 0.0)]);
        page.text(151.1, 604.0, 6.5, "32").text(222.8, 598.0, 6.5, "0");
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(cleaned.blocks.len(), 2, "{:?}", cleaned.blocks);
    assert_eq!(shown(&cleaned.blocks[1]), "A lamp counts up to 2\u{b3}\u{b2} and the box b\u{2080} holds it.");
}

#[test]
fn double_letters_drawn_one_by_one_are_both_read() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(107, 4, PAGE_CHARS));
        for (letter, x) in [("s", 54.0), ("t", 64.0), ("u", 69.5), ("f", 80.5), ("f", 84.9), ("e", 90.0), ("d", 101.0)] {
            page.text(x, 600.0, 20.0, letter);
        }
    });
    let text: String = clean(&pdf.finish()).blocks.iter().map(shown).collect();
    assert!(text.ends_with("stuffed"), "{text}");
}

#[test]
fn a_citation_at_the_start_of_a_line_doesnt_cut_a_list_item() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(109, 6, PAGE_CHARS));
        page.text(LEFT, 600.0, SIZE, "1. Copper can slowly turn green without anybody in the harbor");
        page.text(68.0, 588.0, SIZE, "[17]. If it has been green for a while, the lamp still burns.");
    });
    assert_eq!(kinds(&clean(&pdf.finish())), [BlockKind::Paragraph, BlockKind::ListItem]);
}

#[test]
fn an_item_with_a_drawn_bullet_goes_on_with_a_capital_letter() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(110, 6, PAGE_CHARS));
        for (top, first, second) in [
            (600.0, "The harbor and everything in it has belonged for many years to the old keeper and to his sister", "Ada, who lights it."),
            (570.0, "The mill burns no lamp at all", "[17]. It never did."),
        ] {
            page.box_outline(60.0, top + 2.0, 3.5, 3.5).text(72.0, top, SIZE, first).text(72.0, top - 12.0, SIZE, second);
        }
    });
    assert_eq!(kinds(&clean(&pdf.finish())), [BlockKind::Paragraph, BlockKind::ListItem, BlockKind::ListItem]);
}

#[test]
fn notes_at_the_end_of_a_chapter_are_not_spoken() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 700.0, SIZE, &prose(108, 6, PAGE_CHARS));
        for (number, (baseline, text)) in (1..).zip([(560.0, "The lamp came from the old mill."), (530.0, "Nobody knows who built the bridge.")]) {
            page.text(LEFT, baseline + 4.0, 6.0, &format!("{number}")).text(58.0, baseline, SIZE, text);
        }
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Footnote, BlockKind::Footnote]);
    assert!(cleaned.blocks[1..].iter().all(|block| !block.kind.is_spoken_by_default()));
}

// ---- a study guide as a word processor exports it ----

/// A word processor draws the page's text first and the labels of its drawings last, sets bullets in tiny type and rules cell by cell.
fn study_guide() -> Vec<u8> {
    let mut pdf = PdfWriter::default();
    let opening = pdf.image(40, 60, 0x40);
    let device = pdf.image(30, 30, 0x90);
    let header = |page: &mut PageDrawing, text: &str, number: &str| {
        page.text(LEFT, 750.0, 8.0, number).text(90.0, 750.0, 8.0, text);
    };
    for (chapter, (title, number)) in [("The Mill", 4), ("The River", 8)].into_iter().enumerate() {
        let seed = 200 + chapter * 10;
        // The chapter's title is a picture; no text says where the chapter starts.
        pdf.page(|page| {
            page.image(opening, 0.0, 0.0, WIDTH, HEIGHT);
        });
        pdf.page(|page| {
            header(page, &format!("Chapter {} \\225 {title}", chapter + 1), &number.to_string());
            page.lines(LEFT, 700.0, SIZE, &prose(seed, 4, PAGE_CHARS));
            page.text(LEFT, 620.0, 8.0, "FIGURE 1.1 Who talks to whom");
            page.lines(LEFT, 440.0, SIZE, &prose(seed + 1, 3, PAGE_CHARS));
            page.text(LEFT, 380.0, 16.0, "What the keeper hears");
            page.lines(LEFT, 350.0, SIZE, &prose(seed + 2, 3, PAGE_CHARS));
            for (row, item) in ["Copper lamps", "Silver bells"].into_iter().enumerate() {
                let y = 300.0 - row as f32 * 16.0;
                page.text(60.0, y, 4.0, "\\225").text(84.0, y, SIZE, item);
            }
            for (x, label) in [(120.0, "Keeper"), (320.0, "Miller")] {
                page.image(device, x, 540.0, 40.0, 40.0).label(x + 4.0, 526.0, 7.5, label);
            }
            page.line((164.0, 560.0), (316.0, 560.0)).label(210.0, 566.0, 7.5, "asks for light").label(210.0, 548.0, 7.5, "sends a boat");
        });
        pdf.page(|page| {
            header(page, "What the keeper hears", &(number + 1).to_string());
            page.lines(LEFT, 700.0, SIZE, &prose(seed + 3, 4, PAGE_CHARS));
            for (index, line) in ["1. Which lamp burns at the river when nobody is there to light it, and who pays for the oil of that lamp in the", "evening?"]
                .into_iter()
                .enumerate()
            {
                page.text([54.0, 68.0][index], 620.0 - index as f32 * 12.0, 9.4, line);
            }
            for (row, option) in ["A. The copper one", "B. The silver one", "C. None"].into_iter().enumerate() {
                page.text(80.0, 590.0 - row as f32 * 14.0, 9.4, option);
            }
            page.text(LEFT, 520.0, 8.0, "TABLE 1.1 Signs of the keeper");
            for y in [510.0, 490.0, 400.0] {
                page.line((LEFT, y), (130.0, y)).line((130.0, y), (400.0, y));
            }
            // Cells sit a little lower than the name of their row, and the first column is drawn before the second.
            for (row, sign) in ["Sign", "One bell", "Two bells"].into_iter().enumerate() {
                page.text(58.0, [497.0, 478.0, 440.0][row], 8.0, sign);
            }
            for (y, cell) in [(497.0, "Meaning"), (475.0, "A boat is near and waits"), (465.0, "for the light"), (437.0, "The river is too high")] {
                page.text(140.0, y, 8.0, cell);
            }
            page.lines(LEFT, 370.0, SIZE, &prose(seed + 4, 4, PAGE_CHARS));
        });
        pdf.page(|page| {
            header(page, &format!("Chapter {} \\225 {title}", chapter + 1), &(number + 2).to_string());
            page.lines(LEFT, 700.0, SIZE, &prose(seed + 5, 6, PAGE_CHARS));
        });
    }
    pdf.finish()
}

#[test]
fn a_study_guide_from_a_word_processor_is_read_in_the_order_of_its_pages() {
    use BlockKind::{Caption, Figure, Heading, ListItem, Paragraph, Table};
    let (_, cleaned) = read(&study_guide());
    let of_page = |page: u32| cleaned.blocks.iter().filter(move |block| block.page_index == page).collect::<Vec<_>>();
    let kinds_of = |page: u32| of_page(page).iter().map(|block| block.kind).collect::<Vec<_>>();
    for chapter in [0, 4] {
        assert_eq!(kinds_of(chapter + 1), [Figure]);
        let first = [Paragraph, Caption, Figure, Paragraph, Heading, Paragraph, ListItem, ListItem];
        assert_eq!(kinds_of(chapter + 2), first, "the labels of the drawing are in the drawing");
        assert_eq!(kinds_of(chapter + 3), [Paragraph, ListItem, ListItem, ListItem, ListItem, Caption, Table, Paragraph]);
        let third = of_page(chapter + 3);
        assert_eq!(shown(third[1]), "1. Which lamp burns at the river when nobody is there to light it, and who pays for the oil of that lamp in the evening?");
        assert_eq!(shown(third[6]), "Sign | Meaning\nOne bell | A boat is near and waits for the light\nTwo bells | The river is too high");
        assert_eq!(shown(of_page(chapter + 2)[6]), "Copper lamps");
    }
    let chapters: Vec<(&str, Option<u32>)> = cleaned.chapters.iter().map(|item| (item.title.as_str(), item.pdf_page)).collect();
    assert_eq!(chapters, [("Chapter 1: The Mill", Some(1)), ("Chapter 2: The River", Some(5))]);
    assert!(cleaned.removed.iter().all(|line| matches!(line.rule, RemovalRule::InsideFigure | RemovalRule::RunningHeaderOrFooter | RemovalRule::PageNumber)));
}

#[test]
fn a_paragraph_goes_on_over_a_page_whose_other_lines_are_indented() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.lines(LEFT, 400.0, SIZE, &prose(210, 6, PAGE_CHARS)).text(
            LEFT,
            120.0,
            SIZE,
            "The keeper of the old lamp by the river and his sister from the mill across the water then",
        );
    });
    pdf.page(|page| {
        page.text(LEFT, 700.0, SIZE, "walked home.").lines(90.0, 660.0, SIZE, &prose(211, 8, 80));
    });
    let texts: Vec<String> = clean(&pdf.finish()).blocks.iter().map(shown).collect();
    assert!(texts[1].ends_with("the water then walked home."), "{texts:?}");
}

#[test]
fn text_boxes_drawn_from_the_right_are_read_from_the_left() {
    let (one, two) = (prose(220, 3, 30), prose(221, 3, 30));
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.text(LEFT, 700.0, 20.0, "Two boxes").lines(330.0, 640.0, SIZE, &two).lines(LEFT, 640.0, SIZE, &one);
    });
    assert_order(&clean(&pdf.finish()), &[&[&["Two boxes".to_string()], &one, &two]]);
}

#[test]
fn a_picture_at_the_top_of_the_right_column_waits_for_the_left_one_also_under_a_title() {
    let (left, right) = (prose(230, 20, COLUMN_CHARS), prose(231, 8, COLUMN_CHARS));
    let mut pdf = PdfWriter::default();
    let photo = pdf.image(40, 30, 0x70);
    pdf.page(|page| {
        page.text(120.0, 690.0, 16.0, "A Title Over Both Of The Columns Of This Page").lines(LEFT, row(0), SIZE, &left);
        page.image(photo, RIGHT_COLUMN, 500.0, 220.0, 145.0).text(RIGHT_COLUMN, 486.0, 8.0, "Figure 1. The lantern.").lines(RIGHT_COLUMN, 460.0, SIZE, &right);
    });
    assert_eq!(kinds(&clean(&pdf.finish())), [BlockKind::Heading, BlockKind::Paragraph, BlockKind::Figure, BlockKind::Caption, BlockKind::Paragraph]);
}

#[test]
fn a_footnote_follows_its_paragraph_and_its_mark_stays_unspoken() {
    let mut pdf = PdfWriter::default();
    pdf.page(|page| {
        page.spaced_text(LEFT, 700.0, SIZE, &[("The lamp was lit every evening", 5.0), (" by the keeper.", 0.0)]).text(191.9, 704.0, 6.5, "1");
        page.lines(LEFT, 660.0, SIZE, &prose(240, 12, PAGE_CHARS)).text(LEFT, 90.0, 7.5, "1 It burned oil until the mill closed.");
    });
    let cleaned = clean(&pdf.finish());
    assert_eq!(kinds(&cleaned), [BlockKind::Paragraph, BlockKind::Footnote, BlockKind::Paragraph]);
    assert!(shown(&cleaned.blocks[0]).contains("evening\u{b9}"), "{:?}", shown(&cleaned.blocks[0]));
    assert_eq!(shown(&cleaned.blocks[1]), "\u{b9} It burned oil until the mill closed.");
    let spoken: String = cleaned.blocks[1].spans.iter().filter(|span| span.spoken).map(|span| span.text.as_str()).collect();
    assert_eq!(spoken, "It burned oil until the mill closed.");
}
