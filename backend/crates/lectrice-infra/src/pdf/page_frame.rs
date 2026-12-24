//! A page as its reader sees it. PDF coordinates ignore the page's own `/Rotate` and may start anywhere (the crop
//! box), and whole pages can be set sideways. Everything the cleaner gets is turned upright first, with the
//! origin in the bottom-left corner.

use lectrice_domain::BoundingBox;

/// Text within this angle (as a sine) of the reading direction counts as upright.
const MAX_UPRIGHT_SINE: f32 = 0.17;

/// How far a page is turned clockwise, in quarter turns, to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuarterTurns(u8);

impl QuarterTurns {
    pub fn new(turns: u8) -> Self {
        Self(turns % 4)
    }

    pub fn count(self) -> u8 {
        self.0
    }

    /// The turn that makes text running in direction `(x, y)` read left to right; `None` for slanted text.
    pub fn for_direction(x: f32, y: f32) -> Option<Self> {
        let length = x.hypot(y);
        if length <= 0.0 || !length.is_finite() {
            return None;
        }
        let (x, y) = (x / length, y / length);
        match () {
            () if y.abs() <= MAX_UPRIGHT_SINE => Some(Self(if x > 0.0 { 0 } else { 2 })),
            () if x.abs() <= MAX_UPRIGHT_SINE => Some(Self(if y > 0.0 { 1 } else { 3 })),
            () => None,
        }
    }
}

/// Maps PDF user space to the upright page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageFrame {
    turns: QuarterTurns,
    left: f32,
    bottom: f32,
    width: f32,
    height: f32,
}

impl PageFrame {
    /// `visible` is the part of the page that is shown (its crop box), in PDF user space.
    pub fn new(visible: BoundingBox, turns: QuarterTurns) -> Self {
        Self { turns, left: visible.left, bottom: visible.bottom, width: visible.right - visible.left, height: visible.top - visible.bottom }
    }

    pub fn turns(&self) -> QuarterTurns {
        self.turns
    }

    /// The upright page's width and height.
    pub fn size(&self) -> (f32, f32) {
        if self.turns.0.is_multiple_of(2) { (self.width, self.height) } else { (self.height, self.width) }
    }

    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (x - self.left, y - self.bottom);
        match self.turns.0 {
            0 => (x, y),
            1 => (y, self.width - x),
            2 => (self.width - x, self.height - y),
            _ => (self.height - y, x),
        }
    }

    pub fn rect(&self, rect: BoundingBox) -> BoundingBox {
        let (x1, y1) = self.point(rect.left, rect.bottom);
        let (x2, y2) = self.point(rect.right, rect.top);
        BoundingBox { left: x1.min(x2), bottom: y1.min(y2), right: x1.max(x2), top: y1.max(y2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: BoundingBox = BoundingBox { left: 10.0, bottom: 20.0, right: 110.0, top: 220.0 };

    #[test]
    fn each_turn_moves_the_corner_where_reading_starts_to_the_top_left() {
        let first_letter = [(10.0, 220.0), (10.0, 20.0), (110.0, 20.0), (110.0, 220.0)];
        for (turns, (x, y)) in first_letter.into_iter().enumerate() {
            let frame = PageFrame::new(PAGE, QuarterTurns::new(turns as u8));
            assert_eq!(frame.point(x, y), (0.0, frame.size().1), "{turns} turns");
        }
    }

    #[test]
    fn boxes_stay_boxes() {
        let frame = PageFrame::new(PAGE, QuarterTurns::new(1));
        let turned = frame.rect(BoundingBox { left: 20.0, bottom: 30.0, right: 30.0, top: 80.0 });
        assert_eq!(turned, BoundingBox { left: 10.0, bottom: 80.0, right: 60.0, top: 90.0 });
    }

    #[test]
    fn the_turn_follows_the_writing_direction() {
        let turn = |x, y| QuarterTurns::for_direction(x, y).map(QuarterTurns::count);
        assert_eq!([turn(1.0, 0.0), turn(0.0, 2.0), turn(-1.0, 0.05), turn(0.0, -1.0)], [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(turn(1.0, 1.0), None);
        assert_eq!(turn(0.0, 0.0), None);
    }
}
