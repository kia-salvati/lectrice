//! Bullets drawn as small shapes instead of text (browsers print lists this way): the line beside one gets a bullet, so the
//! list rule sees it. Such a bullet is a letter of the text, not a piece of a drawing.

use std::collections::HashMap;

use super::lines::Line;
use super::page::Page;
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic};

const BULLET: &str = "• ";
/// A bullet's sides as shares of the text size.
const MIN_SIDE_RATIO: f32 = 0.2;
/// A ring is drawn a little larger than a dot.
const MAX_SIDE_RATIO: f32 = 0.8;
/// The circle of a sign beside a note is this many times as high as the dot in it; the outer circle of a ring is less.
const MIN_SIGN_RATIO: f32 = 3.0;
const MAX_SIGN_RATIO: f32 = 12.0;
/// On a page with more shapes than this, they are not compared with each other.
const MAX_COMPARED_SHAPES: usize = 1_000;
/// How far left of its text a bullet stands, at most, in text sizes.
const MAX_GAP_RATIO: f32 = 2.0;

/// Gives the bullets it found, by page.
pub fn mark_drawn_bullets(pages: &mut [Page], graphics: &[PageGraphic]) -> HashMap<u32, Vec<BoundingBox>> {
    let mut by_page: HashMap<u32, Vec<BoundingBox>> = HashMap::new();
    for graphic in graphics.iter().filter(|graphic| !matches!(graphic.kind, GraphicKind::Image { .. })) {
        if (graphic.bbox.width() - graphic.bbox.height()).abs() <= 1.0 {
            by_page.entry(graphic.pdf_page).or_default().push(graphic.bbox);
        }
    }
    let mut used: HashMap<u32, Vec<BoundingBox>> = HashMap::new();
    for page in pages {
        let Some(shapes) = by_page.get(&page.index) else { continue };
        // Many lines can stand beside one bullet: each shape is given once.
        let mut given = vec![false; shapes.len()];
        // The dot of an exclamation mark drawn in a circle is a piece of that sign.
        let is_in_a_sign = |dot: &BoundingBox| {
            let sides = dot.height() * MIN_SIGN_RATIO..=dot.height() * MAX_SIGN_RATIO;
            shapes.iter().any(|shape| sides.contains(&shape.height()) && is_inside(dot, shape))
        };
        let free: Vec<bool> = shapes.iter().map(|shape| shapes.len() > MAX_COMPARED_SHAPES || !is_in_a_sign(shape)).collect();
        for line in page.lines.iter_mut().filter(|line| line.is_content()) {
            let bullet = shapes.iter().zip(&free).find(|(shape, is_free)| **is_free && is_bullet_of(shape, line));
            if let Some((bullet, _)) = bullet {
                // A ring is drawn as two circles, one inside the other.
                let parts = shapes.iter().zip(&mut given).filter(|(part, given)| !**given && is_inside(part, bullet));
                used.entry(page.index).or_default().extend(parts.map(|(part, given)| {
                    *given = true;
                    *part
                }));
                // The item starts at its bullet: its other lines are indented from there.
                line.left = bullet.left;
                line.text.insert_str(0, BULLET);
                for range in &mut line.superscripts {
                    *range = range.start + BULLET.len()..range.end + BULLET.len();
                }
            }
        }
    }
    used
}

/// Also true for the shape itself.
fn is_inside(part: &BoundingBox, shape: &BoundingBox) -> bool {
    part.left >= shape.left && part.right <= shape.right && part.bottom >= shape.bottom && part.top <= shape.top
}

fn is_bullet_of(shape: &BoundingBox, line: &Line) -> bool {
    let middle = (shape.bottom + shape.top) / 2.0;
    let beside = shape.right <= line.left && line.left - shape.right <= line.size * MAX_GAP_RATIO;
    let at_letter_height = middle > line.baseline && middle < line.baseline + line.size * MAX_SIDE_RATIO;
    beside && at_letter_height && (line.size * MIN_SIDE_RATIO..=line.size * MAX_SIDE_RATIO).contains(&shape.height())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::{lines_of, run};
    use crate::cleaning::page::PageRole;

    #[test]
    fn a_small_shape_right_before_a_line_is_its_bullet() {
        let lines = lines_of(&[run("first item", 90.0, 500.0, 12.0, "Body"), run("plain line", 90.0, 480.0, 12.0, "Body")]);
        let mut pages = [Page {
            index: 1,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            lines,
            areas: Vec::new(),
            slanted: Vec::new(),
            role: PageRole::Body,
        }];
        let dot = PageGraphic { pdf_page: 1, kind: GraphicKind::Shape, bbox: BoundingBox { left: 80.0, bottom: 502.0, right: 84.0, top: 506.0 } };
        let used = mark_drawn_bullets(&mut pages, std::slice::from_ref(&dot));
        assert_eq!(used.get(&1), Some(&vec![dot.bbox]), "a bullet is no piece of a drawing");
        let texts: Vec<&str> = pages[0].lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, ["• first item", "plain line"]);
    }

    #[test]
    fn a_ring_drawn_as_two_circles_is_one_bullet() {
        let lines = lines_of(&[run("a nested item", 108.0, 430.0, 11.0, "Body")]);
        let mut pages = [Page {
            index: 1,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            lines,
            areas: Vec::new(),
            slanted: Vec::new(),
            role: PageRole::Body,
        }];
        let ring = |left: f32, side: f32| PageGraphic {
            pdf_page: 1,
            kind: GraphicKind::Shape,
            bbox: BoundingBox { left, bottom: 429.7, right: left + side, top: 429.7 + side },
        };
        let used = mark_drawn_bullets(&mut pages, &[ring(95.5, 8.5), ring(96.4, 6.8)]);
        assert_eq!(used[&1].len(), 2, "both circles are the bullet");
        assert!(pages[0].lines[0].text.starts_with("• "));
    }

    /// Lines of many sizes close together all take the same bullet: its shapes are given once, not once for each line.
    #[test]
    fn a_bullet_that_many_lines_stand_beside_is_given_once() {
        let runs: Vec<_> = (0..40).map(|index| run("an item", 60.0, 400.0 - index as f32 * 0.05, 8.0 + index as f32, "Body")).collect();
        let lines: Vec<Line> = runs.iter().flat_map(|run| lines_of(std::slice::from_ref(run))).collect();
        let beside = lines.len();
        assert!(beside >= 20, "the lines stay apart: {beside}");
        let mut pages = [Page {
            index: 1,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            lines,
            areas: Vec::new(),
            slanted: Vec::new(),
            role: PageRole::Body,
        }];
        let dots: Vec<PageGraphic> = (0..500)
            .map(|index| {
                let inset = index as f32 * 0.001;
                PageGraphic {
                    pdf_page: 1,
                    kind: GraphicKind::Shape,
                    bbox: BoundingBox { left: 50.0 + inset, bottom: 400.5 + inset, right: 58.0 - inset, top: 408.5 - inset },
                }
            })
            .collect();
        let used = mark_drawn_bullets(&mut pages, &dots);
        assert!(pages[0].lines.iter().filter(|line| line.text.starts_with(BULLET)).count() >= 20);
        assert_eq!(used[&1].len(), dots.len());
    }
}
