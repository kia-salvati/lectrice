//! The graphics of a page that has thousands of them (a map, a cloud of dots, a photo cut in tiles), joined with their neighbours: each
//! small one joins the box of the place it starts in. So the page gives a bounded number of graphics, and all that is drawn on it is
//! inside one of them.

use std::collections::{BTreeMap, HashMap};

use lectrice_domain::{BoundingBox, GraphicKind};

/// Places are this many points wide and high: pieces so close belong to one figure anyway.
const MIN_PLACE_SIDE: f32 = 8.0;
/// A larger page has larger places.
const MAX_PLACES_PER_SIDE: f32 = 100.0;
/// Larger graphics keep a box of their own, shared with those that start and end in the same places…
const MAX_JOINED_PLACES: f32 = 4.0;
/// …up to this many of them.
const MAX_LARGE: usize = 1_000;

pub struct GraphicsRaster {
    side: f32,
    places: BTreeMap<(i32, i32), (BoundingBox, GraphicKind)>,
    large: Vec<(BoundingBox, GraphicKind)>,
    /// Where in `large` the graphics are that start and end in these places.
    large_at: HashMap<[i32; 4], usize>,
}

impl GraphicsRaster {
    pub fn new(width: f32, height: f32) -> Self {
        let longest = [width, height].into_iter().filter(|side| side.is_finite()).fold(0.0, f32::max);
        Self { side: (longest / MAX_PLACES_PER_SIDE).max(MIN_PLACE_SIDE), places: BTreeMap::new(), large: Vec::new(), large_at: HashMap::new() }
    }

    pub fn add(&mut self, bbox: BoundingBox, kind: GraphicKind) {
        let place_of = |edge: f32| (edge / self.side).floor() as i32;
        let is_small = bbox.width().max(bbox.height()) <= self.side * MAX_JOINED_PLACES;
        if is_small {
            let joined = self.places.entry((place_of(bbox.bottom), place_of(bbox.left))).or_insert((bbox, kind));
            *joined = join(*joined, (bbox, kind));
            return;
        }
        let places = [bbox.left, bbox.bottom, bbox.right, bbox.top].map(place_of);
        let last = MAX_LARGE - 1;
        let index = self.large_at.get(&places).copied().unwrap_or(self.large.len()).min(last);
        match self.large.get_mut(index) {
            Some(known) => *known = join(*known, (bbox, kind)),
            None => {
                self.large_at.insert(places, index);
                self.large.push((bbox, kind));
            }
        }
    }

    pub fn into_graphics(self) -> impl Iterator<Item = (BoundingBox, GraphicKind)> {
        self.places.into_values().chain(self.large)
    }
}

/// Pieces of a picture, or a picture and lines, make a drawing.
fn join(one: (BoundingBox, GraphicKind), other: (BoundingBox, GraphicKind)) -> (BoundingBox, GraphicKind) {
    (one.0.union(other.0), if one.1 == other.1 { one.1 } else { GraphicKind::Shape })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(left: f32, bottom: f32, side: f32) -> BoundingBox {
        BoundingBox { left, bottom, right: left + side, top: bottom + side }
    }

    /// Dots and lines at places that look random.
    fn crowd(count: usize) -> Vec<BoundingBox> {
        (0..count).map(|index| square((index * 7_919 % 600) as f32, (index * 104_729 % 780) as f32, [1.0, 9.0, 200.0][index % 3])).collect()
    }

    #[test]
    fn everything_drawn_is_inside_a_graphic_and_there_are_few() {
        let drawn = crowd(60_000);
        let mut raster = GraphicsRaster::new(612.0, 792.0);
        drawn.iter().for_each(|bbox| raster.add(*bbox, GraphicKind::Straight));
        let graphics: Vec<BoundingBox> = raster.into_graphics().map(|(bbox, _)| bbox).collect();
        assert!(graphics.len() <= 78 * 100 + MAX_LARGE, "{}", graphics.len());
        let holds = |outer: &BoundingBox, inner: &BoundingBox| {
            outer.left <= inner.left && outer.bottom <= inner.bottom && outer.right >= inner.right && outer.top >= inner.top
        };
        assert!(drawn.iter().step_by(97).all(|bbox| graphics.iter().any(|graphic| holds(graphic, bbox))));
    }

    #[test]
    fn small_graphics_far_apart_stay_apart_and_a_huge_page_has_few_places() {
        let mut raster = GraphicsRaster::new(612.0, 792.0);
        [square(20.0, 20.0, 3.0), square(21.0, 22.0, 3.0), square(300.0, 20.0, 3.0)].into_iter().for_each(|bbox| raster.add(bbox, GraphicKind::Straight));
        let graphics: Vec<(BoundingBox, GraphicKind)> = raster.into_graphics().collect();
        assert_eq!(
            graphics,
            [(BoundingBox { left: 20.0, bottom: 20.0, right: 24.0, top: 25.0 }, GraphicKind::Straight), (square(300.0, 20.0, 3.0), GraphicKind::Straight)]
        );
        let mut raster = GraphicsRaster::new(14_400.0, 14_400.0);
        (0..90_000).for_each(|index| raster.add(square((index % 300) as f32 * 48.0, (index / 300) as f32 * 48.0, 40.0), GraphicKind::Shape));
        assert!(raster.into_graphics().count() <= 101 * 101);
    }
}
