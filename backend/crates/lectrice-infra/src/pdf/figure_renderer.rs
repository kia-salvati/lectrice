//! Draws figure regions and whole pages with PDFium. The bitmap's size comes from the region or page, never from what an embedded
//! image claims, so a hostile image can't ask for more memory than the limits here.

use lectrice_domain::{AppResult, BoundingBox, EncodedImage, FigureRegion, ImageId};
use pdfium_render::prelude::*;
use sha2::{Digest, Sha256};

use super::image_encoder::encode;
use super::page_frame::{PageFrame, QuarterTurns};

const PIXELS_PER_POINT: f32 = 3.0;
const MAX_SIDE_PIXELS: f32 = 2400.0;
const MAX_PIXELS: f32 = 5_000_000.0;
/// A region longer than this many times its width is no figure a reader can show: at the column's width it would be
/// taller than any layout allows. A page a few thousand points high can hold one.
const MAX_SIDE_RATIO: f32 = 50.0;
const RGBA_BYTES: usize = 4;

/// The region's place in a drawing of the whole page at some scale, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Crop {
    page_width: i32,
    page_height: i32,
    left: i32,
    top: i32,
    width: u16,
    height: u16,
}

impl Crop {
    /// `None` for a region without a usable size or shape.
    fn new(page: (f32, f32), region: &BoundingBox) -> Option<Self> {
        let (width, height) = (region.width(), region.height());
        let usable = [width, height, page.0, page.1].iter().all(|side| side.is_finite() && *side > 0.0);
        if !usable || width.max(height) > width.min(height) * MAX_SIDE_RATIO {
            return None;
        }
        let scale = PIXELS_PER_POINT.min(MAX_SIDE_PIXELS / width.max(height)).min((MAX_PIXELS / width / height).sqrt());
        let pixels = |points: f32| (points * scale).ceil().clamp(1.0, MAX_SIDE_PIXELS) as u16;
        Some(Self {
            page_width: (page.0 * scale).round().max(1.0) as i32,
            page_height: (page.1 * scale).round().max(1.0) as i32,
            left: (region.left * scale).floor() as i32,
            top: ((page.1 - region.top) * scale).floor() as i32,
            width: pixels(width),
            height: pixels(height),
        })
    }

    /// The whole page, its longer side `max_side` pixels. `None` for a page without a usable size.
    fn whole((width, height): (f32, f32), max_side: u32) -> Option<Self> {
        if ![width, height].iter().all(|side| side.is_finite() && *side > 0.0) {
            return None;
        }
        let scale = ((max_side as f32).min(MAX_SIDE_PIXELS) / width.max(height)).min((MAX_PIXELS / width / height).sqrt());
        let pixels = |points: f32| (points * scale).round().clamp(1.0, MAX_SIDE_PIXELS) as u16;
        let (width, height) = (pixels(width), pixels(height));
        Some(Self { page_width: i32::from(width), page_height: i32::from(height), left: 0, top: 0, width, height })
    }
}

/// A drawn figure or page that is not a file yet.
pub struct DrawnFigure {
    width: u16,
    height: u16,
    pixels: Vec<u8>,
}

impl DrawnFigure {
    /// Takes longer than drawing, and needs no PDFium: it can run on any thread.
    pub fn encode(self) -> AppResult<EncodedImage> {
        let (format, bytes) = encode(self.width, self.height, &self.pixels)?;
        let digest = Sha256::digest(&bytes);
        Ok(EncodedImage { id: ImageId::from_digest(&digest, format), width: u32::from(self.width), height: u32::from(self.height), bytes })
    }
}

/// `own_turns` is what the page's `/Rotate` already turns it by. `None` when the region can't be drawn.
pub fn draw_figure(page: &PdfPage<'_>, visible: BoundingBox, own_turns: QuarterTurns, region: &FigureRegion) -> Option<DrawnFigure> {
    let turns = QuarterTurns::new(region.quarter_turns);
    let crop = Crop::new(PageFrame::new(visible, turns).size(), &region.bbox)?;
    let pixels = draw(page, &crop, (turns.count() + 4 - own_turns.count()) % 4).ok()?;
    Some(DrawnFigure { width: crop.width, height: crop.height, pixels })
}

/// The page as a PDF viewer shows it, turned as its `/Rotate` says. `None` when it can't be drawn.
pub fn draw_page(page: &PdfPage<'_>, visible: BoundingBox, own_turns: QuarterTurns, max_side: u32) -> Option<DrawnFigure> {
    let crop = Crop::whole(PageFrame::new(visible, own_turns).size(), max_side)?;
    let pixels = draw(page, &crop, 0).ok()?;
    Some(DrawnFigure { width: crop.width, height: crop.height, pixels })
}

/// The region as RGB pixels on white.
fn draw(page: &PdfPage<'_>, crop: &Crop, extra_turns: u8) -> Result<Vec<u8>, PdfiumError> {
    let rotation = match extra_turns {
        1 => PdfPageRenderRotation::Degrees90,
        2 => PdfPageRenderRotation::Degrees180,
        3 => PdfPageRenderRotation::Degrees270,
        _ => PdfPageRenderRotation::None,
    };
    let config = PdfRenderConfig::new()
        .set_fixed_size(crop.page_width, crop.page_height)
        .rotate(rotation, false)
        .set_origin(-crop.left, -crop.top)
        .set_clear_color(PdfColor::WHITE)
        .limit_render_image_cache_size(true);
    let mut bitmap = PdfBitmap::empty(i32::from(crop.width), i32::from(crop.height), PdfBitmapFormat::BGRx)?;
    page.render_into_bitmap_with_config(&mut bitmap, &config)?;
    Ok(bitmap.as_rgba_bytes().as_chunks::<RGBA_BYTES>().0.iter().flat_map(|[red, green, blue, _]| [*red, *green, *blue]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: (f32, f32) = (600.0, 800.0);

    fn region(left: f32, bottom: f32, right: f32, top: f32) -> BoundingBox {
        BoundingBox { left, bottom, right, top }
    }

    #[test]
    fn a_region_is_cut_from_the_page_at_three_pixels_per_point() {
        let crop = Crop::new(PAGE, &region(100.0, 500.0, 300.0, 600.0)).unwrap();
        assert_eq!(crop, Crop { page_width: 1800, page_height: 2400, left: 300, top: 600, width: 600, height: 300 });
    }

    #[test]
    fn huge_and_broken_regions_stay_within_the_limits() {
        let poster = Crop::new((14_400.0, 14_400.0), &region(0.0, 0.0, 14_400.0, 14_400.0)).unwrap();
        assert!(f32::from(poster.width) * f32::from(poster.height) <= MAX_PIXELS * 1.01, "{poster:?}");
        let strip = Crop::new((1e9, 800.0), &region(0.0, 0.0, 400.0, 10.0)).unwrap();
        assert!(strip.width == 1200 && strip.height == 30 && strip.page_width > 0, "{strip:?}");
        for broken in [region(0.0, 0.0, f32::NAN, 10.0), region(10.0, 0.0, 10.0, 10.0), region(0.0, 0.0, f32::INFINITY, 5.0)] {
            assert_eq!(Crop::new(PAGE, &broken), None);
        }
    }

    #[test]
    fn a_whole_page_fills_the_side_it_may_have_and_no_more() {
        let sides = |page, max_side| Crop::whole(page, max_side).map(|crop| (crop.width, crop.height));
        assert_eq!(sides(PAGE, 1440), Some((1080, 1440)));
        assert_eq!(sides((800.0, 600.0), 1440), Some((1440, 1080)));
        assert_eq!(sides(PAGE, 100_000), Some((1800, 2400)));
        assert_eq!(sides((14_400.0, 14_400.0), 2400), Some((2236, 2236)), "within the limit of pixels");
        assert_eq!(sides((1e30, 1.0), 2400), Some((2400, 1)));
        assert_eq!(sides((0.5, 0.5), 1440), Some((1440, 1440)));
        for broken in [(0.0, 5.0), (f32::NAN, 5.0), (f32::INFINITY, 5.0), (-3.0, 5.0)] {
            assert_eq!(sides(broken, 1440), None, "{broken:?}");
        }
    }

    /// 30 points wide and 14 000 high came out as 6 x 2400 pixels, which a reader draws hundreds of screens tall.
    #[test]
    fn a_region_far_longer_than_wide_is_not_drawn() {
        assert_eq!(Crop::new((612.0, 14_000.0), &region(40.0, 20.0, 70.0, 13_980.0)), None);
        assert_eq!(Crop::new((1e9, 800.0), &region(0.0, 0.0, 1e9, 10.0)), None);
        assert!(Crop::new(PAGE, &region(40.0, 20.0, 70.0, 780.0)).is_some());
    }
}
