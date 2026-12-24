//! Lists what is drawn on a page besides text: images, and paths told apart by whether they have curves or slanted
//! lines. Objects inside form XObjects are followed, with limits, because a PDF is untrusted input.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;

use lectrice_domain::{AppError, AppResult, BoundingBox, ErrorName, GraphicKind, PageGraphic};
use pdfium_render::prelude::*;

use super::graphics_raster::GraphicsRaster;
use super::page_frame::PageFrame;

const MAX_FORM_DEPTH: u8 = 4;
/// A page keeps this many graphics one by one. Those after them are joined with their neighbours (`graphics_raster`): the figure
/// they draw is covered whole, only its pieces are fewer. The fullest page of the known books has 4 419.
const MAX_SINGLE_GRAPHICS_PER_PAGE: usize = 5_000;
/// What the import keeps in memory grows with the graphics of all pages, and one drawing can be shown on thousands of
/// pages by a small file. After this many every page has its graphics joined…
const MAX_SINGLE_GRAPHICS_PER_DOCUMENT: usize = 1_000_000;
/// …and after this many the PDF is too complex to open.
const MAX_GRAPHICS_PER_DOCUMENT: usize = 3_000_000;
/// Looking at so many takes some seconds. A page with more is too complex too.
const MAX_OBJECTS_PER_PAGE: usize = 1_000_000;
/// A long path is judged by its first segments.
const MAX_PATH_SEGMENTS: usize = 64;
const OBJECTS_PER_DEADLINE_CHECK: usize = 512;
/// Lines that drift less than this many points sideways count as straight.
const STRAIGHT_TOLERANCE: f32 = 0.5;
/// This much of an image's data goes into its fingerprint.
const FINGERPRINT_BYTES: usize = 64 * 1024;

/// `already_read` is the number of graphics the pages before this one gave. Nothing drawn is left out: past a limit the PDF fails
/// with `PdfTooComplex`.
pub fn read_graphics(
    page: &PdfPage<'_>,
    index: u32,
    frame: &PageFrame,
    already_read: usize,
    check_time: &dyn Fn() -> AppResult<()>,
) -> AppResult<Vec<PageGraphic>> {
    let (width, height) = frame.size();
    let raster = GraphicsRaster::new(width, height);
    let mut reader = GraphicsReader { page: index, frame, check_time, room: page_room(already_read), visited: 0, graphics: Vec::new(), raster };
    for object in page.objects().iter() {
        reader.visit(&object, PdfMatrix::identity(), 0)?;
    }
    let mut graphics = reader.graphics;
    graphics.extend(reader.raster.into_graphics().map(|(bbox, kind)| PageGraphic { pdf_page: index, bbox, kind }));
    if already_read + graphics.len() > MAX_GRAPHICS_PER_DOCUMENT {
        return Err(too_complex(format!("more than {MAX_GRAPHICS_PER_DOCUMENT} graphics")));
    }
    Ok(graphics)
}

/// How many graphics one more page may add one by one.
fn page_room(already_read: usize) -> usize {
    MAX_SINGLE_GRAPHICS_PER_DOCUMENT.saturating_sub(already_read).min(MAX_SINGLE_GRAPHICS_PER_PAGE)
}

fn too_complex(detail: String) -> AppError {
    AppError::new(ErrorName::PdfTooComplex).with_detail(detail)
}

struct GraphicsReader<'a> {
    page: u32,
    frame: &'a PageFrame,
    check_time: &'a dyn Fn() -> AppResult<()>,
    room: usize,
    visited: usize,
    graphics: Vec<PageGraphic>,
    /// The graphics that found no room.
    raster: GraphicsRaster,
}

impl GraphicsReader<'_> {
    /// `outer` maps the object's coordinates to the page (the matrices of the forms around it).
    fn visit(&mut self, object: &PdfPageObject<'_>, outer: PdfMatrix, depth: u8) -> AppResult<()> {
        self.visited += 1;
        if self.visited > MAX_OBJECTS_PER_PAGE {
            return Err(too_complex(format!("page {} draws more than {MAX_OBJECTS_PER_PAGE} objects", self.page)));
        }
        if self.visited.is_multiple_of(OBJECTS_PER_DEADLINE_CHECK) {
            (self.check_time)()?;
        }
        let kind = match object {
            PdfPageObject::XObjectForm(form) if depth < MAX_FORM_DEPTH => {
                let inner = form.matrix().map_or(outer, |matrix| matrix.multiply(outer));
                for child in form.iter() {
                    self.visit(&child, inner, depth + 1)?;
                }
                return Ok(());
            }
            PdfPageObject::Image(image) => GraphicKind::Image { fingerprint: fingerprint(image) },
            PdfPageObject::Path(path) => path_kind(path),
            PdfPageObject::Shading(_) => GraphicKind::Shape,
            _ => return Ok(()),
        };
        match self.visible_box(object, outer) {
            Some(bbox) if self.graphics.len() < self.room => self.graphics.push(PageGraphic { pdf_page: self.page, bbox, kind }),
            Some(bbox) => self.raster.add(bbox, kind),
            None => {}
        }
        Ok(())
    }

    /// The object's box cut to its clip path and the page; `None` when nothing of it shows.
    fn visible_box(&self, object: &PdfPageObject<'_>, outer: PdfMatrix) -> Option<BoundingBox> {
        let bounds = on_page(&object.bounds().ok()?.to_rect(), outer);
        let clipped = clip_box(object).map(|clip| on_page(&clip, outer)).map_or(Some(bounds), |clip| intersection(bounds, clip))?;
        let (width, height) = self.frame.size();
        intersection(self.frame.rect(clipped), BoundingBox { left: 0.0, bottom: 0.0, right: width, top: height })
    }
}

fn on_page(rect: &PdfRect, outer: PdfMatrix) -> BoundingBox {
    let rect = PdfQuadPoints::from_rect(rect).transform(outer).to_rect();
    BoundingBox { left: rect.left().value, bottom: rect.bottom().value, right: rect.right().value, top: rect.top().value }
}

/// Lines have no width or no height, so only a gap between the boxes leaves nothing.
fn intersection(a: BoundingBox, b: BoundingBox) -> Option<BoundingBox> {
    let common = BoundingBox { left: a.left.max(b.left), bottom: a.bottom.max(b.bottom), right: a.right.min(b.right), top: a.top.min(b.top) };
    (common.width() >= 0.0 && common.height() >= 0.0).then_some(common)
}

fn clip_box(object: &PdfPageObject<'_>) -> Option<PdfRect> {
    let clip = object.get_clip_path()?;
    let mut common: Option<BoundingBox> = None;
    for path in clip.iter() {
        let points: Vec<(f32, f32)> = path.iter().take(MAX_PATH_SEGMENTS).map(|segment| segment.point()).map(|(x, y)| (x.value, y.value)).collect();
        // A longer clip path is left out: part of it would cut too much.
        if points.is_empty() || points.len() == MAX_PATH_SEGMENTS {
            continue;
        }
        let mut corners = points.iter().map(|(x, y)| BoundingBox { left: *x, bottom: *y, right: *x, top: *y });
        let first = corners.next()?;
        let path_box = corners.fold(first, BoundingBox::union);
        common = Some(match common {
            Some(so_far) => intersection(so_far, path_box).unwrap_or(BoundingBox { right: path_box.left, top: path_box.bottom, ..path_box }),
            None => path_box,
        });
    }
    common.map(|common| PdfRect::new_from_values(common.bottom, common.left, common.top, common.right))
}

fn path_kind(path: &PdfPagePathObject<'_>) -> GraphicKind {
    let mut previous: Option<(f32, f32)> = None;
    for segment in path.segments().iter().take(MAX_PATH_SEGMENTS) {
        let (x, y) = segment.point();
        let (x, y) = (x.value, y.value);
        let slanted = previous.is_some_and(|(from_x, from_y)| (x - from_x).abs() > STRAIGHT_TOLERANCE && (y - from_y).abs() > STRAIGHT_TOLERANCE);
        match segment.segment_type() {
            PdfPathSegmentType::BezierTo => return GraphicKind::Shape,
            PdfPathSegmentType::LineTo if slanted => return GraphicKind::Shape,
            _ => previous = Some((x, y)),
        }
    }
    GraphicKind::Straight
}

fn fingerprint(image: &PdfPageImageObject<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();
    let data = image.get_raw_image_data().unwrap_or_default();
    hasher.write_usize(data.len());
    hasher.write(&data[..data.len().min(FINGERPRINT_BYTES)]);
    hasher.write_i32(image.width().unwrap_or_default());
    hasher.write_i32(image.height().unwrap_or_default());
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_stops_taking_single_graphics_at_its_limit() {
        assert_eq!(page_room(0), MAX_SINGLE_GRAPHICS_PER_PAGE);
        assert_eq!(page_room(MAX_SINGLE_GRAPHICS_PER_DOCUMENT - 7), 7);
        assert_eq!(page_room(MAX_SINGLE_GRAPHICS_PER_DOCUMENT), 0);
        assert_eq!(page_room(usize::MAX), 0);
    }
}
