//! What only decorates a book: a logo, a rule or a strip at the same place of the pages, and the sign beside each note. It is drawn
//! again and again, but so are the axes of a series of charts, a chess board, and the same small picture in several figures. Where a
//! drawing stands tells them apart, and this is the only place that says so:
//! 1. A small drawing with text beside it is the sign of that text.
//! 2. One with a caption is a part of the book, however often it comes.
//! 3. So is one between the lines of its column, unless the very same stands at the same place on other pages, or beside a text there.
//!    With nothing over or nothing under it (the top of a page) it is what it is on most of the other pages.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::figures::{
    Group, MIN_FIGURE_SIDE, drop_text_frames, group_pieces, group_within, is_drawing_label, is_next_to, is_picture, is_running_text, line_box,
};
use super::line_kinds::{ends_sentence, is_figure_caption};
use super::lines::{Line, Piece};
use super::page::Page;
use super::profile::Profile;
use crate::deadline::WorkLimits;
use crate::error::AppResult;
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic};

/// What comes on this many pages repeats.
const MIN_REPEATED_PAGES: usize = 3;
/// The same small picture repeats at any place. Small is at most this wide…
const MAX_ICON_WIDTH: f32 = 120.0;
/// …and a small drawing without pictures at most this high.
const MAX_EMBLEM_HEIGHT: f32 = 60.0;
/// A sign of this many pieces or more goes before the figures are looked for: close to a photo it would become a part of it.
const MIN_SIGN_PIECES: usize = 5;
/// Places are compared to this many points.
const PLACE_TOLERANCE: f32 = 4.0;
/// A sign and its text are at most this far apart.
const MAX_SIGN_GAP: f32 = 40.0;
/// Rules this thin belong to a drawing only when they touch the rest of it: the rule under a page's head comes close to one too.
const MAX_RULE_THICKNESS: f32 = 4.5;
const MAX_TOUCHING_GAP: f32 = 3.0;
/// This many lines of running text in a drawing make it a frame around text.
const MIN_FRAMED_LINES: usize = 2;
/// More captions than this close to one drawing belong to others.
const MAX_CAPTIONS: usize = 8;
const MIN_LABELS: usize = 2;
const MAX_LABEL_WORDS: usize = 4;
const MAX_LABEL_SIZE_RATIO: f32 = 1.1;
/// A larger share of the page is its background.
const BACKGROUND_SHARE: f32 = 0.8;
/// The text starts and ends at about the same heights on this share of the pages.
const USUAL_SHARE: f32 = 0.25;
/// Each is compared with the lines of its page. A page with more of them, or with more lines, is no page of text.
const MAX_REPEATED_PER_PAGE: usize = 200;
const MAX_LINES: usize = 3_000;

/// What tells a small drawing without pictures or a caption from another: how many pieces it has, its width and its height.
pub type Emblem = (usize, i32, i32);

/// Something that repeats, on one of its pages.
pub struct Occurrence<T> {
    pub page: u32,
    pub bbox: BoundingBox,
    pub what: T,
}

/// Things that may repeat, each with all its occurrences.
type Repeating<T> = Vec<(Look, Vec<Occurrence<T>>)>;

/// What the same thing looks like on other pages: a picture by its content, a drawing by its width and height. The pieces of one can
/// differ in number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Look {
    Picture(u64),
    Drawing(i32, i32),
}

/// How often a thing that repeats stands in the text, of all the times it comes.
#[derive(Default)]
struct Votes(HashMap<Look, (usize, usize)>);

impl Votes {
    fn add(&mut self, look: Look, standing: Standing) {
        let (in_the_text, all) = self.0.entry(look).or_default();
        *in_the_text += usize::from(matches!(standing, Standing::Captioned | Standing::InTheText));
        *all += 1;
    }

    fn are_for_the_text(&self, look: Look) -> bool {
        let alike = match look {
            Look::Picture(_) => vec![look],
            Look::Drawing(width, height) => {
                (-1..=1).flat_map(|wider| (-1..=1).map(move |higher| Look::Drawing(width.saturating_add(wider), height.saturating_add(higher)))).collect()
            }
        };
        let (in_the_text, all) = alike.iter().filter_map(|look| self.0.get(look)).fold((0, 0), |sum, votes| (sum.0 + votes.0, sum.1 + votes.1));
        in_the_text * 2 > all
    }
}

/// How a small drawing that repeats stands on one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// Beside or behind its text.
    Sign,
    Captioned,
    /// Between the lines of its column.
    InTheText,
    /// Nothing over or nothing under it.
    Alone,
}

/// The pieces that repeat on the pages of a document without being a part of the book.
pub struct Decoration {
    /// Those at the same place, and those of signs.
    pieces: HashSet<*const PageGraphic>,
    /// Small pictures. Several of them close together can still be a drawing (the symbols of a network).
    icons: HashSet<*const PageGraphic>,
    votes: Votes,
}

impl Decoration {
    pub fn of(pages: &PagesByIndex<'_>, graphics: &[PageGraphic], profile: &Profile, limits: &WorkLimits<'_>) -> AppResult<Self> {
        let mut found = Self { pieces: pieces_at_one_place(pages, graphics, profile, limits)?, icons: HashSet::new(), votes: Votes::default() };
        let icons = found.decorating(pages, pictures(graphics), profile, limits)?;
        found.icons = icons.into_iter().map(std::ptr::from_ref).collect();
        let signs = found.decorating(pages, signs(graphics, limits)?, profile, limits)?;
        found.pieces.extend(signs.into_iter().flatten().map(std::ptr::from_ref));
        Ok(found)
    }

    pub fn holds(&self, graphic: &PageGraphic) -> bool {
        self.pieces.contains(&std::ptr::from_ref(graphic))
    }

    pub fn is_icon(&self, graphic: &PageGraphic) -> bool {
        self.icons.contains(&std::ptr::from_ref(graphic))
    }

    /// Of the things in `repeating` (all occurrences of each together), those on several pages that only decorate them.
    pub fn decorating<T>(
        &mut self,
        pages: &PagesByIndex<'_>,
        repeating: impl IntoIterator<Item = (Look, Vec<Occurrence<T>>)>,
        profile: &Profile,
        limits: &WorkLimits<'_>,
    ) -> AppResult<Vec<T>> {
        let mut compared: HashMap<u32, usize> = HashMap::new();
        let mut standings: Vec<(Look, Standing, T)> = Vec::new();
        for (look, occurrences) in repeating {
            if occurrences.iter().map(|occurrence| occurrence.page).collect::<HashSet<u32>>().len() < MIN_REPEATED_PAGES {
                continue;
            }
            for Occurrence { page, bbox, what } in occurrences {
                limits.check()?;
                let is_crowded = || pages.0.get(&page).is_some_and(|page| page.content_lines().count() > MAX_LINES);
                let on_page = compared.entry(page).or_insert_with(|| if is_crowded() { MAX_REPEATED_PER_PAGE } else { 0 });
                *on_page += 1;
                let page = pages.0.get(&page).filter(|_| *on_page <= MAX_REPEATED_PER_PAGE);
                let standing = page.map_or(Standing::Sign, |page| standing(page, &bbox, profile));
                self.votes.add(look, standing);
                standings.push((look, standing, what));
            }
        }
        let decorates = |look: Look, standing: Standing| match standing {
            Standing::Sign => true,
            Standing::Captioned => false,
            Standing::InTheText | Standing::Alone => !self.votes.are_for_the_text(look),
        };
        Ok(standings.into_iter().filter(|(look, standing, _)| decorates(*look, *standing)).map(|(_, _, what)| what).collect())
    }
}

pub struct PagesByIndex<'a>(HashMap<u32, &'a Page>);

impl<'a> PagesByIndex<'a> {
    pub fn of(pages: &'a [Page]) -> Self {
        Self(pages.iter().map(|page| (page.index, page)).collect())
    }
}

fn standing(page: &Page, bbox: &BoundingBox, profile: &Profile) -> Standing {
    let is_captioned = has_caption(page, bbox, profile);
    match () {
        // Lower than any figure: a rule or a mark.
        () if !is_large(bbox) => Standing::Sign,
        () if has_text_beside(page, bbox, profile) && (is_sign_sized(bbox) || !is_captioned) => Standing::Sign,
        () if is_captioned => Standing::Captioned,
        () if is_behind_text(page, bbox, profile) => Standing::Sign,
        () if is_between_lines(page, bbox) => Standing::InTheText,
        () => Standing::Alone,
    }
}

fn is_sign_sized(bbox: &BoundingBox) -> bool {
    bbox.width() <= MAX_ICON_WIDTH && bbox.height() <= MAX_EMBLEM_HEIGHT
}

/// Text at the height of the drawing, close to its left or right, or running through its place. The drawing's own labels are none.
fn has_text_beside(page: &Page, bbox: &BoundingBox, profile: &Profile) -> bool {
    let is_level = |line: &&Line| line_box(line).bottom < bbox.top && line_box(line).top > bbox.bottom;
    let is_outside = |piece: &Piece| piece.left < bbox.left - MAX_TOUCHING_GAP || piece.right > bbox.right + MAX_TOUCHING_GAP;
    let is_near = |piece: &Piece| piece.left - bbox.right <= MAX_SIGN_GAP && bbox.left - piece.right <= MAX_SIGN_GAP;
    let own_region = nearest(page, bbox).map(|line| line.region);
    let is_in_its_column = |line: &&Line| line.in_box || own_region.is_none_or(|region| region == line.region);
    let mut beside = page.content_lines().filter(is_level).filter(is_in_its_column).filter(|line| !is_drawing_label(line, profile));
    beside.any(|line| line.pieces.iter().any(|piece| is_outside(piece) && is_near(piece)))
}

/// The line right over the drawing or, at the top of a column, right under it.
fn nearest<'a>(page: &'a Page, bbox: &BoundingBox) -> Option<&'a Line> {
    lowest_over(page, bbox).or_else(|| highest_under(page, bbox))
}

fn lowest_over<'a>(page: &'a Page, bbox: &BoundingBox) -> Option<&'a Line> {
    let over = page.content_lines().filter(|line| shares_width(bbox, line) && middle(&line_box(line)) >= bbox.top);
    over.min_by(|one, other| one.baseline.total_cmp(&other.baseline))
}

fn highest_under<'a>(page: &'a Page, bbox: &BoundingBox) -> Option<&'a Line> {
    let under = page.content_lines().filter(|line| shares_width(bbox, line) && middle(&line_box(line)) <= bbox.bottom);
    under.max_by(|one, other| one.baseline.total_cmp(&other.baseline))
}

fn shares_width(bbox: &BoundingBox, line: &Line) -> bool {
    line.left < bbox.right && line.right > bbox.left
}

fn middle(bbox: &BoundingBox) -> f32 {
    (bbox.bottom + bbox.top) / 2.0
}

/// The line over it and the one under it are of one text: the sign at the top of a note's box has only the note's lines under it.
fn is_between_lines(page: &Page, bbox: &BoundingBox) -> bool {
    match (lowest_over(page, bbox), highest_under(page, bbox)) {
        (Some(over), Some(under)) => over.region == under.region || !over.in_box && !under.in_box,
        _ => false,
    }
}

/// The caption of a figure close over or under it, with nothing but labels between them.
fn has_caption(page: &Page, bbox: &BoundingBox, profile: &Profile) -> bool {
    let near = || page.content_lines().filter(|line| is_next_to(bbox, line));
    let distance = |line: &Line| (middle(&line_box(line)) - middle(bbox)).abs();
    let is_cut_off = |caption: &Line| {
        let is_between = |line: &Line| distance(line) < distance(caption) && (line.baseline > middle(bbox)) == (caption.baseline > middle(bbox));
        near().any(|line| is_running_text(line, profile) && is_between(line))
    };
    near().filter(|line| is_figure_caption(&line.text)).take(MAX_CAPTIONS).any(|caption| !is_cut_off(caption))
}

/// The texts inside a drawing, those of one line that stand apart each for itself.
fn texts_inside<'a>(page: &'a Page, bbox: &BoundingBox) -> Vec<(&'a Line, String)> {
    let bbox = *bbox;
    let level = page.content_lines().filter(move |line| (bbox.bottom..=bbox.top).contains(&middle(&line_box(line))));
    let texts = level.flat_map(|line| {
        let inside: Vec<&Piece> = line.pieces.iter().filter(|piece| piece.left < bbox.right && piece.right > bbox.left).collect();
        let apart = inside.chunk_by(|one, other| other.left - one.right <= line.size);
        apart.map(|text| (line, text.iter().map(|piece| piece.text.trim()).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>()
    });
    texts.collect()
}

/// Several short texts no larger than the text of the book: a banner has the one heading it is drawn for.
fn are_labels(texts: &[(&Line, String)], profile: &Profile) -> bool {
    let is_label = |(line, text): &(&Line, String)| {
        profile.ratio(line.size) <= MAX_LABEL_SIZE_RATIO && text.split_whitespace().count() <= MAX_LABEL_WORDS && !ends_sentence(text)
    };
    texts.len() >= MIN_LABELS && texts.iter().all(is_label)
}

/// A banner behind a heading or a word.
fn is_behind_text(page: &Page, bbox: &BoundingBox, profile: &Profile) -> bool {
    let texts = texts_inside(page, bbox);
    !texts.is_empty() && !are_labels(&texts, profile)
}

// ---- the same at one place ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PlaceKey(u64, [i32; 4]);

fn place_key(graphic: &PageGraphic) -> PlaceKey {
    let kind = match graphic.kind {
        GraphicKind::Image { fingerprint } => fingerprint,
        GraphicKind::Straight => 1,
        GraphicKind::Shape => 2,
    };
    let bbox = graphic.bbox;
    PlaceKey(kind, [bbox.left, bbox.bottom, bbox.right, bbox.top].map(|edge| (edge / PLACE_TOLERANCE).round() as i32))
}

/// The pieces at a place where the same is drawn on several pages, each time without being a part of a drawing of the book. All lines
/// look the same, and all curves: a series of charts has the same frame and axes on each page.
fn pieces_at_one_place(
    pages: &PagesByIndex<'_>,
    graphics: &[PageGraphic],
    profile: &Profile,
    limits: &WorkLimits<'_>,
) -> AppResult<HashSet<*const PageGraphic>> {
    let repeated = on_several_pages(graphics.iter().map(|graphic| (place_key(graphic), graphic.pdf_page)));
    if repeated.is_empty() {
        return Ok(HashSet::new());
    }
    let mut by_page: BTreeMap<u32, Vec<&PageGraphic>> = BTreeMap::new();
    for graphic in graphics {
        by_page.entry(graphic.pdf_page).or_default().push(graphic);
    }
    let text_area = usual_text_area(pages);
    let mut outside_of_drawings: Vec<(PlaceKey, u32)> = Vec::new();
    for (index, drawn) in by_page {
        if !drawn.iter().any(|graphic| repeated.contains(&place_key(graphic))) {
            continue;
        }
        limits.check()?;
        let in_drawings = pages.0.get(&index).map(|page| pieces_of_drawings(page, &drawn, &repeated, text_area.as_ref(), profile)).unwrap_or_default();
        let outside = drawn.iter().filter(|graphic| !in_drawings.contains(&std::ptr::from_ref(**graphic))).map(|graphic| place_key(graphic));
        outside_of_drawings.extend(outside.filter(|key| repeated.contains(key)).map(|key| (key, index)));
    }
    let decoration = on_several_pages(outside_of_drawings.into_iter());
    Ok(graphics.iter().filter(|graphic| decoration.contains(&place_key(graphic))).map(std::ptr::from_ref).collect())
}

fn on_several_pages(places: impl Iterator<Item = (PlaceKey, u32)>) -> HashSet<PlaceKey> {
    let mut pages: HashMap<PlaceKey, HashSet<u32>> = HashMap::new();
    for (key, page) in places {
        pages.entry(key).or_default().insert(page);
    }
    pages.into_iter().filter(|(_, pages)| pages.len() >= MIN_REPEATED_PAGES).map(|(key, _)| key).collect()
}

/// The pieces of the page's drawings that belong to the book.
fn pieces_of_drawings(
    page: &Page,
    drawn: &[&PageGraphic],
    repeated: &HashSet<PlaceKey>,
    text_area: Option<&BoundingBox>,
    profile: &Profile,
) -> HashSet<*const PageGraphic> {
    let is_repeated = |piece: &PageGraphic| repeated.contains(&place_key(piece));
    let is_background = |piece: &PageGraphic| piece.bbox.width() * piece.bbox.height() >= page.width * page.height * BACKGROUND_SHARE;
    let mut pieces: Vec<&PageGraphic> = drawn.iter().copied().filter(|piece| !is_background(piece)).collect();
    drop_text_frames(page, &mut pieces, profile);
    let is_rule = |piece: &PageGraphic| piece.kind == GraphicKind::Straight && piece.bbox.width().min(piece.bbox.height()) <= MAX_RULE_THICKNESS;
    // The rule under the page's head, close to the drawing at the top of the page, touches nothing.
    let is_joined = |part: &Group<'_>| is_large(&part.bbox) || part.pieces.iter().any(|piece| !is_rule(piece) || !is_repeated(piece));
    let mut found = HashSet::new();
    let groups = group_pieces(&pieces).into_iter().filter(|group| is_large(&group.bbox) && group.pieces.iter().any(|piece| is_repeated(piece)));
    for group in groups.take(MAX_REPEATED_PER_PAGE) {
        if is_drawing_of_the_book(page, &group, &is_repeated, text_area, profile) {
            let parts = group_within(&group.pieces, MAX_TOUCHING_GAP).into_iter().filter(is_joined);
            found.extend(parts.flat_map(|part| part.pieces).map(std::ptr::from_ref));
        }
    }
    found
}

fn is_large(bbox: &BoundingBox) -> bool {
    bbox.width().min(bbox.height()) >= MIN_FIGURE_SIDE
}

/// With a caption, or with something of its own (a piece or a label that the other pages don't have) where the text stands.
fn is_drawing_of_the_book(
    page: &Page,
    group: &Group<'_>,
    is_repeated: &dyn Fn(&PageGraphic) -> bool,
    text_area: Option<&BoundingBox>,
    profile: &Profile,
) -> bool {
    let bbox = &group.bbox;
    let inside = || page.content_lines().filter(|line| encloses_middle(bbox, &line_box(line)));
    let framed = inside().filter(|line| is_running_text(line, profile)).take(MIN_FRAMED_LINES).count();
    if framed >= MIN_FRAMED_LINES || is_sign_sized(bbox) && has_text_beside(page, bbox, profile) {
        return false;
    }
    let has_its_own = || group.pieces.iter().any(|piece| !is_repeated(piece)) || are_labels(&texts_inside(page, bbox), profile);
    let is_in_text_area = || text_area.is_some_and(|area| encloses_middle(area, bbox) && bbox.top <= area.top + PLACE_TOLERANCE);
    has_caption(page, bbox, profile) || has_its_own() && (is_between_lines(page, bbox) || is_in_text_area())
}

fn encloses_middle(outer: &BoundingBox, inner: &BoundingBox) -> bool {
    (outer.left..=outer.right).contains(&((inner.left + inner.right) / 2.0)) && (outer.bottom..=outer.top).contains(&middle(inner))
}

/// Where the text stands on most pages, without their heads and feet.
fn usual_text_area(pages: &PagesByIndex<'_>) -> Option<BoundingBox> {
    let areas: Vec<BoundingBox> = pages.0.values().filter_map(|page| page.content_lines().map(line_box).reduce(BoundingBox::union)).collect();
    let usual = |edge: fn(&BoundingBox) -> f32, from_high: bool| {
        let mut edges: Vec<f32> = areas.iter().map(edge).collect();
        edges.sort_by(|one, other| if from_high { other.total_cmp(one) } else { one.total_cmp(other) });
        edges.get((edges.len() as f32 * USUAL_SHARE) as usize).copied()
    };
    Some(BoundingBox {
        left: usual(|area| area.left, false)?,
        bottom: usual(|area| area.bottom, false)?,
        right: usual(|area| area.right, true)?,
        top: usual(|area| area.top, true)?,
    })
}

// ---- the same at any place ----

/// Small pictures by their content.
fn pictures(graphics: &[PageGraphic]) -> Repeating<&PageGraphic> {
    let mut pictures: BTreeMap<Look, Vec<Occurrence<&PageGraphic>>> = BTreeMap::new();
    for graphic in graphics.iter().filter(|graphic| graphic.bbox.width() <= MAX_ICON_WIDTH) {
        if let GraphicKind::Image { fingerprint } = graphic.kind {
            pictures.entry(Look::Picture(fingerprint)).or_default().push(Occurrence { page: graphic.pdf_page, bbox: graphic.bbox, what: graphic });
        }
    }
    pictures.into_iter().collect()
}

/// Small drawings made of pieces, as a sign beside the notes of a book is: each with its pieces when there are enough of them.
fn signs<'a>(graphics: &'a [PageGraphic], limits: &WorkLimits<'_>) -> AppResult<Repeating<Vec<&'a PageGraphic>>> {
    let is_long = |piece: &PageGraphic| piece.bbox.width().max(piece.bbox.height()) > MAX_EMBLEM_HEIGHT;
    let mut by_page: BTreeMap<u32, Vec<&PageGraphic>> = BTreeMap::new();
    for piece in graphics.iter().filter(|piece| !matches!(piece.kind, GraphicKind::Image { .. }) && !is_long(piece)) {
        by_page.entry(piece.pdf_page).or_default().push(piece);
    }
    let mut signs: BTreeMap<Emblem, Vec<Occurrence<Vec<&PageGraphic>>>> = BTreeMap::new();
    for (page, pieces) in by_page {
        limits.check()?;
        for group in group_pieces(&pieces) {
            let sides = [group.bbox.width(), group.bbox.height()];
            let is_sign = sides.iter().all(|side| (MIN_FIGURE_SIDE..=MAX_EMBLEM_HEIGHT).contains(side));
            let Some(emblem) = emblem_of(&group).filter(|_| is_sign) else { continue };
            let what = if group.pieces.len() >= MIN_SIGN_PIECES { group.pieces } else { Vec::new() };
            signs.entry(emblem).or_default().push(Occurrence { page, bbox: group.bbox, what });
        }
    }
    Ok(signs.into_iter().map(|(emblem, occurrences)| (look_of(emblem), occurrences)).collect())
}

pub fn emblem_of(group: &Group<'_>) -> Option<Emblem> {
    let is_small = group.bbox.height() <= MAX_EMBLEM_HEIGHT && group.pieces.iter().all(|piece| !is_picture(piece));
    is_small.then(|| (group.pieces.len(), group.bbox.width().round() as i32, group.bbox.height().round() as i32))
}

pub fn look_of((_, width, height): Emblem) -> Look {
    Look::Drawing(width, height)
}
