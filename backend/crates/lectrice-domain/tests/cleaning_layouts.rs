//! Page layouts of books that were once read wrongly, set in invented text: each test places runs and shapes on a page the way
//! the PDF had them and looks at the cleaned blocks.

use lectrice_domain::{BlockKind, BoundingBox, CleanedDocument, GraphicKind};

mod layout_sheets;

use layout_sheets::{BODY, BODY_SIZE, COLUMN, GLYPH, LABEL, PITCH, PROSE, STORY, Sheets, blocks, texts_of};

/// A legend drawn as shaded cells under a picture, with the paragraph wrapped so close beside it that no white space is left.
#[test]
fn text_that_wraps_beside_a_legend_is_read_whole_and_the_legend_is_a_table() {
    let mut page = Sheets::new();
    let under = page.lines(72.0, 700.0, &PROSE);
    page.set(72.0, under - 12.0, 8.0, LABEL, "FIGURE 3.1 ");
    page.set(130.0, under - 12.0, 8.0, "Arial", "The harbour by boat owners");
    page.set(100.0, 604.0, 8.0, "ArialMT", "Quay Quay Pier Pier Dock Dock Slip Quay Pier");
    page.shape(GraphicKind::Image { fingerprint: 5 }, 90.0, 420.0, 430.0, 600.0);
    let names = [("North quay", "12 boats"), ("Old pier", "7 boats"), ("Fish dock", "31 boats"), ("Ferry slip", "2 boats")];
    page.shape(GraphicKind::Straight, 72.0, 360.0, 160.0, 412.0);
    page.shape(GraphicKind::Straight, 160.0, 360.0, 246.0, 412.0);
    for (row, (name, boats)) in names.iter().enumerate() {
        let baseline = 401.0 - row as f32 * 12.0;
        page.shape(GraphicKind::Straight, 72.0, baseline - 3.0, 158.0, baseline + 9.0);
        page.shape(GraphicKind::Straight, 160.0, baseline - 3.0, 244.0, baseline + 9.0);
        page.set(78.0, baseline, 8.0, LABEL, name);
        page.set(166.0, baseline, 8.0, LABEL, boats);
    }
    let beside =
        ["Now a boat that changes its place", "keeps its colour in this picture,", "and the keeper can tell at a glance", "who came home and who did not."];
    page.lines(246.5, 401.0, &beside);
    page.lines(72.0, 340.0, &PROSE);
    let cleaned = page.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Table), ["North quay | 12 boats\nOld pier | 7 boats\nFish dock | 31 boats\nFerry slip | 2 boats"]);
    assert!(blocks(&cleaned).iter().any(|(_, text)| text.starts_with(&beside.join(" "))), "{:#?}", blocks(&cleaned));
}

/// Notes in 9 points under a text in 10, their numbers not raised, over a page end that cuts a sentence.
#[test]
fn notes_hardly_smaller_than_the_text_are_footnotes_when_their_numbers_are_raised_on_the_page() {
    let mut pages = Sheets::new();
    pages.lines(72.0, 700.0, &PROSE);
    let end = pages.set(72.0, 640.0, BODY_SIZE, BODY, "The lamps came from the old mill.");
    pages.set(end + 0.5, 644.0, 6.0, BODY, "1");
    pages.set(end + 6.0, 640.0, BODY_SIZE, BODY, "The bell came later, and so did the boats");
    pages.set(72.0, 628.0, BODY_SIZE, BODY, "that the harbour is known for, which the keeper");
    for (row, text) in ["The mill burned down in the year after.", "Nobody knows who built it."].iter().enumerate() {
        pages.set(72.0, 80.0 - row as f32 * 11.0, 9.2, BODY, &(row + 1).to_string());
        pages.set(88.0, 80.0 - row as f32 * 11.0, 9.2, BODY, text);
    }
    pages.page();
    pages.lines(72.0, 700.0, &["counts from his window every evening of the year.", PROSE[0], PROSE[1], PROSE[2], PROSE[3]]);
    let cleaned = pages.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Footnote), ["¹ The mill burned down in the year after.", "² Nobody knows who built it."]);
    assert!(blocks(&cleaned).iter().any(|(_, text)| text.contains("which the keeper counts from his window")), "{:#?}", blocks(&cleaned));
}

#[test]
fn notes_as_large_as_the_text_are_footnotes_under_a_short_rule_only() {
    let page_with = |rule: bool| {
        let mut page = Sheets::new();
        page.lines(72.0, 700.0, &PROSE);
        let end = page.set(72.0, 640.0, BODY_SIZE, BODY, "The lamps came from the old mill.");
        page.set(end + 0.5, 644.0, 6.0, BODY, "1");
        if rule {
            page.rule(72.0, 170.0, 95.0);
        }
        page.set(72.0, 80.0, BODY_SIZE, BODY, "1. The mill burned down in the year after.");
        texts_of(&page.clean(), BlockKind::Footnote).len()
    };
    assert_eq!((page_with(true), page_with(false)), (1, 0));
}

/// The same without any lines or shades, and the legend at the right edge of the text.
#[test]
fn a_block_without_lines_that_the_text_wraps_around_is_read_whole() {
    let mut page = Sheets::new();
    page.lines(
        72.0,
        700.0,
        &["The keeper keeps a list of colours", "for the boats that tie up at each", "of the landings, so that he can", "tell from the window who has come."],
    );
    for (row, (name, boats)) in [("Quay", "12"), ("Pier", "7"), ("Dock", "31"), ("Slip", "2")].iter().enumerate() {
        page.set(270.0, 698.0 - row as f32 * 12.0, 8.0, "ArialMT", name);
        page.set(330.0, 698.0 - row as f32 * 12.0, 8.0, "ArialMT", boats);
    }
    page.lines(72.0, 652.0, &["It hangs beside the door, and nobody but the keeper has ever read it to the end.", PROSE[0], PROSE[1]]);
    let read = blocks(&page.clean());
    assert_eq!(read.iter().filter(|(_, text)| text.contains("Pier")).count(), 1, "{read:#?}");
    assert!(read.iter().any(|(_, text)| text.starts_with("The keeper keeps a list of colours for the boats that tie up at each of the landings")));
    assert!(read.iter().any(|(_, text)| text.contains("who has come. It hangs beside the door")), "{read:#?}");
}

/// The key words of a chapter, each beside its paragraph.
fn terms(page: &mut Sheets) {
    for (row, (term, text)) in [("Flood", 0), ("Ebb", 1), ("Slack", 2)].into_iter().enumerate() {
        let top = 690.0 - row as f32 * 60.0;
        page.set(72.0, top, 9.0, LABEL, term);
        page.lines(
            150.0,
            top,
            &[
                ["The water comes in at", "The water goes out at", "The water stands for"][text],
                "about the same hour as the day before, and then",
                "it turns again.",
            ],
        );
    }
}

#[test]
fn paragraphs_beside_their_terms_are_read_and_not_shown_as_a_table() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    terms(&mut page);
    page.lines(72.0, 480.0, &PROSE);
    let cleaned = page.clean();
    assert!(texts_of(&cleaned, BlockKind::Table).is_empty());
    let read: Vec<String> = blocks(&cleaned).into_iter().map(|(_, text)| text).skip(1).take(6).collect();
    assert_eq!(read.iter().step_by(2).collect::<Vec<_>>(), ["Flood", "Ebb", "Slack"]);
    assert!(read[1].starts_with("The water comes in at about the same hour") && read[1].ends_with("it turns again."), "{read:?}");
}

/// Some fonts, those for formulas above all, say that their letters are many lines high. The box of each term then lies over the text
/// of the others.
#[test]
fn terms_in_a_type_that_claims_high_letters_are_read_each_with_its_own_text_only() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    terms(&mut page);
    page.lines(72.0, 480.0, &PROSE);
    let as_usual = page.clean().blocks;
    for run in page.content.runs.iter_mut().filter(|run| run.font_name == LABEL) {
        (run.bbox.bottom, run.bbox.top) = (run.baseline - 500.0, run.baseline + 500.0);
    }
    assert_eq!(page.clean().blocks, as_usual);
}

#[test]
fn the_same_columns_between_rules_are_a_table() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    terms(&mut page);
    page.rule(72.0, 400.0, 702.0);
    page.rule(72.0, 400.0, 540.0);
    page.lines(72.0, 480.0, &PROSE);
    let tables = texts_of(&page.clean(), BlockKind::Table);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].lines().count(), 3, "{tables:?}");
}

/// A manual page: titles further left than their text, a listing in typewriter type as large as the text.
#[test]
fn titles_after_short_lines_are_headings_and_typewriter_lines_as_large_as_the_text_are_code() {
    let mut page = Sheets::new();
    page.set(72.0, 740.0, 10.9, "Times-Bold", "NAME");
    page.set(108.0, 726.0, BODY_SIZE, BODY, "lamp - lights the harbour");
    page.set(72.0, 709.0, 10.9, "Times-Bold", "USES");
    page.lines(108.0, 695.0, &PROSE);
    page.set(108.0, 640.0, BODY_SIZE, "Courier", "lamp --pier north");
    page.set(108.0, 628.0, BODY_SIZE, "Courier", "lamp --off");
    page.lines(108.0, 610.0, &PROSE);
    let cleaned = page.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Heading), ["NAME", "USES"]);
    assert_eq!(texts_of(&cleaned, BlockKind::Code), ["lamp --pier north\nlamp --off"]);
}

/// A note and the header of a table that exist only as images of their lines of text.
#[test]
fn a_line_of_text_that_is_only_an_image_is_shown_as_a_picture_where_it_stands() {
    let mut page = Sheets::new();
    let under = page.lines(72.0, 700.0, &PROSE);
    page.shape(GraphicKind::Image { fingerprint: 3 }, 100.0, under - 12.0, 380.0, under + 1.0);
    page.shape(GraphicKind::Image { fingerprint: 4 }, 72.0, 560.0, 82.0, 570.0);
    page.lines(72.0, under - 36.0, &PROSE);
    let cleaned = page.clean();
    let kinds: Vec<BlockKind> = blocks(&cleaned).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph], "the small sign is no text");
}

/// Rows set at `lefts`, 28 points apart.
fn rows(page: &mut Sheets, top: f32, lefts: &[f32], rows: &[&[&str]]) {
    for (row, cells) in rows.iter().enumerate() {
        for (left, text) in lefts.iter().zip(*cells).filter(|(_, text)| !text.is_empty()) {
            page.set(*left, top - row as f32 * 28.0, 8.5, "Calibri", text);
        }
    }
}

/// The table goes on on the next page, whose margin is another one: no rule under its last row, only over and under the header.
#[test]
fn rows_under_a_ruled_header_are_its_table_up_to_the_page_end_and_over_it() {
    let mut pages = Sheets::new();
    pages.lines(72.0, 700.0, &PROSE);
    pages.rule(72.0, 400.0, 640.0);
    for (left, text) in [(72.0, "Lamp"), (180.0, "Light"), (300.0, "Height")] {
        pages.set(left, 624.0, 8.5, LABEL, text);
    }
    pages.rule(72.0, 400.0, 612.0);
    rows(&mut pages, 590.0, &[72.0, 180.0, 300.0], &[&["North pier", "white", "12 metres"], &["Old mill", "red", "9 metres"]]);
    pages.page();
    rows(&mut pages, 700.0, &[96.0, 204.0, 324.0], &[&["Fish dock", "green", "7 metres"], &["Slip", "white", "4 metres"]]);
    pages.lines(72.0, 600.0, &PROSE);
    let tables = texts_of(&pages.clean(), BlockKind::Table);
    let expected = "Lamp | Light | Height\nNorth pier | white | 12 metres\nOld mill | red | 9 metres\nFish dock | green | 7 metres\nSlip | white | 4 metres";
    assert_eq!(tables, [expected]);
}

#[test]
fn cells_a_little_above_their_name_belong_to_it_and_not_to_the_row_before() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.rule(72.0, 400.0, 660.0);
    rows(&mut page, 640.0, &[72.0, 200.0, 300.0], &[&["Boat", "Oars", "Sail"], &["Ferry", "no", "yes"], &["Skiff", "", ""], &["Barge", "no", "no"]]);
    page.set(200.0, 594.0, 8.5, "Calibri", "yes");
    page.set(300.0, 594.0, 8.5, "Calibri", "no");
    page.rule(72.0, 400.0, 540.0);
    assert_eq!(texts_of(&page.clean(), BlockKind::Table), ["Boat | Oars | Sail\nFerry | no | yes\nSkiff | yes | no\nBarge | no | no"]);
}

/// The page cuts the rules at its edge, but not the words that run over it.
#[test]
fn a_table_that_runs_over_the_edge_of_the_page_keeps_its_first_column() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    // Word processors draw a rule cell by cell.
    for y in [660.0, 622.0, 520.0] {
        page.rule(0.0, 83.0, y);
        page.rule(83.0, 225.0, y);
    }
    page.set(-30.0, 632.0, 8.5, LABEL, "Harbour");
    page.set(98.0, 646.0, 8.5, LABEL, "Boats counted");
    page.set(98.0, 635.5, 8.5, LABEL, "last year");
    rows(&mut page, 590.0, &[-30.0, 98.0], &[&["North", "510"], &["South landing", "254"], &["Ferry landing", "2"]]);
    assert_eq!(texts_of(&page.clean(), BlockKind::Table), ["Harbour | Boats counted last year\nNorth | 510\nSouth landing | 254\nFerry landing | 2"]);
}

/// The layout of a message, its fields drawn as boxes, one of them with a longer name.
#[test]
fn labelled_fields_under_a_figure_caption_are_a_picture() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.set(72.0, 690.0, 8.0, LABEL, "FIGURE 4.2 ");
    page.set(130.0, 690.0, 8.0, "Arial", "The slip of a boat");
    let fields: [&[(&str, f32, f32)]; 4] = [
        &[("Kind (4)", 72.0, 154.0), ("Length (4)", 154.0, 237.0), ("Name (8)", 237.0, 400.0)],
        &[("Owner (16)", 72.0, 237.0), ("Berth (16)", 237.0, 400.0)],
        &[("Landing (32)", 72.0, 237.0), ("Day (2)", 237.0, 400.0)],
        &[("Notes (none, or one line)", 72.0, 237.0), ("Sum (8)", 237.0, 400.0)],
    ];
    for (row, boxes) in fields.iter().enumerate() {
        let top = 670.0 - row as f32 * 25.0;
        for (text, left, right) in *boxes {
            page.shape(GraphicKind::Straight, *left, top - 25.0, *right, top);
            page.set(left + 12.0, top - 15.0, 8.0, "ArialMT", text);
        }
    }
    page.lines(72.0, 540.0, &PROSE);
    let cleaned = page.clean();
    let kinds: Vec<BlockKind> = blocks(&cleaned).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Caption, BlockKind::Figure, BlockKind::Paragraph]);
}

#[test]
fn a_heading_close_under_a_table_without_lines_is_no_row_of_it() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    rows(&mut page, 680.0, &[72.0, 200.0], &[&["North pier", "12 boats"], &["Old mill", "3 boats"], &["Fish dock", "31 boats"]]);
    page.set(72.0, 594.0, 14.0, LABEL, "The Landings");
    page.lines(72.0, 570.0, &PROSE);
    let cleaned = page.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Heading), ["The Landings"]);
    assert_eq!(texts_of(&cleaned, BlockKind::Table).len(), 1);
}

/// A note whose sign is a letter in a drawn circle, in larger type than the note.
#[test]
fn the_letter_of_a_drawn_sign_is_no_text_of_the_note_beside_it() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.shape(GraphicKind::Shape, 70.0, 620.0, 520.0, 690.0);
    page.shape(GraphicKind::Shape, 82.0, 650.0, 108.0, 676.0);
    page.set(93.0, 658.0, 14.0, "TimesNewRomanPS-BoldMT", "i");
    page.set(120.0, 668.0, BODY_SIZE, "TimesNewRomanPS-BoldMT", "NOTE");
    page.lines(120.0, 655.0, &["The wick has to be dry before it is trimmed, or", "it will smoke for the rest of the night."]);
    page.lines(72.0, 590.0, &PROSE);
    let cleaned = page.clean();
    let read: String = blocks(&cleaned).into_iter().map(|(_, text)| text + "\n").collect();
    assert!(read.contains("\nNOTE") && read.contains("The wick has to be dry before it is trimmed, or it will smoke"), "{read}");
}

/// An exclamation mark drawn in a circle, its dot on the height of the note's second line.
#[test]
fn the_dot_of_a_drawn_exclamation_mark_is_no_bullet() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.shape(GraphicKind::Shape, 76.0, 641.0, 98.0, 663.0);
    page.shape(GraphicKind::Straight, 85.5, 650.0, 88.5, 659.0);
    page.shape(GraphicKind::Straight, 85.5, 644.8, 88.5, 647.8);
    page.lines(107.0, 655.0, &["The stairs are wet in the morning and nobody should", "climb them before the sun has dried the stones."]);
    let cleaned = page.clean();
    assert!(texts_of(&cleaned, BlockKind::ListItem).is_empty(), "{:#?}", blocks(&cleaned));
}

/// The head of a paper of two pages, its number outside on both: left of the words, then right of them.
#[test]
fn running_heads_that_count_two_pages_go() {
    let mut pages = Sheets::new();
    for (index, (words, number)) in [(72.0, 520.0), (400.0, 72.0)].into_iter().enumerate() {
        if index > 0 {
            pages.page();
        }
        pages.set(words, 760.0, 8.0, "TimesNewRomanPS-ItalicMT", "Lamps and Harbours");
        pages.set(number, 760.0, 8.0, "TimesNewRomanPS-ItalicMT", &(17 + index).to_string());
        let lines = if index == 0 { &PROSE[..3] } else { &PROSE[3..] };
        pages.lines(72.0, 700.0, lines);
        pages.lines(72.0, 640.0, &PROSE);
    }
    let read = blocks(&pages.clean());
    assert!(read.iter().all(|(_, text)| !text.contains("Lamps and Harbours")), "{read:#?}");
}

/// The same sign, drawn in many pieces, beside notes on three pages; on the last it touches a photo.
#[test]
fn a_sign_drawn_on_several_pages_is_no_part_of_the_photo_beside_it() {
    let mut pages = Sheets::new();
    for index in 0..3 {
        if index > 0 {
            pages.page();
        }
        pages.lines(72.0, 750.0, &PROSE);
        let foot = 440.0 + index as f32 * 30.0;
        for piece in 0..6 {
            let left = 78.0 + piece as f32 * 6.0;
            pages.shape(GraphicKind::Shape, left, foot + piece as f32, left + 10.0, foot + 27.0 + piece as f32);
        }
        pages.lines(140.0, foot + 20.0, &["The door of the lamp room has to stay shut."]);
    }
    pages.shape(GraphicKind::Image { fingerprint: 11 }, 78.0, 536.0, 240.0, 660.0);
    let cleaned = pages.clean();
    let boxes: Vec<BoundingBox> = cleaned.blocks.iter().filter_map(|block| block.figure.map(|figure| figure.bbox)).collect();
    assert_eq!(boxes, [BoundingBox { left: 78.0, bottom: 536.0, right: 240.0, top: 660.0 }]);
}

/// A drawn table with its caption at the left of a paragraph, on a page where no line shows that the text is wider elsewhere.
#[test]
fn the_caption_under_a_drawn_table_beside_text_is_no_part_of_a_line() {
    let mut page = Sheets::new();
    for (row, cells) in
        [["Name", "What"], ["Gate", "9 metres"], ["Dock", "one strand"], ["Quay", "by hand"], ["Sail", "12 boats"], ["Mast", "by hand"]].iter().enumerate()
    {
        let baseline = 740.0 - row as f32 * 15.0;
        for (cell, left) in cells.iter().zip([76.0, 120.0]) {
            page.set(left, baseline, 8.0, "ArialMT", cell);
            // Every second row is shaded, not the first one.
            if row % 2 == 1 {
                page.shape(GraphicKind::Straight, left - 4.0, baseline - 4.0, if left < 100.0 { 116.0 } else { 180.0 }, baseline + 11.0);
            }
        }
    }
    page.set(72.0, 649.0, 8.0, "Arial-ItalicMT", "Table 7.2 Places of the harbour");
    page.wrap(742.0, STORY, |_| (210.0, 470.0));
    let cleaned = page.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Paragraph), [STORY], "{:#?}", blocks(&cleaned));
    assert_eq!(texts_of(&cleaned, BlockKind::Table), ["Name | What\nGate | 9 metres\nDock | one strand\nQuay | by hand\nSail | 12 boats\nMast | by hand"]);
}

/// Commands and what they print, in the typeface of the text but smaller.
#[test]
fn lines_after_a_prompt_are_code_and_a_sentence_that_wraps_before_one_is_not() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    for (row, text) in ["Lamp2#show wicks", "Wick one is dry, wick two is wet", "Lamp2(config- wick)#trim 2", "C:\\harbour>lights /all"].iter().enumerate() {
        page.set(72.0, 680.0 - row as f32 * 12.0, 9.4, BODY, text);
    }
    page.lines(
        72.0,
        610.0,
        &[
            "To see them all the keeper has to stand at the desk and type the command after",
            "Lamp2#show or its short form, which every keeper knows by heart after a week.",
        ],
    );
    let cleaned = page.clean();
    let code = texts_of(&cleaned, BlockKind::Code);
    assert_eq!(code, ["Lamp2#show wicks\nWick one is dry, wick two is wet\nLamp2(config- wick)#trim 2\nC:\\harbour>lights /all"]);
}

#[test]
fn a_heading_that_wraps_after_a_comma_is_one_heading() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.set(72.0, 680.0, 12.5, LABEL, "Wicks, Oil and Glass,");
    page.set(72.0, 663.0, 12.5, LABEL, "and Where to Keep Them");
    page.lines(72.0, 640.0, &PROSE);
    assert_eq!(texts_of(&page.clean(), BlockKind::Heading), ["Wicks, Oil and Glass, and Where to Keep Them"]);
}

#[test]
fn an_item_goes_on_in_lowercase_a_bracket_or_a_long_number_and_a_name_over_its_text_stands_alone() {
    let items_of = |lines: &[&str]| {
        let mut page = Sheets::new();
        page.lines(72.0, 750.0, &PROSE);
        page.lines(72.0, 680.0, lines);
        texts_of(&page.clean(), BlockKind::ListItem)
    };
    let short = "1. The keeper of the north tower looks after the bells";
    assert_eq!(items_of(&[short, "and the ropes."]), [format!("{short} and the ropes.")]);
    assert_eq!(items_of(&[short, "(all twelve)."]), [format!("{short} (all twelve).")]);
    let full = "1. The keeper of the north tower counts the boats and writes down that there were";
    assert_eq!(items_of(&[full, "255.7 of them on a day in May, which nobody believes."]).len(), 1);
    assert_eq!(items_of(&["4. wick", "wick is the part of a lamp that burns, and it has to be cut every evening."]), ["4. wick"]);
}

/// Papers set the caption under the drawing: rows of labelled boxes, some of them one box wide.
#[test]
fn labelled_fields_over_a_figure_caption_are_a_picture() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let fields: [&[(&str, f32, f32)]; 4] = [
        &[("Boat", 72.0, 154.0), ("Berth", 154.0, 237.0), ("Owner", 237.0, 400.0)],
        &[("Day", 72.0, 154.0), ("Hour", 154.0, 237.0), ("Tide", 237.0, 400.0)],
        &[("Name", 72.0, 400.0)],
        &[("Mark", 72.0, 154.0), ("Sum", 154.0, 237.0), ("Seal", 237.0, 400.0)],
    ];
    for (row, boxes) in fields.iter().enumerate() {
        let top = 680.0 - row as f32 * 25.0;
        for (text, left, right) in *boxes {
            page.shape(GraphicKind::Straight, *left, top - 25.0, *right, top);
            page.set((left + right) / 2.0 - 8.0, top - 15.0, 8.0, "ArialMT", text);
        }
    }
    page.set(150.0, 566.0, 8.0, "TimesNewRomanPS-ItalicMT", "Figure 4.2 The slip of a boat");
    page.lines(72.0, 540.0, &PROSE);
    let kinds: Vec<BlockKind> = blocks(&page.clean()).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Caption, BlockKind::Paragraph]);
}

#[test]
fn a_drawn_map_with_its_key_under_it_is_shown() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.shape(GraphicKind::Straight, 72.0, 550.0, 272.0, 680.0);
    page.shape(GraphicKind::Shape, 74.0, 560.0, 270.0, 660.0);
    for (row, name) in ["River", "Pasture", "Farm track"].iter().enumerate() {
        let baseline = 534.0 - row as f32 * 14.0;
        page.shape(GraphicKind::Straight, 74.0, baseline - 2.0, 84.0, baseline + 8.0);
        page.set(92.0, baseline, 8.5, BODY, name);
    }
    page.lines(72.0, 470.0, &PROSE);
    let cleaned = page.clean();
    let kinds: Vec<BlockKind> = blocks(&cleaned).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph]);
}

/// A rule under every row, and first cells that wrap beside cells that wrap too.
#[test]
fn the_second_line_of_a_name_between_two_rules_is_no_row() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let rows: [&[(&str, &str)]; 5] = [
        &[("Alarm", "What it means")],
        &[("Bell (kind 0)", "A boat has been seen.")],
        &[("Two bells (kind", "A boat is late and the keeper has to look for"), ("1)", "it with the long glass.")],
        &[("Horn (kind 2)", "There is fog.")],
        &[("Rocket (kind 3)", "A boat needs help.")],
    ];
    let mut top = 680.0;
    page.rule(72.0, 420.0, top);
    for row in rows {
        for (line, (name, text)) in row.iter().enumerate() {
            page.set(74.0, top - 11.0 - line as f32 * 11.0, 9.0, "ArialMT", name);
            page.set(170.0, top - 11.0 - line as f32 * 11.0, 9.0, "ArialMT", text);
        }
        top -= 6.0 + row.len() as f32 * 11.0;
        page.rule(72.0, 420.0, top);
    }
    page.lines(72.0, top - 30.0, &PROSE);
    let tables = texts_of(&page.clean(), BlockKind::Table);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].lines().nth(2), Some("Two bells (kind 1) | A boat is late and the keeper has to look for it with the long glass."), "{tables:#?}");
}

// ---- blocks beside running text ----

/// A paragraph of short sentences that end anywhere in its lines.
const LEGEND: [[&str; 2]; 5] = [["Quay", "12 boats"], ["Pier", "7 boats"], ["Dock", "31 boats"], ["Slip", "2 boats"], ["Mole", "none"]];

/// How the block looks.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    Plain,
    /// Shades behind every second row and a coloured square before each.
    Swatches,
    Framed,
    Grid,
}

impl Sheets {
    /// The legend with its first baseline at `top`, 110 points wide.
    fn legend(&mut self, left: f32, top: f32, look: Look) {
        const ROW: f32 = 11.5;
        for (row, [name, boats]) in LEGEND.iter().enumerate() {
            let baseline = top - row as f32 * ROW;
            self.set(left + 16.0, baseline, 8.0, "ArialMT", name);
            self.set(left + 60.0, baseline, 8.0, "ArialMT", boats);
            match look {
                Look::Grid => {
                    self.shape(GraphicKind::Straight, left, baseline - 3.0, left + 56.0, baseline - 3.0 + ROW);
                    self.shape(GraphicKind::Straight, left + 56.0, baseline - 3.0, left + 110.0, baseline - 3.0 + ROW);
                }
                Look::Swatches => {
                    self.shape(GraphicKind::Straight, left + 4.0, baseline - 1.0, left + 11.0, baseline + 6.0);
                    if row % 2 == 0 {
                        self.shape(GraphicKind::Straight, left, baseline - 3.0, left + 110.0, baseline - 3.0 + ROW);
                    }
                }
                Look::Plain | Look::Framed => {}
            }
        }
        if look == Look::Framed {
            self.shape(GraphicKind::Straight, left, top - 4.0 * ROW - 6.0, left + 110.0, top + 11.0);
        }
    }
}

/// The page a book makes of a legend beside a paragraph: `before` lines of the paragraph stand over the legend.
fn page_with_legend(look: Look, on_the_left: bool, before: usize) -> CleanedDocument {
    let (left, right) = COLUMN;
    let mut page = Sheets::new();
    page.lines(left, 750.0, &PROSE);
    let top = 690.0;
    let is_beside = |row: usize| (before..before + 5).contains(&row);
    let under = page.wrap(top, STORY, |row| match (is_beside(row), on_the_left) {
        (true, true) => (left + 124.0, right),
        (true, false) => (left, right - 124.0),
        (false, _) => COLUMN,
    });
    let first = top - before as f32 * PITCH - 1.0;
    page.legend(if on_the_left { left } else { right - 110.0 }, first, look);
    page.lines(left, under - PITCH, &PROSE);
    page.clean()
}

/// A reader sees the legend apart from the text, whatever is drawn around it and wherever it stands.
#[test]
fn a_block_beside_a_paragraph_is_read_apart_and_the_paragraph_whole() {
    for look in [Look::Plain, Look::Swatches, Look::Framed, Look::Grid] {
        for on_the_left in [false, true] {
            for before in [0, 3] {
                let read = blocks(&page_with_legend(look, on_the_left, before));
                let texts: Vec<&str> = read.iter().map(|(_, text)| text.as_str()).collect();
                let layout = format!("{look:?}, left: {on_the_left}, {before} lines before: {read:#?}");
                assert!(texts.contains(&STORY), "the paragraph is whole: {layout}");
                assert!(texts.contains(&PROSE.join(" ").as_str()), "and so are the others: {layout}");
                let tables = read.iter().filter(|(kind, _)| *kind == BlockKind::Table).count();
                assert_eq!(tables, 1, "the legend is one table: {layout}");
                assert_eq!(read.len(), 4, "{layout}");
            }
        }
    }
}

/// The rows of the block stand halfway between the lines of the text, all the way down.
#[test]
fn a_block_between_the_heights_of_the_lines_is_told_too() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, STORY, |row| if row < 6 { (72.0, 326.0) } else { COLUMN });
    for (row, [name, boats]) in LEGEND.iter().enumerate() {
        page.set(350.0, 684.0 - row as f32 * PITCH, 9.5, BODY, name);
        page.set(400.0, 684.0 - row as f32 * PITCH, 9.5, BODY, boats);
    }
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
    assert_eq!(texts_of(&page.clean(), BlockKind::Table).len(), 1, "{read:#?}");
}

/// The page of a paragraph whose lines beside a block of `width` points on its left start further in.
fn page_beside(text: &str, rows: usize, width: f32) -> (Sheets, f32) {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, text, |row| if row < rows { (72.0 + width, COLUMN.1) } else { COLUMN });
    page.lines(72.0, under - PITCH, &PROSE);
    (page, 690.0)
}

/// The cells of a row belong together, however wide the space between them.
#[test]
fn a_block_whose_columns_stand_far_apart_is_one_table() {
    let (mut page, top) = page_beside(STORY, 5, 160.0);
    for (row, [name, boats]) in LEGEND.iter().enumerate() {
        page.set(72.0, top - row as f32 * PITCH, 7.0, LABEL, name);
        page.set(180.0, top - row as f32 * PITCH, 7.0, LABEL, boats);
    }
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
    let table = LEGEND.map(|[name, boats]| format!("{name} | {boats}")).join("\n");
    assert_eq!(texts_of(&page.clean(), BlockKind::Table), [table]);
}

/// Each row stands a little over a line that ends a sentence, as terms do over their texts.
#[test]
fn a_block_beside_short_sentences_is_no_list_of_terms() {
    let mut page = Sheets::new();
    page.lines(72.0, 762.0, &PROSE);
    page.lines(72.0, 702.0, &["In the winter the ice breaks some of the lines, and it takes a week to mend them, for"]);
    page.lines(214.0, 690.0, &["the men who help the keeper have to wait for the light", "of the first boat."]);
    page.lines(214.0, 664.0, &["Nobody has counted the ends since the fire in the mill.", "The book of the keeper has no list, so the men look for"]);
    page.lines(72.0, 640.0, &["the ones that hang in the water, tie them again and write down the names of the boats."]);
    for (row, [name, boats]) in LEGEND.iter().take(3).enumerate() {
        page.set(72.0, 683.0 - row as f32 * 13.0, 8.0, LABEL, name);
        page.set(140.0, 683.0 - row as f32 * 13.0, 8.0, LABEL, boats);
    }
    page.lines(72.0, 616.0, &PROSE);
    let read = blocks(&page.clean());
    let whole = |start: &str, end: &str| read.iter().any(|(_, text)| text.starts_with(start) && text.ends_with(end));
    assert!(whole("In the winter", "of the first boat.") && whole("Nobody has counted", "names of the boats."), "{read:#?}");
    assert_eq!(texts_of(&page.clean(), BlockKind::Table), ["Quay | 12 boats\nPier | 7 boats\nDock | 31 boats"]);
}

/// Two rows between the heights of the lines beside them.
#[test]
fn a_block_of_two_rows_is_read_apart() {
    let (mut page, top) = page_beside(STORY, 3, 110.0);
    for (row, [name, boats]) in LEGEND.iter().take(2).enumerate() {
        page.set(72.0, top - 5.0 - row as f32 * 11.0, 8.0, LABEL, name);
        page.set(130.0, top - 5.0 - row as f32 * 11.0, 8.0, LABEL, boats);
    }
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
}

/// A block at the top of a page beside the rest of the paragraph that the page before began.
#[test]
fn a_block_at_the_top_of_a_page_cuts_no_sentence_from_the_page_before() {
    let mut pages = Sheets::new();
    pages.lines(72.0, 750.0, &PROSE);
    pages.lines(72.0, 84.0, &[PROSE[0], PROSE[1]]);
    pages.page();
    let rest = [PROSE[2], PROSE[3]].join(" ");
    let under = pages.wrap(750.0, &rest, |row| if row < 5 { (196.0, COLUMN.1) } else { COLUMN });
    pages.legend(72.0, 750.0, Look::Swatches);
    pages.lines(72.0, under.min(690.0) - PITCH, &PROSE);
    let read = blocks(&pages.clean());
    assert_eq!(read.iter().filter(|(_, text)| *text == PROSE.join(" ")).count(), 3, "{read:#?}");
    assert_eq!(texts_of(&pages.clean(), BlockKind::Table).len(), 1, "{read:#?}");
}

/// Under a heading, and over the next one: no line of the paragraph runs over the place of the block, but others on the page do.
#[test]
fn a_block_beside_a_whole_paragraph_is_read_apart() {
    for on_the_left in [false, true] {
        for look in [Look::Plain, Look::Framed, Look::Grid] {
            let (left, right) = COLUMN;
            let mut page = Sheets::new();
            page.lines(left, 750.0, &PROSE);
            page.set(left, 690.0, 14.0, LABEL, "Who comes home");
            let text = "The keeper walks along the quay and counts the boats. When one is missing he waits, and lights the second lamp. Nobody goes to \
                bed before its owner has been seen from the tower, or his wife has heard of him from the pilots.";
            let measure = if on_the_left { (left + 124.0, right) } else { (left, right - 124.0) };
            page.wrap(666.0, text, |_| measure);
            page.legend(if on_the_left { left } else { right - 110.0 }, 665.0, look);
            page.set(left, 580.0, 14.0, LABEL, "The winter");
            page.lines(left, 556.0, &PROSE);
            let read = blocks(&page.clean());
            assert!(read.iter().any(|(_, read)| read == text), "{look:?}, left: {on_the_left}: {read:#?}");
            assert_eq!(read.iter().filter(|(kind, _)| *kind == BlockKind::Table).count(), 1, "{look:?}, left: {on_the_left}: {read:#?}");
        }
    }
}

// ---- pictures beside running text ----

const PHOTO: GraphicKind = GraphicKind::Image { fingerprint: 7 };
const PICTURE_HEIGHT: f32 = 50.0;

impl Sheets {
    /// A picture 110 points wide whose highest point, or the first line of its text, stands at `top`; the `caption` under or over it.
    fn picture(&mut self, left: f32, top: f32, kind: GraphicKind, caption: &[&str], font: &str, is_over: bool) {
        let words = caption.len() as f32 * 10.0;
        let (first_line, high) = if is_over { (top - 7.0, top - words - 4.0) } else { (top - PICTURE_HEIGHT - 10.0, top) };
        for (row, line) in caption.iter().enumerate() {
            self.set(left, first_line - row as f32 * 10.0, 8.0, font, line);
        }
        if kind == GraphicKind::Shape {
            // A drawing of some curves that cross each other.
            for part in 0..4 {
                self.shape(kind, left + part as f32 * 25.0, high - PICTURE_HEIGHT, left + 35.0 + part as f32 * 25.0, high);
            }
        } else {
            self.shape(kind, left, high - PICTURE_HEIGHT, left + 110.0, high);
        }
    }
}

/// The text under or over a picture stays with it, and neither of them stands inside the paragraph. No word tells that it is a caption.
#[test]
fn a_picture_and_its_text_beside_a_paragraph_stay_together_and_the_paragraph_whole() {
    let captions: [(&[&str], &str); 3] =
        [(&["The old tower"], "Georgia-Italic"), (&["The old tower, seen", "from the harbour"], BODY), (&["Figure 3. The tower"], LABEL)];
    for ((caption, font), kind) in captions.into_iter().flat_map(|caption| [(caption, PHOTO), (caption, GraphicKind::Shape)]) {
        for (on_the_left, is_over) in [(false, false), (false, true), (true, false), (true, true)] {
            // Beside the start of the paragraph, and under lines that end in the middle of a sentence or at its end.
            for before in 0..5 {
                let (left, right) = COLUMN;
                let mut page = Sheets::new();
                page.lines(left, 750.0, &PROSE);
                let under = page.wrap(690.0, STORY, |row| match ((before..before + 7).contains(&row), on_the_left) {
                    (true, true) => (left + 124.0, right),
                    (true, false) => (left, right - 124.0),
                    (false, _) => COLUMN,
                });
                let top = 697.0 - before as f32 * PITCH;
                page.picture(if on_the_left { left } else { right - 110.0 }, top, kind, caption, font, is_over);
                page.lines(left, under.min(top - 7.0 * PITCH) - PITCH, &PROSE);
                let read = blocks(&page.clean());
                let layout = format!("{caption:?}, {kind:?}, left: {on_the_left}, over: {is_over}, {before} lines before: {read:#?}");
                assert!(read.iter().any(|(_, text)| text == STORY), "the paragraph is whole: {layout}");
                let figure = read.iter().position(|(kind, _)| *kind == BlockKind::Figure).expect(&layout);
                // Words inside the box of the picture are a part of it, and seen there.
                let text = read.iter().position(|(_, text)| *text == caption.join(" "));
                assert!(text.is_none_or(|text| if is_over { text + 1 == figure } else { figure + 1 == text }), "{layout}");
                assert_eq!(read.len(), 4 + usize::from(text.is_some()), "{layout}");
            }
        }
    }
}

#[test]
fn a_picture_without_text_beside_a_paragraph_leaves_it_whole() {
    for on_the_left in [false, true] {
        for before in 0..6 {
            let (left, right) = COLUMN;
            let mut page = Sheets::new();
            page.lines(left, 750.0, &PROSE);
            let under = page.wrap(690.0, STORY, |row| match ((before..before + 5).contains(&row), on_the_left) {
                (true, true) => (left + 124.0, right),
                (true, false) => (left, right - 124.0),
                (false, _) => COLUMN,
            });
            let top = 697.0 - before as f32 * PITCH;
            page.picture(if on_the_left { left } else { right - 110.0 }, top, PHOTO, &[], BODY, false);
            page.lines(left, under.min(top - 5.0 * PITCH) - PITCH, &PROSE);
            let read = blocks(&page.clean());
            assert_eq!(read.len(), 4, "left: {on_the_left}, {before} lines before: {read:#?}");
            assert!(read.iter().any(|(_, text)| text == STORY), "left: {on_the_left}, {before} lines before: {read:#?}");
        }
    }
}

/// The sentence of the page before goes on beside a picture at the top of the page.
#[test]
fn a_picture_at_the_top_of_a_page_cuts_no_sentence_from_the_page_before() {
    let mut pages = Sheets::new();
    pages.lines(72.0, 750.0, &PROSE);
    pages.lines(72.0, 84.0, &[PROSE[0], PROSE[1]]);
    pages.page();
    let under = pages.wrap(750.0, &[PROSE[2], PROSE[3]].join(" "), |row| if row < 6 { (196.0, COLUMN.1) } else { COLUMN });
    pages.picture(72.0, 757.0, PHOTO, &["The old tower"], "Georgia-Italic", false);
    pages.lines(72.0, under.min(680.0) - PITCH, &PROSE);
    let read = blocks(&pages.clean());
    assert_eq!(read.iter().filter(|(_, text)| *text == PROSE.join(" ")).count(), 3, "{read:#?}");
}

/// Two pictures one under the other beside a paragraph, each with its own words under it.
#[test]
fn the_words_under_two_pictures_in_a_row_are_two_texts() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, &format!("{STORY} {STORY}"), |row| if row < 13 { (72.0, COLUMN.1 - 124.0) } else { COLUMN });
    for (row, words) in ["The wooden tower", "The iron tower"].iter().enumerate() {
        let top = 697.0 - row as f32 * 76.0;
        page.shape(PHOTO, COLUMN.1 - 72.0, top - PICTURE_HEIGHT, COLUMN.1, top);
        page.set(COLUMN.1 - 72.0, top - PICTURE_HEIGHT - 13.0, 9.0, "TimesNewRomanPS-ItalicMT", words);
    }
    page.lines(72.0, under - PITCH, &PROSE);
    let read: Vec<(BlockKind, String)> = blocks(&page.clean()).into_iter().filter(|(_, text)| text.len() < 80).collect();
    let texts: Vec<&str> = read.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts, ["", "The wooden tower", "", "The iron tower"], "{read:#?}");
}

/// A row whose cells come so close that the PDF has them as one text.
#[test]
fn a_row_in_one_text_at_the_end_of_a_block_belongs_to_its_table() {
    let (mut page, top) = page_beside(STORY, 5, 110.0);
    for (row, [name, boats]) in LEGEND.iter().take(3).enumerate() {
        page.set(72.0, top - row as f32 * PITCH, 8.0, "ArialMT", name);
        page.set(120.0, top - row as f32 * PITCH, 8.0, "ArialMT", boats);
    }
    page.set(72.0, top - 3.0 * PITCH, 8.0, "ArialMT", "Long Mole none");
    let cleaned = page.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Table), ["Quay | 12 boats\nPier | 7 boats\nDock | 31 boats\nLong Mole none"], "{:#?}", blocks(&cleaned));
}

/// The last word of the text over a drawing is so close to it that it could be a label.
#[test]
fn the_text_over_a_drawing_is_not_cut_into_text_and_labels() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, STORY, |row| if row < 8 { (196.0, COLUMN.1) } else { COLUMN });
    page.picture(72.0, 697.0, GraphicKind::Shape, &["The harbour in winter, before", "the ice on its new quay was", "broken"], BODY, true);
    page.lines(72.0, under.min(600.0) - PITCH, &PROSE);
    let read = blocks(&page.clean());
    let caption = "The harbour in winter, before the ice on its new quay was broken";
    assert!(read.iter().any(|(_, text)| text == caption), "{read:#?}");
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
}

/// A map with the words of its key inside it stands before the text on its right: its words are no place of their own.
#[test]
fn a_drawing_with_words_in_it_stands_before_the_text_on_its_right() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.picture(72.0, 697.0, GraphicKind::Shape, &[], BODY, false);
    for (row, name) in ["River", "Farm track"].iter().enumerate() {
        page.shape(GraphicKind::Straight, 74.0, 636.0 - row as f32 * 11.0, 81.0, 643.0 - row as f32 * 11.0);
        page.set(88.0, 637.0 - row as f32 * 11.0, 8.0, BODY, name);
    }
    let under = page.wrap(690.0, STORY, |row| if row < 7 { (196.0, COLUMN.1) } else { COLUMN });
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    let kinds: Vec<BlockKind> = read.iter().map(|(kind, _)| *kind).filter(|kind| *kind != BlockKind::Table).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Figure, BlockKind::Paragraph, BlockKind::Paragraph], "{read:#?}");
    assert_eq!(read.iter().filter(|(_, text)| text == STORY).count(), 1, "{read:#?}");
}

// ---- blocks on both sides of the same lines ----

/// Rows of a word and a number, or of a word alone, on the heights of the lines or between them, starting and ending beside each other
/// or not.
#[test]
fn blocks_on_both_sides_of_a_paragraph_are_read_apart_and_the_paragraph_whole() {
    let (left, right) = COLUMN;
    for (first_left, first_right) in [(0, 0), (0, 2), (2, 0), (3, 3)] {
        for pitch in [PITCH, 10.0, 14.0] {
            for with_picture in [false, true] {
                let rows = (4.0 * pitch / PITCH) as usize + 2;
                let is_beside = |first: usize, row: usize| (first..first + rows).contains(&row);
                let mut page = Sheets::new();
                page.lines(left, 750.0, &PROSE);
                let edges =
                    |row: usize| (if is_beside(first_left, row) { left + 84.0 } else { left }, if is_beside(first_right, row) { right - 74.0 } else { right });
                let under = page.wrap(690.0, STORY, edges);
                let top_of = |first: usize| 690.0 - first as f32 * PITCH;
                if with_picture {
                    page.shape(PHOTO, left, top_of(first_left) - 30.0, left + 72.0, top_of(first_left) + 7.0);
                    page.set(left, top_of(first_left) - 41.0, 8.0, "Georgia-Italic", "The old tower");
                } else {
                    for (row, [name, boats]) in LEGEND.iter().enumerate() {
                        page.set(left, top_of(first_left) - row as f32 * pitch, 8.0, "ArialMT", name);
                        page.set(left + 36.0, top_of(first_left) - row as f32 * pitch, 8.0, "ArialMT", boats);
                    }
                }
                for (row, lamp) in ["Green", "Amber", "White", "Violet"].iter().enumerate() {
                    page.set(right - 60.0, top_of(first_right) - row as f32 * pitch, 8.0, LABEL, lamp);
                }
                page.lines(left, under - PITCH, &PROSE);
                let read = blocks(&page.clean());
                let layout = format!("from line {first_left} and {first_right}, pitch {pitch}, picture: {with_picture}: {read:#?}");
                assert!(read.iter().any(|(_, text)| text == STORY), "the paragraph is whole: {layout}");
                let small =
                    read.iter().map(|(_, text)| text.replace(" | ", " ").replace('\n', " ")).filter(|text| text.len() < 80).collect::<Vec<_>>().join(" ");
                // So close under the picture its words are a part of it.
                let names = if with_picture { String::new() } else { LEGEND.map(|row| row.join(" ")).join(" ") };
                assert!(small.contains(&names) && small.contains("Green Amber White Violet"), "{layout}");
            }
        }
    }
}

/// A few words fit between a photo and a drawing at the top of a page, with wide spaces, and the last of the paragraph stand under the
/// photo: they are no labels of the drawing.
#[test]
fn a_narrow_text_between_two_pictures_is_no_part_of_them() {
    let narrow = ["closes his book,", "takes the lamp", "from the hook", "and walks down", "the stairs to", "the old quay"];
    let mut pages = Sheets::new();
    pages.lines(72.0, 750.0, &PROSE);
    pages.lines(72.0, 84.0, &["When the bell of the church has struck eleven for the second time the keeper"]);
    pages.page();
    for (row, line) in narrow.iter().enumerate() {
        let letters: usize = line.split(' ').map(str::len).sum();
        let space = (100.0 - letters as f32 * BODY_SIZE * GLYPH) / line.matches(' ').count() as f32;
        line.split(' ').fold(196.0, |left, word| pages.set(left, 750.0 - row as f32 * PITCH, BODY_SIZE, BODY, word) + space);
    }
    pages.lines(72.0, 678.0, &["without a word."]);
    pages.picture(72.0, 757.0, PHOTO, &[], BODY, false);
    pages.picture(310.0, 757.0, GraphicKind::Shape, &["The old tower"], "Georgia-Italic", false);
    pages.lines(72.0, 660.0, &PROSE);
    let read = blocks(&pages.clean());
    let sentence = format!("When the bell of the church has struck eleven for the second time the keeper {} without a word.", narrow.join(" "));
    assert!(read.iter().any(|(_, text)| *text == sentence), "{read:#?}");
    assert_eq!(read.iter().filter(|(kind, _)| *kind == BlockKind::Figure).count(), 2, "{read:#?}");
}

/// Two words beside a short paragraph that is set further in from its first line to its last.
#[test]
fn two_words_beside_a_whole_paragraph_are_read_before_it() {
    let text = "The keeper walks along the quay and counts the boats. When one is missing he waits, and lights the second lamp. Nobody goes to \
        bed before its owner has been seen from the tower, or his wife has heard of him from the pilots.";
    for shift in [0.0, 3.0] {
        let mut page = Sheets::new();
        page.lines(72.0, 750.0, &PROSE);
        page.wrap(690.0, text, |_| (140.0, COLUMN.1));
        for (row, word) in ["Rope", "Ladder"].iter().enumerate() {
            page.set(72.0, 690.0 - shift - row as f32 * 11.0, 8.0, "ArialMT", word);
        }
        page.lines(72.0, 610.0, &PROSE);
        let read: Vec<String> = blocks(&page.clean()).into_iter().map(|(_, text)| text).collect();
        assert_eq!(read, [PROSE.join(" "), "Rope Ladder".to_string(), text.to_string(), PROSE.join(" ")], "{shift} points lower");
    }
}

/// A summary over the whole width, then two columns: a table in the right one stands beside the left one, but it is read in its place.
#[test]
fn a_table_in_the_right_column_of_a_paper_is_no_block_beside_the_left_one() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let (left, right) = ((72.0, 250.0), (272.0, 450.0));
    page.wrap(690.0, &format!("{STORY} {STORY}"), |_| left);
    for look in [Look::Plain, Look::Grid] {
        let mut page = Sheets { content: page.content.clone() };
        page.legend(300.0, 689.0, look);
        page.wrap(620.0, STORY, |_| right);
        let read = blocks(&page.clean());
        let at = |start: &str| read.iter().position(|(_, text)| text.starts_with(start)).unwrap_or_else(|| panic!("{start}: {read:#?}"));
        assert!(at("The keeper walks") < at("Quay"), "{look:?}: {read:#?}");
    }
}

/// Justified lines in a narrow measure have wide spaces, and each word can be a text of its own.
#[test]
fn justified_words_with_wide_spaces_beside_a_block_are_one_paragraph() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let lines = ["The keeper walks along", "the quay every evening", "and counts the boats", "that have come home", "and those that have not"];
    for (row, line) in lines.iter().enumerate() {
        let words: Vec<&str> = line.split(' ').collect();
        let letters: f32 = words.iter().map(|word| word.chars().count() as f32 * BODY_SIZE * GLYPH).sum();
        let space = (150.0 - letters) / (words.len() - 1) as f32;
        let mut at = 72.0;
        for word in words {
            at = page.set(at, 690.0 - row as f32 * PITCH, BODY_SIZE, BODY, word) + space;
        }
    }
    page.legend(240.0, 689.0, Look::Plain);
    page.lines(72.0, 630.0, &["and he writes both into his book, in two colours, so that he can tell them apart.", PROSE[1]]);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text.starts_with(&format!("{} and he writes both", lines.join(" ")))), "{read:#?}");
    assert_eq!(texts_of(&page.clean(), BlockKind::Table).len(), 1, "{read:#?}");
}

/// Two on the same side of one long paragraph, with some lines between them.
#[test]
fn two_blocks_one_under_the_other_are_two() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let text = format!("{STORY} {STORY}");
    page.wrap(690.0, &text, |row| if row < 14 { (72.0, 326.0) } else { COLUMN });
    page.legend(340.0, 689.0, Look::Plain);
    page.legend(340.0, 581.0, Look::Framed);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, read)| *read == text), "{read:#?}");
    assert_eq!(read.iter().filter(|(kind, _)| *kind == BlockKind::Table).count(), 2, "{read:#?}");
}

/// The lines beside the block are full, also where a sentence ends at the end of one: the paragraph goes on under the block.
#[test]
fn a_paragraph_goes_on_under_the_block_after_a_line_that_ends_a_sentence() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let beside =
        ["The keeper walks along the quay and counts the", "boats that have come home. When one of them is", "missing he waits, and lights the second lamp."];
    page.lines(72.0, 690.0, &beside);
    page.legend(310.0, 691.0, Look::Plain);
    // One more line fits beside the white space under the legend.
    page.lines(72.0, 654.0, &["Nobody goes to bed before the last one is here.", "Its owner is seen from the tower then, or not."]);
    page.lines(72.0, 630.0, &["In the winter the ice closes the harbour for some weeks, and the boats lie ashore.", PROSE[1]]);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text.starts_with("The keeper walks") && text.contains("or not. In the winter the ice")), "{read:#?}");
}

/// Its title and its caption stand in the place the text leaves free: they belong to the block.
#[test]
fn a_caption_over_a_table_beside_text_stays_with_the_table() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.set(340.0, 691.0, 8.0, LABEL, "Table 2.1 Boats");
    page.legend(340.0, 677.0, Look::Grid);
    let under = page.wrap(690.0, STORY, |row| if row < 7 { (72.0, 326.0) } else { COLUMN });
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    let kinds: Vec<BlockKind> = read.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Caption, BlockKind::Table, BlockKind::Paragraph, BlockKind::Paragraph], "{read:#?}");
    assert_eq!((read[1].1.as_str(), read[3].1.as_str()), ("Table 2.1 Boats", STORY));
}

/// A caption under the table, wider than it and in the size of the text, that ends right before the lines beside it.
#[test]
fn a_caption_that_almost_touches_the_text_stays_with_its_table() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let caption = "Table 3.3 What the keeper counts";
    let edge = page.set(72.0, 666.0, BODY_SIZE, "TimesNewRomanPS-ItalicMT", caption) + 8.0;
    for (row, (name, state)) in [("Quay", "one strand"), ("Pier", "not in use")].iter().enumerate() {
        page.set(80.0, 690.0 - row as f32 * PITCH, BODY_SIZE, BODY, name);
        page.set(130.0, 690.0 - row as f32 * PITCH, BODY_SIZE, BODY, state);
    }
    let under = page.wrap(690.0, STORY, |row| if row < 4 { (edge, 450.0) } else { COLUMN });
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
    assert!(read.iter().any(|(_, text)| text == caption), "{read:#?}");
}

/// The rules over and under a small table reach further than its words, and its caption stands over them.
#[test]
fn a_table_with_long_rules_beside_text_is_read_apart() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, STORY, |row| if row < 7 { (72.0, 312.0) } else { COLUMN });
    page.set(324.0, 690.0, 8.0, BODY, "Table 2.1. Boats and lamps.");
    page.rule(324.0, 450.0, 683.0);
    for (row, cells) in
        [["Pier", "Boats", "Oil"], ["North", "12", "0.40"], ["South", "7", "0.05"], ["Mill", "31", "0.01"], ["Ferry", "2", "0.12"]].iter().enumerate()
    {
        for (left, cell) in [326.0, 382.0, 420.0].into_iter().zip(cells) {
            page.set(left, 673.0 - row as f32 * 10.5, 8.0, BODY, cell);
        }
    }
    page.rule(324.0, 450.0, 669.0);
    // So low that the letters of the line under the table reach over it.
    page.rule(324.0, 450.0, 611.0);
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
    assert_eq!(texts_of(&page.clean(), BlockKind::Table), ["Pier | Boats | Oil\nNorth | 12 | 0.40\nSouth | 7 | 0.05\nMill | 31 | 0.01\nFerry | 2 | 0.12"]);
}

/// Its caption is a long line in the typeface and size of the text.
#[test]
fn a_drawn_table_with_a_caption_in_the_type_of_the_text_is_read_apart() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, STORY, |row| if row < 7 { (72.0, 282.0) } else { COLUMN });
    page.legend(300.0, 688.0, Look::Grid);
    let caption = "Table 5.4 What the keeper counts";
    page.set(300.0, 628.0, BODY_SIZE, "TimesNewRomanPS-ItalicMT", caption);
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
    assert!(read.iter().any(|(kind, text)| *kind == BlockKind::Caption && text == caption), "{read:#?}");
}

/// Facts in the typeface and size of the text itself, with a bold title.
#[test]
fn a_block_in_the_type_of_the_text_is_told_by_its_place() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let under = page.wrap(690.0, STORY, |row| if row < 6 { (72.0, 310.0) } else { COLUMN });
    page.set(330.0, 690.0, BODY_SIZE, "TimesNewRomanPS-BoldMT", "Key figures");
    for (row, (name, value)) in [("Length", "212 m"), ("Boats", "52"), ("Lamps", "9"), ("Oldest wall", "1874")].into_iter().enumerate() {
        page.set(330.0, 675.0 - row as f32 * 14.5, BODY_SIZE, BODY, name);
        page.set(400.0, 675.0 - row as f32 * 14.5, BODY_SIZE, BODY, value);
    }
    page.lines(72.0, under - PITCH, &PROSE);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
}

#[test]
fn two_blocks_on_a_page_stand_each_beside_its_own_paragraph() {
    let mut page = Sheets::new();
    let first = page.wrap(750.0, STORY, |row| if row < 6 { (196.0, 450.0) } else { COLUMN });
    page.legend(72.0, 749.0, Look::Swatches);
    page.lines(72.0, first - PITCH, &PROSE);
    let second = first - 6.0 * PITCH;
    page.wrap(second, STORY, |row| if row < 6 { (72.0, 326.0) } else { COLUMN });
    page.legend(340.0, second - 1.0, Look::Plain);
    let read = blocks(&page.clean());
    assert_eq!(read.iter().filter(|(_, text)| text == STORY).count(), 2, "{read:#?}");
    assert_eq!(read.iter().filter(|(kind, _)| *kind == BlockKind::Table).count(), 2, "{read:#?}");
}

/// The last column of a table holds sentences too: each name stands where one starts, and no sentence goes on over the table's end.
#[test]
fn a_table_with_sentences_under_a_paragraph_stays_a_table() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.set(72.0, 690.0, BODY_SIZE, LABEL, "Tool");
    page.set(180.0, 690.0, BODY_SIZE, LABEL, "What it is for");
    let rows = [
        ("Wrench", "Opens the valves on the pier", "and closes them in winter."),
        ("Lamp", "Shows the way to the boats", "that come late."),
        ("Bell", "Rings in fog", "once for each boat."),
    ];
    for (row, (name, upper, lower)) in rows.into_iter().enumerate() {
        let baseline = 674.0 - row as f32 * 28.0;
        page.set(72.0, baseline, BODY_SIZE, LABEL, name);
        page.lines(180.0, baseline, &[upper, lower]);
    }
    page.lines(72.0, 580.0, &PROSE);
    let cleaned = page.clean();
    let expected = "Tool | What it is for\nWrench | Opens the valves on the pier and closes them in winter.\nLamp | Shows the way to the boats that come late.\nBell | Rings in fog once for each boat.";
    assert_eq!(texts_of(&cleaned, BlockKind::Table), [expected]);
}

/// The same with cells that start in lowercase, in the typeface of the text, and names between the lines of their cells.
#[test]
fn a_table_in_the_type_of_the_text_stays_a_table() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let rows: [(&str, &str, f32, &[&str]); 4] = [
        ("Kind", "Lamp", 690.0, &["What can change"]),
        ("Harbour", "Copper (12)", 676.0, &["colour of the light"]),
        ("", "Silver (14)", 657.0, &["height of the pole above the water in the whole", "harbour"]),
        ("", "Marble (19)", 638.0, &["weight"]),
    ];
    for (name, lamp, y, change) in rows {
        if !name.is_empty() {
            page.set(72.0, y, BODY_SIZE, BODY, name);
        }
        page.set(120.0, y, BODY_SIZE, BODY, lamp);
        page.lines(230.0, y + (change.len() - 1) as f32 * 6.0, change);
    }
    page.lines(72.0, 610.0, &PROSE);
    let read = blocks(&page.clean());
    assert!(read.len() <= 4 && read.iter().any(|(kind, text)| *kind == BlockKind::Table && text.contains("Copper") && text.contains("colour")), "{read:#?}");
}

// ---- notes that look like the items of a list ----

/// Two pages of text with marks, and at the foot of the first the notes, each `mark` with its text, `size` points large.
fn pages_with_notes(marks: [&str; 2], starts: [&str; 2], size: f32) -> CleanedDocument {
    let mut pages = Sheets::new();
    let mut baseline = pages.lines(72.0, 750.0, &PROSE);
    for mark in marks {
        let end = pages.set(72.0, baseline, BODY_SIZE, BODY, "The lamps came from the old mill.");
        pages.set(end + 0.5, baseline + 4.0, 6.0, BODY, mark);
        pages.set(end + 6.0, baseline, BODY_SIZE, BODY, "The bell came later, and so did the boats that");
        baseline = pages.lines(72.0, baseline - PITCH, &["the harbour is known for."]);
    }
    pages.lines(72.0, baseline, &["In the summer the keeper opens the gate at five and closes it when the last visitor is"]);
    for (row, (start, text)) in starts.iter().zip(["The mill burned down in the year after.", "Nobody knows who built it."]).enumerate() {
        pages.set(72.0, 80.0 - row as f32 * 11.0, size, BODY, &format!("{start} {text}"));
    }
    pages.page();
    pages.lines(72.0, 750.0, &["gone, which can be late.", PROSE[0], PROSE[1], PROSE[2], PROSE[3]]);
    pages.clean()
}

#[test]
fn notes_with_a_bracket_or_a_letter_are_footnotes_and_cut_no_sentence_over_the_page() {
    for (marks, starts, shown) in [
        (["1", "2"], ["1)", "2)"], ["¹", "²"]),
        (["a", "b"], ["a.", "b."], ["ᵃ", "ᵇ"]),
        (["a", "b"], ["(a)", "(b)"], ["ᵃ", "ᵇ"]),
        (["i", "ii"], ["i)", "ii)"], ["ⁱ", "ⁱⁱ"]),
    ] {
        // Small, and hardly smaller than the text.
        for size in [8.0, 9.2] {
            let cleaned = pages_with_notes(marks, starts, size);
            let notes = [format!("{} The mill burned down in the year after.", shown[0]), format!("{} Nobody knows who built it.", shown[1])];
            assert_eq!(texts_of(&cleaned, BlockKind::Footnote), notes, "{starts:?} in {size}");
            let read = blocks(&cleaned);
            assert!(read.iter().any(|(_, text)| text.contains("when the last visitor is gone, which")), "{starts:?} in {size}: {read:#?}");
            assert!(read.iter().any(|(_, text)| text.contains(&format!("mill.{}", shown[0]))), "the mark is shown small: {read:#?}");
        }
    }
}

/// Word numbers its notes like this when they have letters: raised in the note too, without a sign after it. Small letters that no mark of the
/// text names are no notes.
#[test]
fn notes_with_a_raised_letter_are_footnotes_and_cut_no_sentence_over_the_page() {
    for (marks, shown) in [(["a", "b"], ["ᵃ", "ᵇ"]), (["i", "ii"], ["ⁱ", "ⁱⁱ"])] {
        for size in [8.0, 9.2] {
            // A small roman number is raised in front of the notes at the end of a chapter too.
            for is_marked in [true, marks[0] == "i"] {
                let mut pages = Sheets::new();
                let mut baseline = pages.lines(72.0, 750.0, &PROSE);
                for mark in marks {
                    let end = pages.set(72.0, baseline, BODY_SIZE, BODY, "The lamps came from the old mill.");
                    if is_marked {
                        pages.set(end + 0.5, baseline + 4.0, 6.0, BODY, mark);
                    }
                    baseline = pages.lines(72.0, baseline - PITCH, &["The bell came later, and so did the boats that the harbour is known for."]);
                }
                pages.lines(72.0, baseline, &["In the summer the keeper opens the gate at five and closes it when the last visitor is"]);
                for (row, (mark, text)) in marks.iter().zip(["The mill burned down in the year after.", "Nobody knows who built it."]).enumerate() {
                    let end = pages.set(72.0, 83.0 - row as f32 * 11.0, 5.0, BODY, mark);
                    pages.set(end + 1.0, 80.0 - row as f32 * 11.0, size, BODY, text);
                }
                pages.page();
                pages.lines(72.0, 750.0, &["gone, which can be late.", PROSE[0], PROSE[1], PROSE[2], PROSE[3]]);
                let cleaned = pages.clean();
                let notes = texts_of(&cleaned, BlockKind::Footnote);
                if is_marked {
                    let expected = [format!("{} The mill burned down in the year after.", shown[0]), format!("{} Nobody knows who built it.", shown[1])];
                    assert_eq!(notes, expected, "in {size}");
                    let read = blocks(&cleaned);
                    assert!(read.iter().any(|(_, text)| text.contains("when the last visitor is gone, which")), "in {size}: {read:#?}");
                    assert!(cleaned.blocks.iter().flat_map(|block| &block.spans).all(|span| !span.spoken || !span.text.contains(shown[0])));
                } else {
                    assert!(notes.is_empty(), "in {size}: {notes:?}");
                }
            }
        }
    }
}

/// A list at the foot of a page, also in small type, and also when the text has a mark with one of its numbers.
#[test]
fn a_list_at_the_foot_of_a_page_stays_a_list() {
    for size in [8.0, 9.2, BODY_SIZE] {
        for starts in [["1)", "2)", "3)"], ["a.", "b.", "c."]] {
            for mark in ["", "1", "a"] {
                let mut page = Sheets::new();
                page.lines(72.0, 750.0, &PROSE);
                let end = page.set(72.0, 690.0, BODY_SIZE, BODY, "Before the first frost he has three things to do.");
                if !mark.is_empty() {
                    page.set(end + 0.5, 694.0, 6.0, BODY, mark);
                }
                for (row, (start, text)) in starts.iter().zip(["empty the outer taps,", "cover the boats, and", "test the bell."]).enumerate() {
                    page.set(72.0, 90.0 - row as f32 * 12.0, size, BODY, &format!("{start} {text}"));
                }
                let cleaned = page.clean();
                assert_eq!(texts_of(&cleaned, BlockKind::ListItem).len(), 3, "{starts:?} in {size}, mark {mark:?}: {:#?}", blocks(&cleaned));
                assert!(texts_of(&cleaned, BlockKind::Footnote).is_empty());
            }
        }
    }
}

// ---- rows and listings ----

/// Names and cells of two lines, with more room between the rows than between their lines: the second line of a row goes on in
/// lowercase in one of its cells.
#[test]
fn a_row_whose_name_and_cells_all_have_two_lines_is_one_row() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    let rows = [
        (["Harbour Office and", "Lights (HOL)"], ["Creates and keeps the rules for", "every light on the coast"], "www.hol.example"),
        (["Pilots and", "Keepers (PK)"], ["Decides who may steer a ship in", "the river"], "www.pk.example"),
        (["Lifeboat Service", ""], ["Rows out in any weather", ""], "www.boats.example"),
    ];
    for (row, (name, purpose, site)) in rows.iter().enumerate() {
        for line in 0..2 {
            let baseline = 680.0 - row as f32 * 34.0 - line as f32 * 11.0;
            for (left, text) in [(72.0, name[line]), (190.0, purpose[line]), (360.0, if line == 0 { site } else { "" })] {
                if !text.is_empty() {
                    page.set(left, baseline, 9.0, "ArialMT", text);
                }
            }
        }
    }
    page.lines(72.0, 540.0, &PROSE);
    let expected = "Harbour Office and Lights (HOL) | Creates and keeps the rules for every light on the coast | www.hol.example\n\
        Pilots and Keepers (PK) | Decides who may steer a ship in the river | www.pk.example\n\
        Lifeboat Service | Rows out in any weather | www.boats.example";
    assert_eq!(texts_of(&page.clean(), BlockKind::Table), [expected]);
}

/// The map of a book's goals: numbers like those of clauses, but a third column says where each goal is met.
#[test]
fn numbered_goals_with_a_third_column_are_a_table_and_clauses_are_not() {
    let sheet = |with_chapters: bool| {
        let mut page = Sheets::new();
        page.lines(72.0, 750.0, &PROSE);
        for (row, goal) in ["Name the parts of a lamp.", "Trim the wick at dusk.", "Ring the bell in fog.", "Write the book of the boats."].iter().enumerate() {
            let baseline = 680.0 - row as f32 * 18.0;
            page.set(72.0, baseline, BODY_SIZE, BODY, &format!("1.{}", row + 1));
            page.set(130.0, baseline, BODY_SIZE, BODY, goal);
            if with_chapters {
                page.set(330.0, baseline, BODY_SIZE, BODY, &format!("{}", row + 3));
            }
        }
        page.lines(72.0, 580.0, &PROSE);
        page.clean()
    };
    assert_eq!(texts_of(&sheet(true), BlockKind::Table).len(), 1);
    let clauses = sheet(false);
    assert!(texts_of(&clauses, BlockKind::Table).is_empty(), "{:#?}", blocks(&clauses));
}

/// A name so long that it runs into the column of the values, over and under the rows that the white space tells.
#[test]
fn lines_set_like_the_rows_of_a_table_right_over_and_under_it_are_rows() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    page.set(72.0, 690.0, 9.0, BODY, "Boats seen from the old tower = 1400");
    for (row, (name, value)) in [("Lamps lit", "= 9"), ("Bells rung", "= 41"), ("Nets mended", "= 7"), ("Letters", "= 12"), ("Fish", "= 3")].iter().enumerate()
    {
        page.set(72.0, 679.0 - row as f32 * 11.0, 9.0, BODY, name);
        page.set(170.0, 679.0 - row as f32 * 11.0, 9.0, BODY, value);
    }
    page.set(72.0, 624.0, 9.0, BODY, "Visitors who came without a boat = 0");
    page.set(72.0, 594.0, 9.0, BODY, "What the keeper counts in a year");
    page.lines(72.0, 560.0, &PROSE);
    let cleaned = page.clean();
    let tables = texts_of(&cleaned, BlockKind::Table);
    assert_eq!(tables.len(), 1);
    assert!(tables[0].starts_with("Boats seen from") && tables[0].ends_with("without a boat = 0"), "{tables:?}");
}

/// In the type and pitch of the rows, with no space between: the last line of a paragraph starts where the rows do.
#[test]
fn a_short_line_of_a_paragraph_right_over_or_under_a_table_is_no_row() {
    let rows = |page: &mut Sheets, top: f32| {
        for (row, cells) in [["Lamp", "Oil", "Hours"], ["North", "3", "12"], ["South", "7", "9"], ["Mill", "31", "14"], ["Ferry", "2", "8"]].iter().enumerate()
        {
            for (text, left) in cells.iter().zip([72.0, 170.0, 260.0]) {
                page.set(left, top - row as f32 * PITCH, BODY_SIZE, BODY, text);
            }
        }
        top - 5.0 * PITCH
    };
    let paragraph = |last: &str| format!("In the winter the ice breaks some of the lines, and the men look for the lamps that {last}");
    for last in ["are kept by two men:", "North and South keep."] {
        let mut page = Sheets::new();
        let under = page.lines(72.0, 750.0, &PROSE);
        let first = paragraph("");
        let top = page.lines(72.0, under - 6.0, &[first.trim(), last]);
        let under = rows(&mut page, top);
        page.lines(72.0, under - PITCH, &PROSE);
        let read = blocks(&page.clean());
        assert!(read.iter().any(|(kind, text)| *kind == BlockKind::Paragraph && *text == paragraph(last)), "{read:#?}");
        assert!(read.iter().any(|(kind, text)| *kind == BlockKind::Table && text.starts_with("Lamp | Oil | Hours")), "{read:#?}");
    }
    let mut page = Sheets::new();
    let under = page.lines(72.0, 750.0, &PROSE);
    page.set(72.0, under - PITCH, BODY_SIZE, BODY, "Table 3. Lamps of the harbour");
    let under = rows(&mut page, under - 2.0 * PITCH);
    page.lines(72.0, under, &["The rest is in the book of", "John and the keeper, who", "has written it by hand since", "the first ship came."]);
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(kind, text)| *kind == BlockKind::Caption && text == "Table 3. Lamps of the harbour"), "{read:#?}");
    assert!(read.iter().any(|(kind, text)| *kind == BlockKind::Paragraph && text.starts_with("The rest is in the book of")), "{read:#?}");
}

/// What a command prints goes on at the top of the next page, without a prompt there.
#[test]
fn a_session_goes_on_over_the_page_end() {
    let mut pages = Sheets::new();
    pages.lines(72.0, 750.0, &PROSE);
    let print = |pages: &mut Sheets, top: f32, lines: &[&str]| {
        for (row, line) in lines.iter().enumerate() {
            pages.set(72.0, top - row as f32 * 11.0, 9.0, "ArialMT", line);
        }
    };
    print(&mut pages, 90.0, &["tower#show lamps", "Lamp 1 is burning since four", "Lamp 2 has no oil"]);
    pages.page();
    print(&mut pages, 750.0, &["Lamp 3 is burning since five", "Three lamps, one fault"]);
    pages.lines(72.0, 700.0, &PROSE);
    let cleaned = pages.clean();
    let code = texts_of(&cleaned, BlockKind::Code);
    assert_eq!(code.len(), 1, "{:#?}", blocks(&cleaned));
    assert!(code[0].starts_with("tower#show") && code[0].ends_with("one fault"), "{code:?}");
    assert_eq!(texts_of(&cleaned, BlockKind::Paragraph).len(), 2);
}

/// Short names of routers, folders with a space, and rows of cells between the other lines of what a command prints.
#[test]
fn prompts_of_many_shells_start_a_session_that_goes_on_after_rows_of_cells() {
    for prompt in ["R1#show lamps", "S2(config-if)#light 4", "C:\\Users\\Old Keeper>lamps", "C:\\ >lamps", "netsh interface ipv4>show lamps"] {
        let mut page = Sheets::new();
        page.lines(72.0, 750.0, &PROSE);
        page.set(72.0, 690.0, 9.0, "ArialMT", prompt);
        for (row, (name, state)) in [("Quay", "burning"), ("Pier", "out")].iter().enumerate() {
            page.set(72.0, 679.0 - row as f32 * 11.0, 9.0, "ArialMT", name);
            page.set(160.0, 679.0 - row as f32 * 11.0, 9.0, "ArialMT", state);
        }
        page.set(72.0, 657.0, 9.0, "ArialMT", "Two lamps, one fault");
        page.lines(72.0, 630.0, &PROSE);
        let cleaned = page.clean();
        assert_eq!(texts_of(&cleaned, BlockKind::Paragraph).len(), 2, "{prompt}: {:#?}", blocks(&cleaned));
    }
}

/// Thousands of dots are two clouds, not one drawing over the whole page with the text between them inside.
#[test]
fn thousands_of_drawn_pieces_are_grouped_by_their_place() {
    let mut page = Sheets::new();
    page.lines(72.0, 750.0, &PROSE);
    for (bottom, caption) in [(500.0, "Figure 5.1 The houses"), (200.0, "Figure 5.2 The boats")] {
        for index in 0..4_000_usize {
            let (left, up) = ((index * 7_919 % 370) as f32, (index * 104_729 % 150) as f32);
            page.shape(GraphicKind::Straight, 72.0 + left, bottom + up, 74.0 + left, bottom + 2.0 + up);
        }
        page.set(72.0, bottom - 14.0, 8.0, LABEL, caption);
        page.lines(72.0, bottom - 50.0, &PROSE);
    }
    let cleaned = page.clean();
    let figures: Vec<BoundingBox> = cleaned.blocks.iter().filter_map(|block| block.figure).map(|figure| figure.bbox).collect();
    assert_eq!(figures.len(), 2, "{figures:?}");
    assert!(figures.iter().all(|figure| figure.height() > 145.0 && figure.height() < 160.0), "{figures:?}");
    assert_eq!(texts_of(&cleaned, BlockKind::Paragraph).len(), 3);
}
