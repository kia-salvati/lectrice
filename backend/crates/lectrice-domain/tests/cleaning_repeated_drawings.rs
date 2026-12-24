//! Drawings that repeat: those of the book stay, those that decorate its pages go.

mod layout_sheets;

use layout_sheets::{BODY_SIZE, COLUMN, LABEL, PROSE, STORY, Sheets};
use lectrice_domain::{BlockKind, BoundingBox, CleanedDocument, GraphicKind};

const PHOTO: GraphicKind = GraphicKind::Image { fingerprint: 5 };
const PAGES: usize = 5;
/// The first line of the texts of each page: the same text on all pages would be taken for their head and foot.
const FIRST_LINES: [&str; PAGES] = [
    "On Monday the first boat came in at six, and it carried nothing but rope and two",
    "The second day was so still that the nets hung like curtains in front of all the",
    "Nobody had slept on Wednesday, for the bell had been rung three times before the",
    "After the storm the shingle was full of planks, and everybody carried some of it",
    "The last boat of the week brought a letter, which the keeper read aloud beside a",
];

/// The text that goes on under the drawing of page `index`.
fn story(index: usize) -> String {
    format!("{} pile. {STORY}", FIRST_LINES[(index + 1) % PAGES])
}

/// `PAGES` pages, each with a paragraph from the top and what `draw` puts under it: it gets the number of the page (from 0) and the baseline
/// under the paragraph, and returns where the text goes on.
fn book(draw: impl Fn(&mut Sheets, usize, f32) -> f32) -> CleanedDocument {
    let mut pages = Sheets::new();
    for (index, first_line) in FIRST_LINES.iter().enumerate() {
        if index > 0 {
            pages.page();
        }
        let baseline = pages.lines(COLUMN.0, 720.0, &[&[*first_line], &PROSE[1..]].concat());
        let baseline = draw(&mut pages, index, baseline);
        pages.wrap(baseline, &story(index), |_| COLUMN);
    }
    pages.clean()
}

fn figures(cleaned: &CleanedDocument) -> Vec<BoundingBox> {
    cleaned.blocks.iter().filter_map(|block| block.figure).map(|figure| figure.bbox).collect()
}

/// A lamp that moves inside its frame, and a box: only the lamp differs from page to page.
fn lamp_in_a_frame(pages: &mut Sheets, index: usize, top: f32) {
    pages.shape(GraphicKind::Straight, 160.0, top - 90.0, 355.0, top);
    let left = 178.0 + index as f32 * 15.0;
    pages.shape(GraphicKind::Shape, left, top - 71.0, left + 52.0, top - 19.0);
    pages.shape(GraphicKind::Straight, 290.0, top - 67.0, 335.0, top - 22.0);
}

/// P14-1. The frame and the box stand at the same place of every page and were taken for decoration; the lamps left over are of one size
/// and were taken for signs.
#[test]
fn a_series_of_nearly_the_same_drawings_with_captions_is_kept_whole() {
    let cleaned = book(|pages, index, baseline| {
        lamp_in_a_frame(pages, index, baseline);
        pages.set(200.0, baseline - 102.0, 9.0, LABEL, &format!("Figure {}. A lamp beside a box", index + 1));
        baseline - 130.0
    });
    let found = figures(&cleaned);
    assert_eq!(found.len(), PAGES, "{found:?}");
    assert!(found.iter().all(|bbox| (bbox.left, bbox.right) == (160.0, 355.0) && bbox.height() == 90.0), "{found:?}");
}

#[test]
fn a_series_without_captions_is_kept_also_at_the_top_of_a_page() {
    let cleaned = book(|pages, index, baseline| {
        lamp_in_a_frame(pages, index, baseline);
        baseline - 120.0
    });
    assert_eq!(figures(&cleaned).len(), PAGES);

    let mut pages = Sheets::new();
    for index in 0..PAGES * 2 {
        if index > 0 {
            pages.page();
        }
        let is_plain = index % 2 == 0;
        if !is_plain {
            lamp_in_a_frame(&mut pages, index, 726.0);
        }
        pages.wrap(if is_plain { 720.0 } else { 610.0 }, &story(index), |_| COLUMN);
    }
    assert_eq!(figures(&pages.clean()).len(), PAGES, "over the text, where other pages have theirs");
}

/// Only the numbers in the circles change.
#[test]
fn the_same_tree_with_other_labels_is_a_drawing_each_time() {
    let cleaned = book(|pages, index, baseline| {
        for (circle, (left, down)) in [(250.0, 24.0), (200.0, 64.0), (300.0, 64.0)].into_iter().enumerate() {
            pages.shape(GraphicKind::Shape, left, baseline - down, left + 22.0, baseline - down + 22.0);
            pages.set(left + 6.0, baseline - down + 8.0, 8.0, LABEL, &(10 + index * 3 + circle).to_string());
        }
        pages.shape(GraphicKind::Shape, 214.0, baseline - 44.0, 255.0, baseline - 22.0);
        pages.shape(GraphicKind::Shape, 267.0, baseline - 44.0, 308.0, baseline - 22.0);
        baseline - 90.0
    });
    assert_eq!(figures(&cleaned).len(), PAGES);
}

/// The same small picture or drawing in the text, at another height of each page.
#[test]
fn the_same_small_picture_in_several_figures_is_no_icon() {
    let with_captions = book(|pages, index, baseline| {
        let top = baseline - index as f32 * 9.0;
        pages.shape(PHOTO, 220.0, top - 80.0, 300.0, top);
        pages.set(200.0, top - 92.0, 9.0, LABEL, &format!("Figure {}. The same lamp again", index + 1));
        top - 120.0
    });
    assert_eq!(figures(&with_captions).len(), PAGES);

    let small_circuits = book(|pages, index, baseline| {
        let top = baseline - index as f32 * 9.0;
        pages.shape(GraphicKind::Straight, 150.0, top - 20.0, 220.0, top - 19.5);
        pages.shape(GraphicKind::Shape, 220.0, top - 36.0, 252.0, top - 4.0);
        pages.shape(GraphicKind::Shape, 252.0, top - 30.0, 300.0, top - 10.0);
        top - 60.0
    });
    assert_eq!(figures(&small_circuits).len(), PAGES);
}

/// A picture or a drawing beside the lines of a note, also when a caption comes close under it, and in the note's own box.
#[test]
fn the_sign_beside_a_note_stays_out() {
    type Sign = fn(&mut Sheets, f32, f32);
    let picture: Sign = |pages, left, bottom| pages.shape(PHOTO, left, bottom, left + 36.0, bottom + 36.0);
    let drawing: Sign = |pages, left, bottom| {
        (0..6).for_each(|piece| pages.shape(GraphicKind::Shape, left + piece as f32 * 5.0, bottom, left + piece as f32 * 5.0 + 11.0, bottom + 36.0))
    };
    for sign in [picture, drawing] {
        for in_a_box in [false, true] {
            let cleaned = book(|pages, index, baseline| {
                let top = baseline - index as f32 * 9.0;
                if in_a_box {
                    pages.shape(GraphicKind::Straight, COLUMN.0, top - 52.0, COLUMN.1, top);
                }
                sign(pages, COLUMN.0 + 8.0, top - 44.0);
                pages.lines(130.0, top - 18.0, &["The door of the lamp room has to stay shut while the lamps", "are lit, or the wind blows them out."]);
                top - 80.0
            });
            assert_eq!(figures(&cleaned), [], "in a box: {in_a_box}");
            assert_eq!(cleaned.blocks.iter().filter(|block| block.spans.iter().any(|span| span.text.contains("lamp room"))).count(), PAGES);
        }
    }
}

/// The rule under the page's head comes close to the drawing at the top of the page. The logo stands beside it, over the text.
#[test]
fn a_rule_a_logo_and_a_strip_at_the_edge_stay_out_of_the_drawings_near_them() {
    let mut pages = Sheets::new();
    for index in 0..PAGES {
        if index > 0 {
            pages.page();
        }
        pages.rule(COLUMN.0, COLUMN.1, 742.0);
        pages.shape(PHOTO, 420.0, 750.0, 450.0, 780.0);
        pages.shape(GraphicKind::Straight, 0.0, 0.0, 14.0, 792.0);
        lamp_in_a_frame(&mut pages, index, 730.0);
        pages.set(200.0, 628.0, 9.0, LABEL, &format!("Figure {}. A lamp beside a box", index + 1));
        pages.wrap(600.0, &story(index), |_| COLUMN);
    }
    let found = figures(&pages.clean());
    assert_eq!(found, [BoundingBox { left: 160.0, bottom: 640.0, right: 355.0, top: 730.0 }; PAGES]);
}

/// A shade behind each heading is as small and as often the same as a drawing.
#[test]
fn a_banner_behind_a_heading_is_no_drawing() {
    let cleaned = book(|pages, index, baseline| {
        let top = baseline - index as f32 * 9.0;
        pages.shape(GraphicKind::Shape, COLUMN.0, top - 30.0, 300.0, top);
        pages.shape(GraphicKind::Shape, COLUMN.0, top - 30.0, 100.0, top);
        pages.set(108.0, top - 19.0, BODY_SIZE + 4.0, LABEL, ["The Quay", "The Stove", "The Nets", "The Bell", "The Ice"][index]);
        top - 60.0
    });
    assert_eq!(figures(&cleaned), []);
    assert_eq!(cleaned.blocks.iter().filter(|block| block.kind == BlockKind::Heading).count(), PAGES);
}
