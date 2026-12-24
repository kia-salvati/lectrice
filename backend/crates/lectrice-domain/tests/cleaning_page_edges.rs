//! Blocks of a book that stand where its layout put them and not where the sentence is: tables, listings, boxes and pictures at the edge of a
//! page, photos in the margin, and the points and remarks beside questions and chronicles. Set in invented text, see `layout_sheets`.

use lectrice_domain::{BlockKind, GraphicKind};

mod layout_sheets;

use layout_sheets::{BODY, BODY_SIZE, COLUMN, LABEL, PITCH, PROSE, STORY, Sheets, blocks, texts_of};

const LEFT: f32 = COLUMN.0;
const PHOTO: GraphicKind = GraphicKind::Image { fingerprint: 7 };
const SMALL: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    RuledTable,
    Grid,
    /// Rows without any line.
    Rows,
    Listing,
    /// A frame around a title and its text.
    Framed,
    /// A title and its text in smaller type, without a frame.
    SmallText,
    Picture,
    /// A picture with words that nothing tells to be a caption.
    PictureWithWords,
}

const LOOKS: [Look; 8] = [Look::RuledTable, Look::Grid, Look::Rows, Look::Listing, Look::Framed, Look::SmallText, Look::Picture, Look::PictureWithWords];
/// The first paragraph of a page; no line of it stands twice in a document.
const OPENING: [&str; 2] = [
    "Nobody in the village remembers who built the harbour, but everybody knows who has",
    "repaired it, for their names are cut into the stones of the longest pier.",
];
const ROWS: [[&str; 2]; 4] = [["Place", "Boats"], ["Old pier", "7 boats"], ["Fish dock", "31 boats"], ["Ferry slip", "2 boats"]];
const CODE: [&str; 3] = ["for boat in harbour {", "    if boat.is_home() { count += 1; }", "}"];
const NOTE: [&str; 2] = ["Never leave the lamp alone while it burns. Take", "the second key with you."];

impl Sheets {
    /// A block about 90 points high whose first line stands at `top`; its caption over or under it.
    fn block(&mut self, look: Look, top: f32, is_caption_over: bool) {
        let caption = match look {
            Look::RuledTable | Look::Grid | Look::Rows => "Table 2.4: The boats of the harbour",
            Look::Listing => "Listing 3. Counting the boats",
            Look::Picture => "Figure 7. The harbour in winter",
            Look::PictureWithWords => "The harbour in winter",
            Look::Framed | Look::SmallText => "",
        };
        let (first, caption_at) = if is_caption_over { (top - 16.0, top) } else { (top, top - 70.0) };
        if !caption.is_empty() {
            self.set(LEFT, caption_at, SMALL, LABEL, caption);
        }
        match look {
            Look::RuledTable | Look::Grid | Look::Rows => {
                for (row, cells) in ROWS.iter().enumerate() {
                    let baseline = first - row as f32 * 14.0;
                    for (cell, left) in cells.iter().zip([LEFT + 4.0, LEFT + 120.0]) {
                        self.set(left, baseline, SMALL, "ArialMT", cell);
                        if look == Look::Grid {
                            self.shape(GraphicKind::Straight, left - 4.0, baseline - 4.0, left + 112.0, baseline + 10.0);
                        }
                    }
                }
                if look == Look::RuledTable {
                    [10.0, -4.0, -46.0].iter().for_each(|from| self.rule(LEFT, LEFT + 240.0, first + from));
                }
            }
            Look::Listing => CODE.iter().enumerate().for_each(|(row, line)| {
                self.set(LEFT, first - row as f32 * 10.0, SMALL, "CourierNewPSMT", line);
            }),
            Look::Framed | Look::SmallText => {
                self.set(LEFT + 8.0, first, SMALL, LABEL, "Keep in mind");
                for (row, line) in NOTE.iter().enumerate() {
                    self.set(LEFT + 8.0, first - 12.0 - row as f32 * 10.0, SMALL, "ArialMT", line);
                }
                if look == Look::Framed {
                    self.shape(GraphicKind::Shape, LEFT, first - 30.0, COLUMN.1, first + 14.0);
                }
            }
            Look::Picture | Look::PictureWithWords => self.shape(PHOTO, LEFT, first - 56.0, LEFT + 200.0, first + 4.0),
        }
    }

    /// The story, its first lines at `baseline` and the others from `next` on, where `turn` led to.
    fn story_over_an_edge(&mut self, baseline: f32, turn: impl FnOnce(&mut Self), next: f32) {
        let mut lines = Sheets::new();
        lines.wrap(0.0, STORY, |_| COLUMN);
        let lines: Vec<String> = lines.content.runs.into_iter().map(|run| run.text).collect();
        let (over, under) = lines.split_at(3);
        self.lines(LEFT, baseline, &over.iter().map(String::as_str).collect::<Vec<_>>());
        turn(self);
        let end = self.lines(LEFT, next, &under.iter().map(String::as_str).collect::<Vec<_>>());
        self.lines(LEFT, end - PITCH, &PROSE);
    }
}

/// The story is whole, and what stands at the edge comes after it, together and in its own order.
fn assert_story_is_whole(pages: &Sheets, blocks_between: usize, layout: &str) {
    let read = blocks(&pages.clean());
    let story = read.iter().position(|(_, text)| text == STORY).unwrap_or_else(|| panic!("{layout}: {read:#?}"));
    let after = read.iter().rposition(|(_, text)| *text == PROSE.join(" ")).unwrap_or_else(|| panic!("{layout}: {read:#?}"));
    assert!(after > story + blocks_between, "{layout}: {read:#?}");
}

#[test]
fn a_block_at_the_edge_of_a_page_cuts_no_sentence() {
    for look in LOOKS {
        for is_caption_over in [true, false] {
            for at_the_top in [true, false] {
                let mut pages = Sheets::new();
                pages.lines(LEFT, 750.0, &OPENING);
                let (last_lines, first_line) = if at_the_top { (84.0, 640.0) } else { (230.0, 750.0) };
                let turn = |pages: &mut Sheets| {
                    if !at_the_top {
                        pages.block(look, 170.0, is_caption_over);
                    }
                    pages.page();
                    if at_the_top {
                        pages.block(look, 750.0, is_caption_over);
                    }
                };
                pages.story_over_an_edge(last_lines, turn, first_line);
                assert_story_is_whole(&pages, 1, &format!("{look:?}, caption over it: {is_caption_over}, top: {at_the_top}"));
            }
        }
    }
}

#[test]
fn blocks_on_both_sides_of_the_edge_and_on_pages_between_cut_no_sentence() {
    for pages_between in 0..3 {
        let mut pages = Sheets::new();
        pages.lines(LEFT, 750.0, &OPENING);
        let turn = |pages: &mut Sheets| {
            pages.block(Look::Grid, 170.0, true);
            for _ in 0..pages_between {
                pages.page();
                pages.block(Look::RuledTable, 750.0, true);
                pages.block(Look::Listing, 400.0, false);
            }
            pages.page();
            pages.block(Look::Picture, 750.0, false);
        };
        pages.story_over_an_edge(230.0, turn, 640.0);
        assert_story_is_whole(&pages, 3 + 3 * pages_between, &format!("{pages_between} pages between"));
    }
}

/// A line can start with a name in the middle of a sentence. After a full stop, also one before the mark of a note, it starts a paragraph.
#[test]
fn a_capital_after_a_block_goes_on_with_a_sentence_and_not_after_one() {
    let over = "The letter came with the last boat of the year, and the keeper read it aloud to the";
    let end = "The letter came with the last boat of the year, and the keeper read it to all there.";
    let under = "Morgans, who had waited for it since the storm of the last winter and then forgot it.";
    for (last_line, mark, is_one) in [(over, "", true), (end, "", false), (end, "1", false)] {
        let mut pages = Sheets::new();
        pages.lines(LEFT, 750.0, &OPENING);
        let right = pages.set(LEFT, 84.0, BODY_SIZE, BODY, last_line);
        pages.set(right + 0.3, 88.0, 6.0, BODY, mark);
        pages.page();
        pages.block(Look::Grid, 750.0, true);
        let next = pages.lines(LEFT, 640.0, &[under]);
        pages.lines(LEFT, next - PITCH, &PROSE);
        let read = blocks(&pages.clean());
        assert_eq!(read.iter().any(|(_, text)| *text == format!("{last_line} {under}")), is_one, "{last_line}{mark}: {read:#?}");
        assert_eq!(read.iter().any(|(_, text)| text == under), !is_one, "{last_line}{mark}: {read:#?}");
    }
}

/// The left column ends in the middle of a sentence; the right one begins with a table.
#[test]
fn a_captioned_table_at_the_top_of_the_next_column_cuts_no_sentence() {
    let mut page = Sheets::new();
    let column = |left: f32| move |_: usize| (left, left + 220.0);
    let under = page.wrap(750.0, &PROSE.join(" "), column(LEFT));
    let mut story = Sheets::new();
    story.wrap(0.0, STORY, column(LEFT));
    let lines: Vec<String> = story.content.runs.into_iter().map(|run| run.text).collect();
    let (left, right) = lines.split_at(7);
    page.lines(LEFT, under - PITCH, &left.iter().map(String::as_str).collect::<Vec<_>>());
    page.set(320.0, 750.0, SMALL, LABEL, "Table 2.4: The boats of the harbour");
    [744.0, 730.0, 688.0].iter().for_each(|y| page.rule(320.0, 540.0, *y));
    for (row, cells) in ROWS.iter().enumerate() {
        cells.iter().zip([324.0, 440.0]).for_each(|(cell, left)| {
            page.set(left, 734.0 - row as f32 * 14.0, SMALL, "ArialMT", cell);
        });
    }
    let under = page.lines(320.0, 660.0, &right.iter().map(String::as_str).collect::<Vec<_>>());
    page.wrap(under - PITCH, &PROSE.join(" "), column(320.0));
    let read = blocks(&page.clean());
    assert!(read.iter().any(|(_, text)| text == STORY), "{read:#?}");
    let caption = read.iter().position(|(kind, _)| *kind == BlockKind::Caption).expect("a caption");
    assert_eq!(read[caption + 1].0, BlockKind::Table, "{read:#?}");
}

/// The second line of a caption in the type of the text starts in lowercase like the rest of the sentence.
#[test]
fn a_caption_of_two_lines_in_the_type_of_the_text_stays_whole() {
    let mut pages = Sheets::new();
    pages.lines(LEFT, 750.0, &OPENING);
    let turn = |pages: &mut Sheets| {
        pages.page();
        pages.lines(
            LEFT,
            750.0,
            &["Table 2.4: The boats of the harbour, counted by the keeper on the last evening of", "the year and by his wife on the first."],
        );
        pages.block(Look::Grid, 710.0, true);
        pages.content.runs.retain(|run| !(run.pdf_page == 2 && run.font_name == LABEL));
    };
    pages.story_over_an_edge(84.0, turn, 610.0);
    assert_story_is_whole(&pages, 2, "caption in the type of the text");
}

/// The writer leads to a listing or a quotation and goes on with his sentence after it.
#[test]
fn a_listing_that_the_sentence_leads_to_stays_in_its_place() {
    for (look, lead) in [(Look::Listing, "He wrote this into his book"), (Look::SmallText, "The first page of the book says")] {
        let mut pages = Sheets::new();
        pages.lines(LEFT, 750.0, &OPENING);
        pages.lines(LEFT, 84.0, &[lead]);
        pages.page();
        pages.block(look, 750.0, true);
        pages.content.runs.retain(|run| !run.text.starts_with("Listing"));
        pages.lines(LEFT, 640.0, &["and never read it again."]);
        pages.lines(LEFT, 610.0, &PROSE);
        let read = blocks(&pages.clean());
        let place = |start: &str| read.iter().position(|(_, text)| text.starts_with(start)).unwrap_or_else(|| panic!("{start}: {read:#?}"));
        assert_eq!(place("and never read"), read.len() - 2, "{look:?}: {read:#?}");
        assert!(place(lead) < read.len() - 3, "{look:?}: {read:#?}");
    }
}

/// T14-1: a block in the middle of a page, under some lines of the story that `last` ends and over the others.
fn block_in_mid_page(look: Look, is_caption_over: bool, last: &str) -> Vec<(BlockKind, String)> {
    let mut page = Sheets::new();
    page.lines(LEFT, 750.0, &OPENING);
    let next = page.lines(LEFT, 700.0, &[PROSE[0], PROSE[1], last]);
    page.block(look, next - 12.0, is_caption_over);
    page.lines(LEFT, next - 116.0, &["and he has written in his book, and he does not sleep before the last one has come", "home."]);
    page.lines(LEFT, next - 158.0, &PROSE);
    blocks(&page.clean())
}

const FULL_LINE: &str = "bell. When the fog is thick he rings the bell as well, once for each boat that he";
const SHORT_LINE: &str = "bell. When the fog is thick he rings the bell once for each boat";

#[test]
fn a_block_in_the_middle_of_a_page_cuts_no_sentence() {
    let is_whole = |read: &[(BlockKind, String)], last: &str| read.iter().any(|(_, text)| text.contains(&format!("{last} and he has written in his book")));
    for look in [Look::RuledTable, Look::Grid, Look::Picture] {
        for is_caption_over in [true, false] {
            let read = block_in_mid_page(look, is_caption_over, FULL_LINE);
            assert!(is_whole(&read, FULL_LINE), "{look:?}, caption over it: {is_caption_over}: {read:#?}");
            assert_eq!(read.iter().filter(|(kind, _)| [BlockKind::Table, BlockKind::Figure].contains(kind)).count(), 1);
        }
    }
    for look in [Look::Grid, Look::Picture] {
        let read = block_in_mid_page(look, true, SHORT_LINE);
        assert!(is_whole(&read, SHORT_LINE), "{look:?} with a caption, under a line that is not full: {read:#?}");
    }
}

/// The sentence leads to the block, or ends over it.
#[test]
fn a_block_in_the_middle_of_a_page_stays_where_the_sentence_needs_it() {
    for last in [
        "bell. For each boat that is late the keeper rings it once, and Table 2.4 shows",
        "bell. The boats of the harbour are as follows:",
        "bell. He rings it once for each of the boats below",
    ] {
        let read = block_in_mid_page(Look::Grid, true, last);
        let table = read.iter().position(|(kind, _)| *kind == BlockKind::Table).unwrap();
        assert!(read[..table].iter().any(|(_, text)| text.ends_with(last)), "{read:#?}");
        assert!(read[table..].iter().any(|(_, text)| text.starts_with("and he has written")), "{read:#?}");
    }
    let read = block_in_mid_page(Look::Listing, true, FULL_LINE);
    let code = read.iter().position(|(kind, _)| *kind == BlockKind::Code).unwrap();
    assert!(read[..code].iter().any(|(_, text)| text.ends_with(FULL_LINE)), "a listing: {read:#?}");
}

/// T14-2: a converter put the end of one page of the book and the start of the next on one page, with the running head between them.
#[test]
fn a_running_head_in_the_middle_of_a_page_cuts_no_sentence() {
    const HEAD: &str = "Lamps and Harbours";
    let mut pages = Sheets::new();
    let firsts = [
        OPENING[0],
        PROSE[0],
        "On the last day of the year the keeper counts his candles and writes it down for the",
        "The ferry was late that evening, and nobody had seen its light from the tower or the",
    ];
    for (index, first) in firsts.iter().enumerate() {
        if index > 0 {
            pages.page();
        }
        pages.set(360.0, 770.0, 9.0, "TimesNewRomanPS-ItalicMT", HEAD);
        let next = pages.lines(LEFT, 740.0, &[first]);
        pages.set(360.0, next - 10.0, 9.0, "TimesNewRomanPS-ItalicMT", HEAD);
        pages.lines(LEFT, next - 50.0, &["quay, so that the women had to wait for it with the lamps in their hands."]);
        pages.lines(LEFT, next - 80.0, &["Nobody knew why."]);
    }
    let read = blocks(&pages.clean());
    for first in firsts {
        assert!(read.iter().any(|(_, text)| text.starts_with(first) && text.ends_with("in their hands.")), "{first}: {read:#?}");
    }
}

/// The left and right pages of a book have margins of different widths. A paragraph that is set further in stands as far into the text on both.
#[test]
fn a_paragraph_set_further_in_goes_on_over_a_page_with_another_margin() {
    let over = ["Cork floats hang on the upper rope of the net, one for each yard of it, and they", "keep it upright in the water, so when a boat is late, it"];
    for (under, is_one_paragraph) in [("finds the net again by the floats alone.", true), ("Lamp oil is kept in the cellar of the tower.", false)] {
        let mut pages = Sheets::new();
        let end = pages.lines(LEFT + 6.5, 750.0, &PROSE);
        pages.lines(LEFT + 6.5 + 18.0, end - 6.0, &over);
        pages.page();
        let end = pages.lines(LEFT + 18.0, 750.0, &[under]);
        pages.lines(LEFT, end - 6.0, &OPENING);

        let read = blocks(&pages.clean());

        let whole = format!("{} {under}", over.join(" "));
        assert_eq!(read.iter().any(|(_, text)| *text == whole), is_one_paragraph, "{read:#?}");
    }
}

/// A box of the printed book was cut in two in the middle of a sentence, and the halves stand apart on the page.
#[test]
fn a_sentence_with_a_comma_goes_on_under_a_gap() {
    let over = ["Lamp oil is sold at the quay, the fish hall,"];
    for (under, gap, is_one_paragraph) in [
        ("and in some years also from a boat that lies in the bay.", 36.0, true),
        ("Every keeper buys his own.", 36.0, false),
        ("and in some years also from a boat that lies in the bay.", 90.0, false),
    ] {
        let mut pages = Sheets::new();
        let end = pages.lines(LEFT, 750.0, &OPENING);
        let end = pages.lines(LEFT, end - 6.0, &over) + PITCH;
        let end = pages.lines(LEFT, end - gap, &[under]);
        pages.lines(LEFT, end - 6.0, &PROSE);

        let read = blocks(&pages.clean());

        assert_eq!(read.iter().any(|(_, text)| *text == format!("{} {under}", over[0])), is_one_paragraph, "{under}, {gap}: {read:#?}");
    }
}

/// A block that the sentence leads to fits in such a gap, and stays where it is.
#[test]
fn a_small_table_after_a_comma_keeps_its_place() {
    let mut pages = Sheets::new();
    let last = pages.lines(LEFT, 750.0, &PROSE) - 6.0;
    pages.lines(LEFT, last, &["The boats are counted as Table 2 shows,"]);
    for (row, cells) in ROWS[..2].iter().enumerate() {
        let baseline = last - 19.0 - row as f32 * 12.0;
        for (cell, left) in cells.iter().zip([LEFT, LEFT + 120.0]) {
            pages.set(left + 4.0, baseline, SMALL, "ArialMT", cell);
            pages.shape(GraphicKind::Straight, left, baseline - 3.0, left + 120.0, baseline + 9.0);
        }
    }
    let end = pages.lines(LEFT, last - 46.0, &["and the keeper signs the page."]);
    pages.lines(LEFT, end - 6.0, &OPENING);

    let read = blocks(&pages.clean());

    let kinds: Vec<BlockKind> = read.iter().map(|(kind, _)| *kind).collect();
    use BlockKind::{Paragraph, Table};
    assert_eq!(kinds, [Paragraph, Paragraph, Table, Paragraph, Paragraph], "{read:#?}");
}

const TITLE_SIZE: f32 = 20.0;
/// The lines of large type at the foot of a page, and those at the top of the next one with their sizes.
type PageEnd = (&'static [&'static str], &'static [(&'static str, f32)]);

fn titles_over_a_page_end((foot, top): PageEnd) -> Vec<String> {
    let mut pages = Sheets::new();
    let end = (0..10).fold(750.0, |baseline, _| pages.lines(LEFT, baseline, &PROSE) - 6.0);
    for (row, line) in foot.iter().enumerate() {
        pages.set(LEFT, end - 14.0 - row as f32 * 24.0, TITLE_SIZE, LABEL, line);
    }
    pages.page();
    for (row, (line, size)) in top.iter().enumerate() {
        pages.set(LEFT, 750.0 - row as f32 * 24.0, *size, LABEL, line);
    }
    pages.lines(LEFT, 660.0, &OPENING);
    texts_of(&pages.clean(), BlockKind::Heading)
}

/// The Windows test of 2026-12-24: the last line of a title stood on the next page and was a chapter of its own in the list.
#[test]
fn a_title_cut_by_the_end_of_a_page_is_whole() {
    let cases: [(PageEnd, &str); 3] = [
        // Set in its own narrower measure: the column had room for the next word, the title had not.
        (
            (&["Chapter 7: Lamps and Bells", "of the Older Harbours"], &[("Everywhere", TITLE_SIZE)]),
            "Chapter 7: Lamps and Bells of the Older Harbours Everywhere",
        ),
        (
            (&["Chapter 7: The Lamps of the Older"], &[("Harbours", TITLE_SIZE), ("and Their Keepers", TITLE_SIZE)]),
            "Chapter 7: The Lamps of the Older Harbours and Their Keepers",
        ),
        ((&["Lamps and Bells"], &[("of the harbour", TITLE_SIZE)]), "Lamps and Bells of the harbour"),
    ];
    for (page_end, title) in cases {
        assert_eq!(titles_over_a_page_end(page_end), [title]);
    }
}

#[test]
fn two_titles_at_the_end_of_a_page_and_after_it_stay_two() {
    let cases: [PageEnd; 6] = [
        // The next one has a number of its own.
        (&["Chapter 7: The Lamps of the Older"], &[("Chapter 8: The Bells", TITLE_SIZE)]),
        (&["7 The Lamps of the Older"], &[("8 The Bells", TITLE_SIZE)]),
        (&["7.1 The Lamps of the Older Ports"], &[("7.2 The Bells", TITLE_SIZE)]),
        // There was room for its first word, so the title was over.
        (&["The Lamps"], &[("The Bells", TITLE_SIZE)]),
        (&["Chapter 7: Lamps and Bells of", "the Port"], &[("Oil", TITLE_SIZE)]),
        // A section under its chapter.
        (&["Chapter 7: The Lamps of the Older"], &[("Wicks", 14.0)]),
    ];
    for (foot, top) in cases {
        assert_eq!(titles_over_a_page_end((foot, top)), [foot.join(" "), top[0].0.to_string()]);
    }
}

/// The points after a question say that it is over.
#[test]
fn a_question_with_points_at_the_foot_of_a_page_doesnt_run_into_the_next_one() {
    let question = "What does the keeper do first when the fog comes in and the last boats are out?";
    let mut pages = Sheets::new();
    pages.lines(LEFT, 750.0, &OPENING);
    for (page, baselines) in [[300.0, 90.0], [740.0, 600.0]].into_iter().enumerate() {
        if page > 0 {
            pages.page();
        }
        for (index, baseline) in baselines.into_iter().enumerate() {
            pages.lines(LEFT, baseline, &[&format!("{} {question}", page * 2 + index + 1)]);
            pages.set(500.0, baseline, BODY_SIZE, BODY, "[2]");
        }
    }
    let read = blocks(&pages.clean());
    assert_eq!(read.iter().filter(|(_, text)| text.contains(question)).count(), 4, "{read:#?}");
}

// ---- photos in the margin ----

/// Three paragraphs in a narrow column; returns the first baseline of each.
fn narrow_page(sheets: &mut Sheets, left: f32) -> Vec<f32> {
    let mut baseline = 740.0;
    (0..3)
        .map(|_| {
            let top = baseline;
            baseline = sheets.wrap(top, STORY, |_| (left, left + 330.0)) - PITCH;
            top
        })
        .collect()
}

#[test]
fn photos_in_the_margin_stand_with_their_words_beside_their_paragraphs() {
    for captions in [["The old tower", "The keeper"], ["Figure 1. The old tower", "Figure 2. The keeper"], ["", ""]] {
        for on_the_left in [false, true] {
            for lower in [0.0, 2.0] {
                let mut page = Sheets::new();
                let (text_left, photo_left) = if on_the_left { (200.0, 72.0) } else { (72.0, 420.0) };
                let tops = narrow_page(&mut page, text_left);
                for (caption, top) in captions.iter().zip(&tops[1..]) {
                    let top = top + 7.0 - lower * PITCH;
                    page.shape(PHOTO, photo_left, top - 70.0, photo_left + 110.0, top);
                    if !caption.is_empty() {
                        page.set(photo_left, top - 80.0, SMALL, "ArialMT", caption);
                    }
                }
                let read = blocks(&page.clean());
                let layout = format!("{captions:?}, left: {on_the_left}, {lower} lines lower: {read:#?}");
                assert_eq!(read.iter().filter(|(_, text)| text == STORY).count(), 3, "{layout}");
                let photos: Vec<usize> = (0..read.len()).filter(|index| read[*index].0 == BlockKind::Figure).collect();
                // One paragraph stands between the first photo and the second.
                let between = read[photos[0]..photos[1]].iter().filter(|(_, text)| text == STORY).count();
                assert_eq!((photos.len(), between), (2, 1), "{layout}");
                assert!(read[..photos[0]].iter().any(|(_, text)| text == STORY), "{layout}");
                for (photo, caption) in photos.iter().zip(captions) {
                    // Words close to a picture can be a part of it, and are seen there.
                    let own = read.iter().position(|(_, text)| text == caption);
                    assert!(caption.is_empty() || own.is_none_or(|own| own == photo + 1), "{layout}");
                }
                assert!(texts_of(&page.clean(), BlockKind::Footnote).is_empty(), "{layout}");
            }
        }
    }
}

/// The items of a list start further in than the text around them. The captions have three lines, set like labels.
#[test]
fn drawings_in_the_margin_beside_a_list_keep_their_captions() {
    let items = ["Trim the wick before dusk.", "Count the boats that are at sea.", "Write the names into the book.", "Ring the bell when the fog comes."];
    let mut page = Sheets::new();
    let mut baseline = page.wrap(740.0, STORY, |_| (72.0, 402.0)) - PITCH;
    let draw = |page: &mut Sheets, top: f32, number: usize| {
        for part in 0..4 {
            page.shape(GraphicKind::Shape, 420.0 + part as f32 * 25.0, top - 60.0, 455.0 + part as f32 * 25.0, top);
        }
        for (row, line) in
            [format!("Figure {number}. The harbour, as it was"), "drawn by the keeper in the".into(), "first winter after the fire".into()].iter().enumerate()
        {
            page.set(420.0, top - 70.0 - row as f32 * 10.0, SMALL, "ArialMT", line);
        }
    };
    draw(&mut page, baseline + 7.0, 1);
    for item in items.iter().chain(&items) {
        page.set(88.0, baseline, BODY_SIZE, BODY, "•");
        page.set(104.0, baseline, BODY_SIZE, BODY, item);
        baseline -= PITCH;
    }
    baseline -= PITCH;
    draw(&mut page, baseline + 7.0, 2);
    page.wrap(baseline, STORY, |_| (72.0, 402.0));
    let kinds = |document: &lectrice_domain::CleanedDocument| document.blocks.iter().map(|block| block.kind).collect::<Vec<_>>();
    let cleaned = page.clean();
    let mut expected = vec![BlockKind::Paragraph, BlockKind::Figure, BlockKind::Caption];
    expected.extend([BlockKind::ListItem; 8]);
    expected.extend([BlockKind::Figure, BlockKind::Caption, BlockKind::Paragraph]);
    assert_eq!(kinds(&cleaned), expected, "{:#?}", blocks(&cleaned));
    let end = "The harbour, as it was drawn by the keeper in the first winter after the fire";
    assert_eq!(texts_of(&cleaned, BlockKind::Caption), [format!("Figure 1. {end}"), format!("Figure 2. {end}")]);
}

/// A numbered caption gathers what is drawn under it, but not the photos further down in the margin.
#[test]
fn photos_under_a_numbered_caption_in_the_margin_stay_apart() {
    let mut page = Sheets::new();
    for (top, caption) in narrow_page(&mut page, 72.0).into_iter().zip(["Figure 1. The old tower", "", ""]) {
        page.shape(PHOTO, 420.0, top - 49.0, 530.0, top + 7.0);
        if !caption.is_empty() {
            page.set(420.0, top - 59.0, SMALL, "ArialMT", caption);
        }
    }
    let read = blocks(&page.clean());
    assert_eq!(read.iter().filter(|(kind, _)| *kind == BlockKind::Figure).count(), 3, "{read:#?}");
}

/// A note in the margin has no picture: it stays a silent note, also on a page with a photo in its margin.
#[test]
fn notes_in_the_margin_stay_notes_beside_photos() {
    let mut page = Sheets::new();
    let tops = narrow_page(&mut page, 72.0);
    page.set(420.0, tops[0], SMALL, "TimesNewRomanPS-ItalicMT", "The lost boat");
    page.shape(PHOTO, 420.0, tops[1] - 63.0, 530.0, tops[1] + 7.0);
    page.set(420.0, tops[1] - 73.0, SMALL, "ArialMT", "The old tower");
    let cleaned = page.clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Footnote), ["The lost boat"]);
    assert_eq!(blocks(&cleaned).iter().filter(|(_, text)| text == STORY).count(), 3);
}

/// Half of the page is text and half of it a picture, as on a slide: the text comes first.
#[test]
fn a_picture_that_is_half_of_the_page_comes_after_its_text() {
    let mut page = Sheets::new();
    page.set(72.0, 740.0, 18.0, LABEL, "Who comes home");
    page.wrap(700.0, STORY, |_| (72.0, 300.0));
    page.shape(PHOTO, 320.0, 500.0, 540.0, 710.0);
    let read = blocks(&page.clean());
    assert_eq!(read.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(), [BlockKind::Heading, BlockKind::Paragraph, BlockKind::Figure], "{read:#?}");
}

// ---- questions with points, chronicles with remarks ----

const QUESTIONS: [&str; 4] = [
    "The lamp burns from dusk to dawn. Say how much oil the keeper needs for a week in winter, and explain what he does when the ship with the \
        oil comes late.",
    "Which boat came home last?",
    "The bell can be heard two miles away. Would you ring it in a storm? Give two reasons for your answer, and name one other sign that a \
        captain could look for.",
    "Draw the harbour with its three piers. Mark the place where the ice closes it first, and write under your drawing why the boats lie on \
        the shingle then.",
];

#[test]
fn questions_with_points_at_the_right_are_whole_and_no_table() {
    for (points, space) in [("[4]", 6.0), ("[4]", 40.0), ("(4 marks)", 14.0), ("", 14.0)] {
        for number in ["", ".", "Q"] {
            let mut page = Sheets::new();
            page.lines(LEFT, 750.0, &["Answer all questions. Write your answers in the booklet."]);
            let mut baseline = 720.0;
            for (index, question) in QUESTIONS.iter().enumerate() {
                let label = if number == "Q" { format!("Q{}", index + 1) } else { format!("{}{number}", index + 1) };
                page.set(LEFT, baseline, BODY_SIZE, LABEL, &label);
                let under = page.wrap(baseline, question, |_| (LEFT + 28.0, COLUMN.1));
                if !points.is_empty() {
                    page.set(500.0 - points.len() as f32 * 4.5, under + PITCH, BODY_SIZE, LABEL, points);
                }
                baseline = under - space;
            }
            let read = blocks(&page.clean());
            let layout = format!("{points:?}, {space} between, number with {number:?}: {read:#?}");
            for question in QUESTIONS {
                assert!(read.iter().any(|(kind, text)| *kind == BlockKind::ListItem && text.contains(question)), "{question}: {layout}");
            }
            assert_eq!(read.len(), 1 + QUESTIONS.len(), "{layout}");
        }
    }
}

/// The same numbers beside the short cells of a table are its last column.
#[test]
fn numbers_in_brackets_beside_the_rows_of_a_table_are_a_column() {
    let mut page = Sheets::new();
    let end = page.lines(LEFT, 750.0, &PROSE);
    for (row, name) in ["Old pier.", "Fish dock.", "Ferry slip.", "Long quay."].iter().enumerate() {
        let baseline = end - 2.0 * PITCH - row as f32 * PITCH;
        for (left, cell) in [(LEFT, name.trim_end_matches('.')), (220.0, name), (400.0, &format!("({})", row + 2))] {
            page.set(left, baseline, BODY_SIZE, "ArialMT", cell);
        }
    }
    let tables = texts_of(&page.clean(), BlockKind::Table);
    assert!(tables.len() == 1 && tables[0].lines().all(|row| row.ends_with(')')), "{tables:?}");
}

/// The rows that a program numbers are no items.
#[test]
fn numbered_rows_of_output_are_no_items() {
    let mut page = Sheets::new();
    let end = page.lines(LEFT, 750.0, &PROSE);
    for (row, line) in ["2 ms 3 ms 2 ms quay.example", "9 ms 8 ms 9 ms pier.example"].iter().enumerate() {
        let baseline = end - PITCH - row as f32 * 2.0 * PITCH;
        page.set(LEFT, baseline, BODY_SIZE, BODY, &(row + 1).to_string());
        page.set(LEFT + 25.0, baseline, BODY_SIZE, BODY, line);
        page.set(LEFT + 25.0, baseline - PITCH, BODY_SIZE, BODY, "[192.0.2.7]");
    }
    assert!(texts_of(&page.clean(), BlockKind::ListItem).is_empty());
}

const YEARS: [(&str, &str, &[&str]); 3] =
    [("1871", QUESTIONS[0], &["See the letters", "of that winter"]), ("1884", QUESTIONS[2], &[]), ("1902", QUESTIONS[3], &["Drawing lost"])];

/// `raise`: how much higher the remarks stand in their rows.
fn chronicle(header: &[&str], raise: f32) -> Sheets {
    let mut page = Sheets::new();
    page.lines(LEFT, 750.0, &PROSE);
    for (title, left) in header.iter().zip([LEFT, LEFT + 45.0, 420.0]) {
        page.set(left, 688.0, BODY_SIZE, LABEL, title);
    }
    let mut baseline = 670.0;
    for (year, text, remark) in YEARS {
        page.set(LEFT, baseline, BODY_SIZE, LABEL, year);
        for (row, line) in remark.iter().enumerate() {
            page.set(420.0, baseline + raise - row as f32 * PITCH, SMALL, "Arial-ItalicMT", line);
        }
        baseline = page.wrap(baseline, text, |_| (LEFT + 45.0, 400.0)) - 8.0;
    }
    page.lines(LEFT, baseline - 8.0, &PROSE);
    page
}

#[test]
fn a_chronicle_with_remarks_at_the_right_is_text() {
    for raise in [0.0, 2.0] {
        let read = blocks(&chronicle(&[], raise).clean());
        let middle: Vec<&str> = read[1..read.len() - 1].iter().map(|(_, text)| text.as_str()).collect();
        let expected = ["1871", QUESTIONS[0], "See the letters of that winter", "1884", QUESTIONS[2], "1902", QUESTIONS[3], "Drawing lost"];
        assert_eq!(middle, expected, "{raise} higher: {read:#?}");
    }
}

/// The same under the names of its columns is a table.
#[test]
fn columns_with_names_over_them_are_a_table() {
    let cleaned = chronicle(&["Year", "What happened", "Source"], 0.0).clean();
    assert_eq!(texts_of(&cleaned, BlockKind::Table).len(), 1, "{:#?}", blocks(&cleaned));
}
