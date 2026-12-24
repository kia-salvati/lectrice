//! Rule 21: figures. The pictures and drawn shapes of a page that stand close together are one figure, unless they only
//! decorate the page or frame text (boxes, code backgrounds, table grids). Labels inside a figure belong to the picture.

use std::cell::LazyCell;
use std::collections::{BTreeMap, HashMap, HashSet};

use super::beside_text;
use super::decoration::{Decoration, Emblem, Occurrence, PagesByIndex, emblem_of, look_of};
use super::fonts::FontStyle;
use super::line_kinds::{ends_sentence, is_figure_caption, is_table_caption, list_glyph_length, starts_lowercase};
use super::lines::{Edges, Line, LineRole, Piece};
use super::page::{Page, PageRole};
use super::profile::Profile;
use crate::deadline::WorkLimits;
use crate::error::AppResult;
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, TextRun};

/// Pieces closer than this many points belong to one figure…
const GROUP_GAP: f32 = 8.0;
/// …and a curve or slanted line this close: a connector ends a little short of the boxes it joins.
const CONNECTOR_GAP: f32 = 16.0;
/// More pieces than this are not compared with each other: those that start at the same place of a page are taken as one.
const MAX_GROUPED_PIECES: usize = 1500;
/// Places twice as wide each time, until there are so few. After the last round one place is larger than any page.
const MAX_CROWD_PARTS: usize = 400;
const MAX_PLACE_ROUNDS: i32 = 12;
/// A piece this many places long is no part of one.
const MAX_PLACES_PER_PIECE: f32 = 4.0;
/// Icons and rules are smaller than this in one direction.
pub(super) const MIN_FIGURE_SIDE: f32 = 24.0;
/// A line of text as an image is lower than that, but higher than a rule, and at least so many times as wide as high.
const MIN_STRIP_HEIGHT: f32 = 6.0;
const MIN_STRIP_RATIO: f32 = 2.5;
/// More of them than this on a page are not compared with each other.
const MAX_STRIPS: usize = 60;
/// A drawn box smaller than this is a tick box or a table cell.
const MIN_BOX_SIDE: f32 = 12.0;
/// Tables have no curves or slanted lines; with so many of them, labels side by side are no rows of a table.
const MIN_DRAWN_SHAPES: usize = 5;
/// So many symbols close together are a drawing.
const MIN_SYMBOLS: usize = 3;
/// Places are compared to this many points.
const PLACE_TOLERANCE: f32 = 4.0;
/// Graphics covering this share of the page are its background when the page is full of text.
const BACKGROUND_SHARE: f32 = 0.8;
const MIN_WORDS_OVER_BACKGROUND: usize = 60;
/// A line with this many words about the size of the body is running text, not a label.
const MIN_PROSE_WORDS: usize = 6;
const MIN_PROSE_SIZE_RATIO: f32 = 0.85;
/// This many lines of running text or code make a group a frame around text.
const MIN_FRAMED_LINES: usize = 2;
/// A line of this many words in a box is a phrase, more than a label.
const MIN_PHRASE_WORDS: usize = 3;
/// Boxes closer than this touch: the cells of a drawing, not cards.
const MAX_TOUCHING_GAP: f32 = 1.5;
/// An arrow, a bullet or the number of a step between boxes: thin, or small on both sides.
const MAX_CONNECTOR_THICKNESS: f32 = 3.0;
const MAX_CONNECTOR_SIDE: f32 = 30.0;
/// So many labelled boxes that touch, in so many rows of different layouts, are the fields of a drawing.
const MIN_FIELDS: usize = 4;
const MIN_FIELD_ROWS: usize = 3;
/// The marks of a list (dots of a timeline) are narrower than this share of the page, and the text of each row starts within
/// this many sizes of them, on its row.
const MAX_MARKER_SHARE: f32 = 0.25;
const MAX_MARKER_GAP_RATIO: f32 = 3.0;
const MAX_MARKER_ROW_RATIO: f32 = 0.5;
const MIN_MARKED_ITEMS: usize = 2;
/// Labels under or over a drawing, apart from it by up to this many points, belong to it (a drawing cut in parts).
const MAX_PART_GAP: f32 = 16.0;
/// …and share this much of the narrower width with it.
const MIN_SHARED_WIDTH: f32 = 0.5;
/// A box up to this many times the text size high, right behind a line, is a highlight.
const MAX_HIGHLIGHT_HEIGHT_RATIO: f32 = 1.7;
const MAX_UNDERLINE_HEIGHT: f32 = 2.5;
const MAX_UNDERLINE_DROP_RATIO: f32 = 0.4;
/// A picture is the background of a text box when running text covers this share of its height.
const MIN_COVERED_SHARE: f32 = 0.5;
/// A caption sits this close to its figure.
const MAX_CAPTION_GAP: f32 = 40.0;
/// Labels beside a drawing sit this close to it and have few words, in another font or size than the body.
const MAX_LABEL_GAP: f32 = 10.0;
/// The words of a chart in the type of the text: an axis stands this close under it, a legend this close beside it.
const MAX_AXIS_GAP: f32 = 16.0;
const MAX_LEGEND_GAP: f32 = 40.0;
const MAX_AXIS_WORDS: usize = 2;
/// The title of a chart stands over its middle, give or take this share of its width.
const MAX_TITLE_GAP: f32 = 32.0;
const MAX_TITLE_SHIFT: f32 = 0.25;
const MAX_LABEL_WORDS: usize = 4;
/// A label in another typeface and smaller than the text can be a short sentence.
const MAX_SET_APART_LABEL_WORDS: usize = 8;
const MAX_LABEL_SIZE_RATIO: f32 = 0.95;
const MAX_PARAGRAPH_PITCH_RATIO: f32 = 1.6;
/// The lines of a caption start at one edge, give or take this many points.
const SAME_CAPTION_EDGE: f32 = 1.0;
/// Larger type than this, in shares of the text's size, is a heading.
const MAX_HEADING_FREE_RATIO: f32 = 1.1;
/// A figure takes in the labels near it, then those near the larger box, this many times over. Real labels are all
/// found in two or three rounds; a chain of thousands of them, built to keep the cleaner busy, ends here.
const MAX_LABEL_ROUNDS: usize = 6;
/// Rows of a table have at least this many cells and stand at most this many sizes apart; each is compared with this
/// many rows under it at most.
const MIN_TABLE_ROW_CELLS: usize = 3;
const MAX_TABLE_ROW_PITCH_RATIO: f32 = 6.0;
const MAX_TABLE_NEIGHBOURS: usize = 50;
const MAX_LINES_OF_A_CAPTION: usize = 6;
/// A drawing takes in at most this many lines of its own words between its caption and itself.
const MAX_LINES_OVER_DRAWING: usize = 8;
/// A rule this thin and more than this many times as wide as the drawing beside it is the edge of a table or a note box.
const MAX_LONG_RULE_THICKNESS: f32 = 4.5;
const MIN_LONG_RULE_RATIO: f32 = 2.5;
/// So many boxes without text make a drawing without any curve.
const MIN_TEXTLESS_BOXES: usize = 3;
/// A page with more pictures than this is no page of text with pictures beside it.
const MAX_PICTURES_BESIDE_TEXT: usize = 60;
/// A PDF is untrusted input: a small file can draw millions of pictures. The figures after this many are left out.
const MAX_FIGURES_PER_DOCUMENT: usize = 10_000;

/// Finds each page's figures (top to bottom) and marks the lines inside them. A page with a figure is a body page even
/// when it has no text.
pub fn take_figures(pages: &mut [Page], graphics: &[PageGraphic], profile: &Profile, limits: &WorkLimits<'_>) -> AppResult<HashMap<u32, Vec<BoundingBox>>> {
    let mut decoration = Decoration::of(&PagesByIndex::of(pages), graphics, profile, limits)?;
    let is_icon = |graphic: &PageGraphic| decoration.is_icon(graphic);
    let mut by_page: HashMap<u32, Vec<&PageGraphic>> = HashMap::new();
    for graphic in graphics.iter().filter(|graphic| !decoration.holds(graphic)) {
        by_page.entry(graphic.pdf_page).or_default().push(graphic);
    }
    let mut found_on: Vec<(usize, Vec<Figure>)> = Vec::new();
    for (position, page) in pages.iter().enumerate().filter(|(_, page)| page.role == PageRole::Empty || !page.role.is_dropped()) {
        limits.check()?;
        let Some(pieces) = by_page.get(&page.index) else { continue };
        let mut found = page_figures(page, pieces, &is_icon, profile);
        found.sort_by(|a, b| b.bbox.top.total_cmp(&a.bbox.top).then(a.bbox.left.total_cmp(&b.bbox.left)));
        found_on.push((position, found));
    }
    let emblems = repeated_emblems(&mut decoration, pages, &found_on, profile, limits)?;
    let mut figures = HashMap::new();
    let mut room = MAX_FIGURES_PER_DOCUMENT;
    for (position, found) in found_on {
        let mut found: Vec<Figure> =
            found.into_iter().enumerate().filter(|(index, _)| !emblems.contains(&(position, *index))).map(|(_, figure)| figure).collect();
        found.truncate(room);
        if found.is_empty() {
            continue;
        }
        room -= found.len();
        let page = &mut pages[position];
        let mut inside: Vec<usize> = {
            let running = running_lines(page, profile);
            let is_label = |line: &Line| !is_text(line, profile) && !is_text_beside_a_block(line, profile) && !ends_a_paragraph(line, &running);
            let is_inside = |line: &Line| found.iter().any(|figure| figure.holds_text && contains(&figure.bbox, line));
            let is_own_word = |line: &Line| found.iter().flat_map(|figure| &figure.words).any(|words| contains(words, line));
            let hidden = |line: &Line| line.is_content() && !is_table_in_text(line) && (is_inside(line) && is_label(line) || is_own_word(line));
            (0..page.lines.len()).filter(|index| hidden(&page.lines[*index])).collect()
        };
        keep_sentences_whole(&page.lines, &mut inside);
        for index in inside {
            page.lines[index].role = LineRole::InsideFigure;
        }
        if page.role == PageRole::Empty {
            page.role = PageRole::Body;
        }
        figures.insert(page.index, found.into_iter().map(|figure| figure.bbox).collect());
    }
    Ok(figures)
}

/// Where the pictures and drawings of a page stand, as far as they can be told before its lines are known: the photos and shapes that
/// hold no text of `runs`, joined as those of a figure are.
pub fn pictures_among(graphics: &[&PageGraphic], runs: &[&TextRun]) -> Vec<BoundingBox> {
    // Nothing is looked for beside so many texts.
    if runs.len() > beside_text::MAX_RUNS {
        return Vec::new();
    }
    let is_long = |bbox: &BoundingBox| bbox.width().max(bbox.height()) >= MIN_STRIP_HEIGHT;
    let is_rule = |graphic: &PageGraphic| graphic.kind == GraphicKind::Straight && graphic.bbox.width().min(graphic.bbox.height()) <= MAX_CONNECTOR_THICKNESS;
    let mut texts: Vec<&BoundingBox> = runs.iter().map(|run| &run.bbox).collect();
    texts.sort_by(|one, other| one.left.total_cmp(&other.left));
    let holds_text = |bbox: &BoundingBox| {
        let from = texts.partition_point(|text| text.left < bbox.left - 1.0);
        texts[from..].iter().take_while(|text| text.left < bbox.right).any(|text| encloses(bbox, text))
    };
    let pieces: Vec<&PageGraphic> = graphics.iter().copied().filter(|piece| is_long(&piece.bbox) && !is_rule(piece) && !holds_text(&piece.bbox)).collect();
    let is_picture = |group: &Group| {
        let is_drawn = group.pieces.len() >= MIN_TEXTLESS_BOXES || group.pieces.iter().any(|piece| piece.kind != GraphicKind::Straight);
        is_drawn && group.bbox.width().min(group.bbox.height()) >= MIN_FIGURE_SIDE
    };
    let pictures: Vec<BoundingBox> = group_pieces(&pieces).into_iter().filter(is_picture).map(|group| group.bbox).collect();
    if pictures.len() > MAX_PICTURES_BESIDE_TEXT { Vec::new() } else { pictures }
}

/// The text under or over a picture in a box can have a line so close to it that it looks like a label. It is read with the rest of its
/// sentence. `inside`: the lines in a picture, from the first.
fn keep_sentences_whole(lines: &[Line], inside: &mut Vec<usize>) {
    let goes_on = |upper: usize, lower: usize| {
        let (Some(upper), Some(lower)) = (lines.get(upper), lines.get(lower)) else { return false };
        let is_one_text = upper.in_box && upper.region == lower.region && upper.font == lower.font && (upper.size - lower.size).abs() < f32::EPSILON;
        let is_next = (0.0..=lower.size * MAX_PARAGRAPH_PITCH_RATIO).contains(&(upper.baseline - lower.baseline));
        is_one_text && is_next && starts_lowercase(&lower.text) && !ends_sentence(&upper.text)
    };
    for _ in 0..MAX_LINES_OF_A_CAPTION {
        let taken: HashSet<usize> = inside.iter().copied().collect();
        let is_cut = |index: usize| {
            index > 0 && !taken.contains(&(index - 1)) && goes_on(index - 1, index) || !taken.contains(&(index + 1)) && goes_on(index, index + 1)
        };
        inside.retain(|index| !is_cut(*index));
        if inside.len() == taken.len() {
            break;
        }
    }
}

struct Figure {
    bbox: BoundingBox,
    /// The lines inside are labels of the picture (not so for a title printed over a full-page picture).
    holds_text: bool,
    /// Of a small drawing: what tells it from another, and its place without its labels.
    emblem: Option<(Emblem, BoundingBox)>,
    /// Lines of the drawing's own words taken in between its caption and itself: hidden even when they read as text.
    words: Vec<BoundingBox>,
}

/// Which of the figures (by their place in `found_on` and `Figure`s) are the sign beside every tip, drawn line by line: the same small
/// drawing on several pages is decoration, like a repeated icon.
fn repeated_emblems(
    decoration: &mut Decoration,
    pages: &[Page],
    found_on: &[(usize, Vec<Figure>)],
    profile: &Profile,
    limits: &WorkLimits<'_>,
) -> AppResult<HashSet<(usize, usize)>> {
    let mut by_emblem: BTreeMap<Emblem, Vec<Occurrence<(usize, usize)>>> = BTreeMap::new();
    for (position, figures) in found_on {
        for (index, (emblem, bbox)) in figures.iter().enumerate().filter_map(|(index, figure)| Some((index, figure.emblem?))) {
            by_emblem.entry(emblem).or_default().push(Occurrence { page: pages[*position].index, bbox, what: (*position, index) });
        }
    }
    let by_look = by_emblem.into_iter().map(|(emblem, occurrences)| (look_of(emblem), occurrences));
    Ok(decoration.decorating(&PagesByIndex::of(pages), by_look, profile, limits)?.into_iter().collect())
}

// ---- grouping ----

#[derive(Debug, Clone)]
pub(super) struct Group<'a> {
    pub(super) bbox: BoundingBox,
    pub(super) pieces: Vec<&'a PageGraphic>,
    /// How close other pieces must be to join it.
    reach: f32,
}

fn page_figures(page: &Page, pieces: &[&PageGraphic], is_icon: &dyn Fn(&PageGraphic) -> bool, profile: &Profile) -> Vec<Figure> {
    let page_area = page.width * page.height;
    let covers_page = |graphic: &PageGraphic| graphic.bbox.width() * graphic.bbox.height() >= page_area * BACKGROUND_SHARE;
    let (backgrounds, mut pieces): (Vec<&PageGraphic>, Vec<&PageGraphic>) = pieces.iter().partition(|graphic| covers_page(graphic));
    drop_text_highlights(page, &mut pieces);
    drop_text_frames(page, &mut pieces, profile);
    let strips = text_strips(page, &pieces, is_icon);
    drop_lone_icons(&mut pieces, is_icon);
    let words: usize = page.content_lines().map(Line::word_count).sum();
    let picture_behind = backgrounds.iter().find(|graphic| matches!(graphic.kind, GraphicKind::Image { .. }));
    if let Some(picture) = picture_behind
        && words < MIN_WORDS_OVER_BACKGROUND
    {
        return vec![Figure { bbox: picture.bbox, holds_text: false, emblem: None, words: Vec::new() }];
    }

    let labels = label_boxes(page, profile);
    let mut captions: Vec<&Line> = page.content_lines().filter(|line| is_figure_caption(&line.text) || is_table_caption(&line.text)).collect();
    captions.sort_by(|one, other| middle_height(one).total_cmp(&middle_height(other)));
    let mut figures: Vec<Figure> = zones_under_captions(page, &labels)
        .into_iter()
        .filter_map(|zone| {
            let inside: Vec<&PageGraphic> = pieces.iter().copied().filter(|piece| zone.holds(&piece.bbox)).collect();
            let drawn = inside.iter().map(|piece| piece.bbox).reduce(BoundingBox::union)?;
            let in_zone = labels.iter().filter(|label| zone.holds(&label.bbox));
            let is_drawing = drawn.width() >= MIN_FIGURE_SIDE && drawn.height() >= MIN_FIGURE_SIDE;
            is_drawing.then(|| Figure {
                bbox: on_page(in_zone.fold(drawn, |bbox, label| bbox.union(label.bbox)), page),
                holds_text: true,
                emblem: None,
                words: Vec::new(),
            })
        })
        .collect();
    pieces.retain(|piece| !figures.iter().any(|figure| gap(&figure.bbox, &piece.bbox) <= 0.0));
    let page_words = PageWords { labels, captions };
    let mut parts = Vec::new();
    let texts = LazyCell::new(|| TextPlaces::of(page));
    let joined = joined_boxes(&texts, &pieces);
    for group in join_bars(group_pieces(&pieces), &bar_rows(&pieces)).into_iter().map(without_long_rules) {
        let drawn = with_labels(&group, page, &page_words, profile);
        if is_figure(&group, &drawn.bbox, page, profile, &texts, &joined) {
            figures.push(drawn);
            continue;
        }
        let over_a_key = drawings_over_a_key(&group, &texts).into_iter().map(|drawing| (with_labels(&drawing, page, &page_words, profile), drawing));
        let mut over_a_key = over_a_key.filter(|(drawn, drawing)| is_figure(drawing, &drawn.bbox, page, profile, &texts, &joined)).peekable();
        if over_a_key.peek().is_some() {
            figures.extend(over_a_key.map(|(drawn, _)| drawn));
        } else if holds_only_labels(&group, page, profile) {
            parts.push(group.bbox);
        } else {
            // A picture inside or next to a text box is still a figure.
            let images: Vec<&PageGraphic> = group.pieces.iter().copied().filter(|piece| is_picture(piece)).collect();
            figures.extend(
                group_pieces(&images)
                    .into_iter()
                    .map(|group| (with_labels(&group, page, &page_words, profile), group))
                    .filter(|(drawn, group)| is_figure(group, &drawn.bbox, page, profile, &texts, &joined))
                    .map(|(drawn, _)| drawn),
            );
            // So is a chart in a panel among text boxes: its bars and the lines that touch them, without the panel.
            let rows = bar_rows(&group.pieces);
            let textless: Vec<&PageGraphic> = if rows.is_empty() { Vec::new() } else { texts.textless_pieces(&group) };
            for row in rows {
                let chart: Vec<&PageGraphic> =
                    textless.iter().copied().filter(|piece| gap(&piece.bbox, &row) <= GROUP_GAP && !encloses(&piece.bbox, &row)).collect();
                let bbox = chart.iter().map(|piece| piece.bbox).fold(row, BoundingBox::union);
                if bbox.width() >= MIN_FIGURE_SIDE && bbox.height() >= MIN_FIGURE_SIDE {
                    figures.push(with_labels(&Group { bbox, pieces: chart, reach: GROUP_GAP }, page, &page_words, profile));
                }
            }
        }
    }
    // A part joined to a drawing may bring the next one in reach.
    while let Some((part, figure)) = parts.iter().enumerate().find_map(|(index, part)| {
        let overlaps_sideways = |figure: &Figure| {
            let shared = figure.bbox.right.min(part.right) - figure.bbox.left.max(part.left);
            shared >= part.width().min(figure.bbox.width()) * MIN_SHARED_WIDTH
        };
        figures.iter().position(|figure| gap(&figure.bbox, part) <= MAX_PART_GAP && overlaps_sideways(figure)).map(|figure| (index, figure))
    }) {
        let part = parts.swap_remove(part);
        figures[figure].bbox = figures[figure].bbox.union(part);
    }
    for strip in strips {
        if !figures.iter().any(|figure| gap(&figure.bbox, &strip) <= 0.0) {
            figures.push(Figure { bbox: on_page(strip, page), holds_text: false, emblem: None, words: Vec::new() });
        }
    }
    let figures = merge_overlapping(figures);
    // A page whose words are all drawn is one picture, not one for each word.
    let has_words = page.content_lines().any(|line| line.text.contains(char::is_alphanumeric));
    if has_words || figures.len() < 2 { figures } else { figures.into_iter().reduce(union).into_iter().collect() }
}

fn union(one: Figure, other: Figure) -> Figure {
    Figure { bbox: one.bbox.union(other.bbox), holds_text: one.holds_text || other.holds_text, emblem: None, words: [one.words, other.words].concat() }
}

/// Word processors draw a box behind each line of text (a highlight, often white). It belongs to the text, not to a figure.
fn drop_text_highlights(page: &Page, pieces: &mut Vec<&PageGraphic>) {
    let mut lines: Vec<&Line> = page.content_lines().collect();
    lines.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    pieces.retain(|piece| {
        let first_above = lines.partition_point(|line| line.baseline < piece.bbox.bottom);
        let mut near = lines[first_above..].iter().take_while(|line| line.baseline <= piece.bbox.top);
        let is_underline = || {
            let next = lines.partition_point(|line| line.baseline < piece.bbox.top);
            piece.bbox.height() <= MAX_UNDERLINE_HEIGHT && lines.get(next).is_some_and(|line| is_under(&piece.bbox, line))
        };
        piece.kind != GraphicKind::Straight || !(near.any(|line| fits_line(&piece.bbox, line)) || is_underline())
    });
}

/// The bars of a chart don't touch: boxes of one width that stand on one line (or of one height that start at one edge) at even
/// distances are drawn as one. Gives the box around each such row.
fn bar_rows(pieces: &[&PageGraphic]) -> Vec<BoundingBox> {
    let near = |one: f32, other: f32| (one - other).abs() <= BAR_TOLERANCE;
    let bars: Vec<BoundingBox> = pieces
        .iter()
        .filter(|piece| piece.kind == GraphicKind::Straight && piece.bbox.width() >= MIN_BAR_SIDE && piece.bbox.height() >= MIN_BAR_SIDE)
        .map(|piece| piece.bbox)
        .take(MAX_COMPARED_BOXES)
        .collect();
    let rows_of =
        |same: &dyn Fn(&BoundingBox, &BoundingBox) -> bool, distance: &dyn Fn(&BoundingBox, &BoundingBox) -> f32, thickness: &dyn Fn(&BoundingBox) -> f32| {
            let mut rows: Vec<Vec<BoundingBox>> = Vec::new();
            for bar in &bars {
                match rows
                    .iter_mut()
                    .find(|row| same(&row[0], bar) && row.iter().any(|other| (0.0..=thickness(bar) * MAX_BAR_GAP_RATIO).contains(&distance(other, bar))))
                {
                    Some(row) => row.push(*bar),
                    None => rows.push(vec![*bar]),
                }
            }
            rows
        };
    let beside = |one: &BoundingBox, other: &BoundingBox| one.left.max(other.left) - one.right.min(other.right);
    let below = |one: &BoundingBox, other: &BoundingBox| one.bottom.max(other.bottom) - one.top.min(other.top);
    let standing = rows_of(&|one, other| near(one.width(), other.width()) && near(one.bottom, other.bottom), &beside, &BoundingBox::width);
    let lying = rows_of(&|one, other| near(one.height(), other.height()) && near(one.left, other.left), &below, &BoundingBox::height);
    // Boxes of one size in a row are cells or buttons.
    let differs = |row: &[BoundingBox]| row.iter().any(|bar| !near(bar.height(), row[0].height()) || !near(bar.width(), row[0].width()));
    standing.into_iter().chain(lying).filter(|row| row.len() >= MIN_BARS && differs(row)).filter_map(|row| row.into_iter().reduce(BoundingBox::union)).collect()
}

/// An icon that the book repeats (a bird beside each tip) is decoration where it stands alone. The symbols of a network diagram repeat
/// too, but they are joined by lines or stand beside each other.
fn drop_lone_icons(pieces: &mut Vec<&PageGraphic>, is_icon: &dyn Fn(&PageGraphic) -> bool) {
    if !pieces.iter().any(|piece| is_icon(piece)) {
        return;
    }
    if pieces.len() > MAX_GROUPED_PIECES {
        return pieces.retain(|piece| !is_icon(piece));
    }
    let groups = group_pieces(pieces);
    let is_part_of_a_drawing = |group: &Group<'_>| {
        let icons = group.pieces.iter().filter(|piece| is_icon(piece)).count();
        let others = group.pieces.iter().filter(|piece| !is_icon(piece) && piece.kind != GraphicKind::Straight).count();
        let lines = group.pieces.len() - icons - others;
        icons >= MIN_SYMBOLS || icons >= 2 && others + lines > 0 || others >= MIN_SYMBOLS
    };
    let kept: Vec<*const PageGraphic> =
        groups.iter().filter(|group| is_part_of_a_drawing(group)).flat_map(|group| &group.pieces).map(|piece| std::ptr::from_ref(*piece)).collect();
    pieces.retain(|piece| !is_icon(piece) || kept.contains(&std::ptr::from_ref(*piece)));
}

/// The frame of a note box can reach over the picture above it (its box goes on from page to page), and would pull it and all
/// the text between into one figure.
pub(super) fn drop_text_frames(page: &Page, pieces: &mut Vec<&PageGraphic>, profile: &Profile) {
    let mut text: Vec<&Line> = page.content_lines().filter(|line| is_text(line, profile)).collect();
    text.sort_by(|one, other| middle_height(one).total_cmp(&middle_height(other)));
    pieces.retain(|piece| {
        let from = text.partition_point(|line| middle_height(line) < piece.bbox.bottom);
        let level = text[from..].iter().take_while(|line| middle_height(line) <= piece.bbox.top);
        piece.kind != GraphicKind::Straight || level.filter(|line| contains(&piece.bbox, line)).take(MIN_FRAMED_LINES).count() < MIN_FRAMED_LINES
    });
}

/// No more than a line high, and beginning and ending about where the line does (or where one of its words does).
fn fits_line(bbox: &BoundingBox, line: &Line) -> bool {
    let slack = line.size;
    // Between two texts of the line stands the bar of a chart, not a highlight.
    bbox.height() <= line.size * MAX_HIGHLIGHT_HEIGHT_RATIO && bbox.left >= line.left - slack && bbox.right <= line.right + slack && is_behind_text(bbox, line)
}

fn is_behind_text(bbox: &BoundingBox, line: &Line) -> bool {
    let behind_text: f32 = line.pieces.iter().map(|piece| (piece.right.min(bbox.right) - piece.left.max(bbox.left)).max(0.0)).sum();
    behind_text >= bbox.width() * MIN_COVERED_SHARE
}

/// The rule under a link, or under a whole line; an arrow between two words of a line is no underline.
fn is_under(bbox: &BoundingBox, line: &Line) -> bool {
    let near = line.baseline - bbox.top <= line.size * MAX_UNDERLINE_DROP_RATIO && bbox.left >= line.left - line.size && bbox.right <= line.right + line.size;
    near && is_behind_text(bbox, line)
}

pub(super) fn group_pieces<'a>(pieces: &[&'a PageGraphic]) -> Vec<Group<'a>> {
    joined_groups(pieces, |piece| if piece.kind == GraphicKind::Shape { CONNECTOR_GAP } else { GROUP_GAP })
}

/// Pieces at most `reach` apart are one group.
pub(super) fn group_within<'a>(pieces: &[&'a PageGraphic], reach: f32) -> Vec<Group<'a>> {
    joined_groups(pieces, |_| reach)
}

fn joined_groups<'a>(pieces: &[&'a PageGraphic], reach_of: impl Fn(&PageGraphic) -> f32) -> Vec<Group<'a>> {
    let single = |piece: &&'a PageGraphic| Group { bbox: piece.bbox, pieces: vec![*piece], reach: reach_of(piece) };
    let parts = if pieces.len() > MAX_GROUPED_PIECES { parts_by_place(pieces.iter().map(single)) } else { pieces.iter().map(single).collect() };
    let mut groups: Vec<Group<'a>> = Vec::new();
    for mut joined in parts {
        // A joined group may now reach groups it didn't touch before.
        while let Some(near) = groups.iter().position(|group| gap(&group.bbox, &joined.bbox) <= group.reach.max(joined.reach)) {
            let group = groups.swap_remove(near);
            joined.bbox = joined.bbox.union(group.bbox);
            joined.pieces.extend(group.pieces);
            joined.reach = joined.reach.max(group.reach);
        }
        groups.push(joined);
    }
    groups
}

/// Joins the parts of a page full of them (a map, a cloud of dots) that start at the same place. They are so close that they belong to
/// one group, unless a page has too many places too: then they grow.
fn parts_by_place<'a>(parts: impl Iterator<Item = Group<'a>>) -> Vec<Group<'a>> {
    let mut parts: Vec<Group<'a>> = parts.collect();
    for side in (0..MAX_PLACE_ROUNDS).map(|round| GROUP_GAP * 2.0_f32.powi(round)) {
        if parts.len() <= MAX_CROWD_PARTS {
            break;
        }
        let place_of = |edge: f32| (edge / side).floor() as i64;
        let mut by_place: BTreeMap<(i64, i64), Group<'a>> = BTreeMap::new();
        let mut joined = Vec::new();
        for part in parts {
            if part.bbox.width().max(part.bbox.height()) > side * MAX_PLACES_PER_PIECE {
                joined.push(part);
                continue;
            }
            let place = (place_of(part.bbox.bottom), place_of(part.bbox.left));
            match by_place.get_mut(&place) {
                Some(group) => {
                    group.bbox = group.bbox.union(part.bbox);
                    group.pieces.extend(part.pieces);
                    group.reach = group.reach.max(part.reach);
                }
                None => _ = by_place.insert(place, part),
            }
        }
        joined.extend(by_place.into_values());
        parts = joined;
    }
    parts
}

/// The group without the thin rules that reach far past its other pieces on both sides (a table's last border, the rule
/// over a note box): such a rule would stretch a small drawing across the page and take the text over it as its labels.
fn without_long_rules(group: Group<'_>) -> Group<'_> {
    let is_rule = |piece: &&PageGraphic| piece.kind == GraphicKind::Straight && piece.bbox.height() <= MAX_LONG_RULE_THICKNESS;
    let Some(drawing) = group.pieces.iter().filter(|piece| !is_rule(piece)).map(|piece| piece.bbox).reduce(BoundingBox::union) else { return group };
    // Word processors draw a rule cell by cell: pieces at one height that touch are one rule.
    let mut rules: Vec<BoundingBox> = group.pieces.iter().filter(|piece| is_rule(piece)).map(|piece| piece.bbox).collect();
    rules.sort_by(|one, other| one.top.round().total_cmp(&other.top.round()).then(one.left.total_cmp(&other.left)));
    let mut chains: Vec<BoundingBox> = Vec::new();
    for rule in rules {
        match chains.last_mut() {
            Some(chain) if (chain.top - rule.top).abs() <= MAX_UNDERLINE_HEIGHT && rule.left - chain.right <= MAX_TOUCHING_GAP => *chain = chain.union(rule),
            _ => chains.push(rule),
        }
    }
    let rule_width = |piece: &BoundingBox| chains.iter().find(|chain| encloses(chain, piece)).map_or(piece.width(), BoundingBox::width);
    let is_long = |piece: &&PageGraphic| is_rule(piece) && rule_width(&piece.bbox) > drawing.width() * MIN_LONG_RULE_RATIO;
    if !group.pieces.iter().any(is_long) {
        return group;
    }
    let pieces: Vec<&PageGraphic> = group.pieces.iter().copied().filter(|piece| !is_long(piece)).collect();
    let bbox = pieces.iter().map(|piece| piece.bbox).fold(drawing, BoundingBox::union);
    Group { bbox, pieces, reach: group.reach }
}

/// All groups that stand in one row of bars are one chart.
fn join_bars<'a>(groups: Vec<Group<'a>>, rows: &[BoundingBox]) -> Vec<Group<'a>> {
    rows.iter().fold(groups, |groups, row| {
        let (inside, mut others): (Vec<Group<'a>>, Vec<Group<'a>>) = groups.into_iter().partition(|group| gap(&group.bbox, row) < 0.0);
        others.extend(inside.into_iter().reduce(|one, other| Group {
            bbox: one.bbox.union(other.bbox),
            pieces: [one.pieces, other.pieces].concat(),
            reach: one.reach.max(other.reach),
        }));
        others
    })
}

fn merge_overlapping(figures: Vec<Figure>) -> Vec<Figure> {
    let mut merged: Vec<Figure> = Vec::new();
    for mut figure in figures {
        while let Some(index) = merged.iter().position(|other| gap(&other.bbox, &figure.bbox) <= 0.0) {
            figure = union(figure, merged.swap_remove(index));
        }
        merged.push(figure);
    }
    merged
}

/// The larger of the horizontal and vertical distance; negative when the boxes overlap.
fn gap(a: &BoundingBox, b: &BoundingBox) -> f32 {
    let across = a.left.max(b.left) - a.right.min(b.right);
    let along = a.bottom.max(b.bottom) - a.top.min(b.top);
    across.max(along)
}

// ---- what a group is ----

/// A map or a drawing with its key close under it, whose names would make the group text: the large pieces without text, more than
/// one and not all plain boxes.
fn drawings_over_a_key<'a>(group: &Group<'a>, texts: &TextPlaces<'_>) -> Vec<Group<'a>> {
    let is_large = |piece: &PageGraphic| piece.bbox.width() >= MIN_FIGURE_SIDE && piece.bbox.height() >= MIN_FIGURE_SIDE;
    if !group.pieces.iter().any(|piece| piece.kind == GraphicKind::Shape && is_large(piece)) {
        return Vec::new();
    }
    let large: Vec<&PageGraphic> = texts.textless_pieces(group).into_iter().filter(|piece| is_large(piece) && !is_picture(piece)).collect();
    let is_drawn = |drawing: &Group<'_>| drawing.pieces.len() > 1 && drawing.pieces.iter().any(|piece| piece.kind == GraphicKind::Shape);
    group_pieces(&large).into_iter().filter(is_drawn).collect()
}

/// Lines of text that are only there as pictures of themselves (a note, the header of a table), each a flat image with no text
/// on it: too low for a picture, but all the reader can get. Strips side by side or close under each other are one.
fn text_strips(page: &Page, pieces: &[&PageGraphic], is_icon: &dyn Fn(&PageGraphic) -> bool) -> Vec<BoundingBox> {
    let is_strip = |piece: &&&PageGraphic| {
        let (width, height) = (piece.bbox.width(), piece.bbox.height());
        matches!(piece.kind, GraphicKind::Image { .. }) && (MIN_STRIP_HEIGHT..MIN_FIGURE_SIDE).contains(&height) && width >= height * MIN_STRIP_RATIO
    };
    // An empty image with the letters drawn over it can be the same on many pages: the letters are not.
    let has_letters =
        |strip: &&&PageGraphic| pieces.iter().take(MAX_GROUPED_PIECES).any(|piece| piece.kind == GraphicKind::Shape && encloses(&strip.bbox, &piece.bbox));
    let holds_words = |bbox: &BoundingBox| page.content_lines().any(|line| line.pieces.iter().any(|piece| is_in(bbox, piece)));
    let strips = pieces
        .iter()
        .filter(is_strip)
        .filter(|strip| !is_icon(strip) || has_letters(strip))
        .map(|piece| piece.bbox)
        .filter(|bbox| !holds_words(bbox))
        .take(MAX_STRIPS);
    let mut found: Vec<BoundingBox> = Vec::new();
    for strip in strips {
        let mut joined = strip;
        while let Some(near) = found.iter().position(|other| {
            let apart = other.bottom.max(joined.bottom) - other.top.min(joined.top);
            let is_beside = -apart >= other.height().min(joined.height()) * MIN_SHARED_WIDTH;
            is_beside && !holds_words(&other.union(joined)) || gap(other, &joined) <= GROUP_GAP
        }) {
            joined = joined.union(found.swap_remove(near));
        }
        found.push(joined);
    }
    found
}

pub(super) fn is_picture(piece: &PageGraphic) -> bool {
    matches!(piece.kind, GraphicKind::Image { .. }) && piece.bbox.width() >= MIN_FIGURE_SIDE && piece.bbox.height() >= MIN_FIGURE_SIDE
}

/// `with_words`: the group and its labels; a caption stands under the words of an axis.
/// `joined`: the page's boxes that lines or arrows join to others ([`joined_boxes`]).
fn is_figure(group: &Group<'_>, with_words: &BoundingBox, page: &Page, profile: &Profile, texts: &TextPlaces<'_>, joined: &[BoundingBox]) -> bool {
    if group.bbox.width() < MIN_FIGURE_SIDE || group.bbox.height() < MIN_FIGURE_SIDE {
        return false;
    }
    let inside: Vec<&Line> = page.content_lines().filter(|line| contains(&group.bbox, line)).collect();
    let framed: Vec<&&Line> = inside.iter().filter(|line| is_text(line, profile)).collect();
    if group.pieces.iter().any(|piece| is_picture(piece)) {
        // The empty margin of a picture often reaches over a line or two of the text around it.
        let covered: f32 = framed.iter().map(|line| profile.expected_pitch(line.size)).sum();
        return covered < group.bbox.height() * MIN_COVERED_SHARE;
    }
    let captioned = |is_caption: fn(&str) -> bool| page.content_lines().any(|line| is_next_to(with_words, line) && is_caption(&line.text));
    let is_figure_captioned = captioned(is_figure_caption);
    if framed.len() >= MIN_FRAMED_LINES || is_boxed_text(group, texts, is_figure_captioned, joined) || marks_a_list(group, page, profile) {
        return false;
    }
    if is_figure_captioned || is_field_drawing(group, texts) {
        return true;
    }
    let shapes = group.pieces.iter().filter(|piece| piece.kind == GraphicKind::Shape).count();
    // The cells of a table touch; boxes that stand apart are a diagram.
    let is_drawn = shapes >= MIN_DRAWN_SHAPES || separate_boxes(group) >= 2;
    let table_rows = if is_drawn { 0 } else { inside.iter().filter(|line| line.has_cells()).count() };
    if table_rows >= MIN_FRAMED_LINES || captioned(is_table_caption) {
        return false;
    }
    // One rounded or slanted outline with text in it is a callout.
    shapes >= 2 || inside.is_empty() && (shapes > 0 || is_filled_by_boxes(group)) || separate_boxes(group) >= 2
}

/// Cards, tiles, tip boxes, framed lists, the boxes of a slide or a poster, the steps of a process and a framed total: the group's
/// boxes stand apart, each holds text, and every other piece lies inside one or is a connector between them (an arrow, a bullet,
/// the number of a step). Boxes joined by lines or arrows are a diagram's unless their text reads as text (a sentence, a list
/// item, lines set one under the other, a phrase); unjoined ones are text unless a figure caption names them. Narrow boxes wrap
/// their text into short lines, so the lines alone don't show it.
fn is_boxed_text(group: &Group<'_>, texts: &TextPlaces<'_>, captioned: bool, joined: &[BoundingBox]) -> bool {
    let lines_in = |bbox: &BoundingBox| texts.texts_in(bbox);
    let mut boxes: Vec<BoundingBox> = Vec::new();
    for piece in group.pieces.iter().filter(|piece| is_frame(piece)).take(MAX_COMPARED_BOXES) {
        if !texts.has_text(&piece.bbox) || boxes.iter().any(|other| encloses(other, &piece.bbox)) {
            continue;
        }
        // A box drawn twice (its fill, its outline, a shadow) is one box.
        let mut joined = piece.bbox;
        boxes.retain(|other| {
            let same = is_same_place(other, &piece.bbox) || encloses(&piece.bbox, other);
            if same {
                joined = joined.union(*other);
            }
            !same
        });
        boxes.push(joined);
    }
    let apart = boxes.iter().enumerate().all(|(index, one)| boxes[index + 1..].iter().all(|other| gap(one, other) > MAX_TOUCHING_GAP));
    // The bars of a chart in a frame hold no text; the fill behind a card and the strip behind its title do.
    let in_a_box = |piece: &&PageGraphic| {
        let is_filling = !is_frame(piece) || texts.has_text(&piece.bbox);
        is_filling && boxes.iter().any(|frame| encloses(frame, &piece.bbox))
    };
    // An arrow drawn as one shape can be larger than a thin line: it is a connector when it lies in the gap between two boxes.
    let between_boxes = |bbox: &BoundingBox| {
        let outside = |frame: &BoundingBox| gap(frame, bbox) >= -MAX_TOUCHING_GAP;
        let pairs = boxes.iter().enumerate().flat_map(|(index, one)| boxes[index + 1..].iter().map(move |other| one.union(*other)));
        boxes.iter().all(outside) && pairs.take(MAX_COMPARED_BOXES).any(|pair| encloses(&pair, bbox))
    };
    // …and an arrow beside one box, pointing on to the next step of a cycle: outside every box, close to one, and less than
    // half as wide and as high as it.
    let points_from_a_box = |bbox: &BoundingBox| {
        let small_beside = |frame: &BoundingBox| {
            gap(frame, bbox) >= -MAX_TOUCHING_GAP
                && gap(frame, bbox) <= CONNECTOR_GAP
                && bbox.width() * 2.0 <= frame.width()
                && bbox.height() * 2.0 <= frame.height()
        };
        boxes.iter().all(|frame| gap(frame, bbox) >= -MAX_TOUCHING_GAP) && boxes.iter().any(small_beside)
    };
    let is_connector = |piece: &&PageGraphic| {
        let (thin, small) = (piece.bbox.width().min(piece.bbox.height()), piece.bbox.width().max(piece.bbox.height()));
        if is_picture(piece) {
            return false;
        }
        let is_small = thin <= MAX_CONNECTOR_THICKNESS || small <= MAX_CONNECTOR_SIDE;
        // Reading its lines looks at all the text of the page.
        if texts.has_text(&piece.bbox) {
            is_small && lines_in(&piece.bbox).len() == 1
        } else {
            is_small || between_boxes(&piece.bbox) || points_from_a_box(&piece.bbox)
        }
    };
    let is_joined = |bbox: &BoundingBox| joined.iter().any(|piece| encloses(bbox, piece));
    let holds_text = |bbox: &BoundingBox| {
        let inside = lines_in(bbox);
        let words = |text: &BoxText| text.text.split_whitespace().count();
        let is_sentence = |text: &BoxText| ends_sentence(&text.text) && words(text) >= MIN_PHRASE_WORDS;
        let phrase = inside.iter().any(|text| words(text) >= MIN_PHRASE_WORDS);
        // A box that nothing joins to another one (a card, a tile, a framed total, the label of a date) holds text; a box joined
        // to others by lines or arrows is a diagram's, unless what it holds reads as text.
        !inside.is_empty()
            && (!is_joined(bbox) && !captioned
                || is_set_as_text(&inside)
                || phrase
                || inside.iter().any(|text| is_sentence(text) || list_glyph_length(&text.text) > 0))
    };
    !boxes.is_empty() && apart && boxes.iter().all(holds_text) && group.pieces.iter().all(|piece| in_a_box(piece) || is_connector(piece))
}

/// The boxes holding text that a line or an arrow joins to another such box: the piece lies between the two, close to both. A
/// line under a row of boxes (the line of a timeline) joins none of them.
fn joined_boxes(texts: &TextPlaces<'_>, pieces: &[&PageGraphic]) -> Vec<BoundingBox> {
    let holds_text = |bbox: &BoundingBox| texts.has_text(bbox);
    let candidates: Vec<&&PageGraphic> = pieces.iter().filter(|piece| !is_picture(piece)).take(MAX_GROUPED_PIECES).collect();
    let boxes: Vec<BoundingBox> =
        candidates.iter().filter(|piece| is_frame(piece)).map(|piece| piece.bbox).filter(holds_text).take(MAX_COMPARED_BOXES).collect();
    let connectors = candidates.iter().map(|piece| piece.bbox).filter(|bbox| !holds_text(bbox) && !boxes.iter().any(|frame| encloses(frame, bbox)));
    let mut joined = HashSet::new();
    for connector in connectors.take(MAX_COMPARED_BOXES) {
        let near: Vec<&BoundingBox> = boxes.iter().filter(|frame| gap(frame, &connector) <= CONNECTOR_GAP).collect();
        for (index, one) in near.iter().enumerate() {
            for other in &near[index + 1..] {
                if !is_same_place(one, other) && encloses(&one.union(**other), &connector) {
                    joined.extend([box_key(one), box_key(other)]);
                }
            }
        }
    }
    boxes.into_iter().filter(|frame| joined.contains(&box_key(frame))).collect()
}

/// Lines set one under the other: each starts, ends or is centred where another one does.
fn is_set_as_text(texts: &[BoxText]) -> bool {
    let places: [fn(&BoxText) -> f32; 3] = [|text| text.left, |text| text.right, |text| text.left + text.right];
    // A PDF is untrusted input and a box may hold thousands of lines: each place is sorted, and the nearest line is a neighbour.
    let mut shares_an_edge = vec![false; texts.len()];
    for place in places {
        let mut sorted: Vec<(f32, usize)> = texts.iter().map(place).zip(0..).collect();
        sorted.sort_by(|one, other| one.0.total_cmp(&other.0));
        for pair in sorted.windows(2) {
            if (pair[0].0 - pair[1].0).abs() <= PLACE_TOLERANCE {
                shares_an_edge[pair[0].1] = true;
                shares_an_edge[pair[1].1] = true;
            }
        }
    }
    texts.len() >= 2 && shares_an_edge.iter().all(|shares| *shares)
}

/// The part of a line inside a box: boxes in a row can share one line of text.
struct BoxText {
    left: f32,
    right: f32,
    text: String,
}

/// The middles of the page's texts, in both directions. A PDF is untrusted input: thousands of pieces over tens of thousands of
/// texts are looked up, not compared, and the texts are sorted once for all groups of the page.
struct TextPlaces<'a> {
    lines: Vec<&'a Line>,
    /// From the left.
    across: Vec<TextPlace>,
    /// From the bottom.
    upward: Vec<TextPlace>,
}

#[derive(Clone, Copy)]
struct TextPlace {
    x: f32,
    y: f32,
    /// Its place in `lines`.
    line: usize,
}

impl<'a> TextPlaces<'a> {
    fn of(page: &'a Page) -> Self {
        let lines: Vec<&Line> = page.content_lines().collect();
        let place = |line: usize, piece: &Piece| {
            let (x, y) = middle_of(piece);
            TextPlace { x, y, line }
        };
        let mut across: Vec<TextPlace> = lines
            .iter()
            .enumerate()
            .flat_map(|(index, line)| line.pieces.iter().map(move |piece| (index, piece)))
            .map(|(line, piece)| place(line, piece))
            .collect();
        let mut upward = across.clone();
        across.sort_by(|one, other| one.x.total_cmp(&other.x));
        upward.sort_by(|one, other| one.y.total_cmp(&other.y));
        Self { lines, across, upward }
    }

    /// The places inside the box. Of the texts between its sides and those between its ends, the fewer are looked through.
    fn inside(&self, bbox: &BoundingBox) -> impl Iterator<Item = &TextPlace> {
        let BoundingBox { left, bottom, right, top } = *bbox;
        let (between_sides, between_ends) = (between(&self.across, |place| place.x, left, right), between(&self.upward, |place| place.y, bottom, top));
        let fewer = if between_sides.len() <= between_ends.len() { between_sides } else { between_ends };
        fewer.iter().filter(move |place| (left..=right).contains(&place.x) && (bottom..=top).contains(&place.y))
    }

    fn has_text(&self, bbox: &BoundingBox) -> bool {
        self.inside(bbox).next().is_some()
    }

    fn texts_in(&self, bbox: &BoundingBox) -> Vec<BoxText> {
        let mut lines: Vec<usize> = self.inside(bbox).map(|place| place.line).collect();
        lines.sort_unstable();
        lines.dedup();
        let part_inside = |line: usize| {
            let inside: Vec<&Piece> = self.lines[line].pieces.iter().filter(|piece| is_in(bbox, piece)).collect();
            let (left, right) = (inside.first()?.left, inside.last()?.right);
            Some(BoxText { left, right, text: inside.iter().map(|piece| piece.text.trim()).collect::<Vec<_>>().join(" ") })
        };
        lines.into_iter().filter_map(part_inside).collect()
    }

    fn textless_pieces<'b>(&self, group: &Group<'b>) -> Vec<&'b PageGraphic> {
        group.pieces.iter().copied().filter(|piece| !self.has_text(&piece.bbox)).collect()
    }
}

/// The part of `places`, sorted by `at`, that is from `low` to `high`.
fn between(places: &[TextPlace], at: impl Fn(&TextPlace) -> f32, low: f32, high: f32) -> &[TextPlace] {
    let start = places.partition_point(|place| at(place) < low);
    let length = places[start..].partition_point(|place| at(place) <= high);
    &places[start..start + length]
}

/// Drawn shapes with labels in them (small, or in another typeface) and nothing else: a part of a drawing when one stands right
/// above or below.
fn holds_only_labels(group: &Group<'_>, page: &Page, profile: &Profile) -> bool {
    let mut inside = page.content_lines().filter(|line| contains(&group.bbox, line)).peekable();
    let has_text = inside.peek().is_some();
    has_text
        && inside.all(|line| is_drawing_label(line, profile))
        && !group.pieces.iter().any(|piece| is_picture(piece))
        && group.bbox.width() >= MIN_FIGURE_SIDE
}

/// A few words, small or in another typeface than the text.
pub(super) fn is_drawing_label(line: &Line, profile: &Profile) -> bool {
    let set_apart = profile.ratio(line.size) <= MAX_LABEL_SIZE_RATIO || FontStyle::parse(&line.font).family != profile.body_style.family;
    set_apart && !line.all_bold && words_of_label(line) <= MAX_LABEL_WORDS && !ends_sentence(&line.text)
}

fn is_same_place(one: &BoundingBox, other: &BoundingBox) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= PLACE_TOLERANCE;
    near(one.left, other.left) && near(one.right, other.right) && near(one.bottom, other.bottom) && near(one.top, other.top)
}

fn is_frame(piece: &PageGraphic) -> bool {
    !is_picture(piece) && piece.bbox.width() >= MIN_FIGURE_SIDE && piece.bbox.height() >= MIN_BOX_SIDE
}

/// The fields of a packet or a form drawn as boxes that touch, each with a label: a drawing, though its rows look like a table's.
/// Tables whose borders line up are found before (`grids`).
fn is_field_drawing(group: &Group<'_>, texts: &TextPlaces<'_>) -> bool {
    let labelled: Vec<&BoundingBox> =
        group.pieces.iter().filter(|piece| is_frame(piece)).map(|piece| &piece.bbox).take(MAX_COMPARED_BOXES).filter(|bbox| texts.has_text(bbox)).collect();
    let touching: Vec<&&BoundingBox> =
        labelled.iter().filter(|one| labelled.iter().any(|other| one != &other && gap(one, other) <= MAX_TOUCHING_GAP)).collect();
    let is_field_name = |text: &BoxText| text.text.split_whitespace().count() <= MAX_SET_APART_LABEL_WORDS && !ends_sentence(&text.text);
    let only_labels = touching.iter().flat_map(|field| texts.texts_in(field)).all(|text| is_field_name(&text));
    // Rows of fields of other widths: the borders between them don't line up as a table's do.
    let mut rows: Vec<(f32, Vec<i32>)> = Vec::new();
    for field in &touching {
        let edge = (field.left / PLACE_TOLERANCE).round() as i32;
        match rows.iter_mut().find(|(bottom, _)| (bottom - field.bottom).abs() <= PLACE_TOLERANCE) {
            Some((_, edges)) => edges.push(edge),
            None => rows.push((field.bottom, vec![edge])),
        }
    }
    rows.iter_mut().for_each(|(_, edges)| edges.sort_unstable());
    let layouts: HashSet<&Vec<i32>> = rows.iter().map(|(_, edges)| edges).collect();
    touching.len() >= MIN_FIELDS && rows.len() >= MIN_FIELD_ROWS && layouts.len() >= MIN_FIELD_ROWS && only_labels
}

/// Dots on a line beside the entries of a timeline, numbers in circles beside steps: each text in the drawing starts a row
/// that goes on in running text right after it. The drawing marks a list.
fn marks_a_list(group: &Group<'_>, page: &Page, profile: &Profile) -> bool {
    if group.bbox.width() > page.width * MAX_MARKER_SHARE {
        return false;
    }
    let in_reach = |left: f32, size: f32| left >= group.bbox.right && left - group.bbox.right <= size * MAX_MARKER_GAP_RATIO;
    let marked: Vec<&Line> = page.content_lines().filter(|line| line.pieces.iter().any(|piece| is_in(&group.bbox, piece))).collect();
    // The row goes on in the same line, or in a line of its own beside the drawing.
    let goes_on = |line: &&Line| {
        let after: Vec<&Piece> = line.pieces.iter().filter(|piece| piece.left >= group.bbox.right).collect();
        let words: usize = after.iter().map(|piece| piece.text.split_whitespace().count()).sum();
        let in_line = after.first().is_some_and(|piece| in_reach(piece.left, line.size)) && words >= MIN_PROSE_WORDS;
        in_line
            || page.content_lines().any(|other| {
                in_reach(other.left, line.size) && (other.baseline - line.baseline).abs() <= line.size * MAX_MARKER_ROW_RATIO && is_running_text(other, profile)
            })
    };
    marked.len() >= MIN_MARKED_ITEMS && marked.iter().all(goes_on)
}

fn middle_of(piece: &Piece) -> (f32, f32) {
    ((piece.left + piece.right) / 2.0, piece.baseline + piece.size * 0.3)
}

fn is_in(bbox: &BoundingBox, piece: &Piece) -> bool {
    let (x, y) = middle_of(piece);
    (bbox.left..=bbox.right).contains(&x) && (bbox.bottom..=bbox.top).contains(&y)
}

fn encloses(outer: &BoundingBox, inner: &BoundingBox) -> bool {
    let slack = 1.0;
    inner.left >= outer.left - slack && inner.right <= outer.right + slack && inner.bottom >= outer.bottom - slack && inner.top <= outer.top + slack
}

/// Boxes that don't touch each other: a diagram, not a grid.
fn separate_boxes(group: &Group<'_>) -> usize {
    let boxes: Vec<&BoundingBox> = group
        .pieces
        .iter()
        .map(|piece| &piece.bbox)
        .filter(|bbox| bbox.width() >= MIN_BOX_SIDE && bbox.height() >= MIN_BOX_SIDE)
        .take(MAX_COMPARED_BOXES)
        .collect();
    let is_separate = |index: usize| boxes.iter().enumerate().all(|(other, bbox)| other == index || gap(bbox, boxes[index]) > 1.0);
    (0..boxes.len()).filter(|index| is_separate(*index)).count()
}

const MAX_COMPARED_BOXES: usize = 200;
const MIN_BARS: usize = 3;
const MIN_BAR_SIDE: f32 = 3.0;
const BAR_TOLERANCE: f32 = 1.5;
/// Bars stand at most this many times their own thickness apart.
const MAX_BAR_GAP_RATIO: f32 = 2.0;

fn is_filled_by_boxes(group: &Group<'_>) -> bool {
    group.pieces.iter().any(|piece| piece.bbox.width() >= MIN_FIGURE_SIDE && piece.bbox.height() >= MIN_FIGURE_SIDE)
}

fn contains(bbox: &BoundingBox, line: &Line) -> bool {
    let (x, y) = ((line.left + line.right) / 2.0, middle_height(line));
    (bbox.left..=bbox.right).contains(&x) && (bbox.bottom..=bbox.top).contains(&y)
}

fn middle_height(line: &Line) -> f32 {
    line.baseline + line.size * 0.3
}

pub(super) fn line_box(line: &Line) -> BoundingBox {
    BoundingBox { left: line.left, bottom: line.baseline - line.size * 0.25, right: line.right, top: line.baseline + line.size * 0.8 }
}

pub(super) fn is_next_to(bbox: &BoundingBox, line: &Line) -> bool {
    let line = line_box(line);
    let overlaps = line.left.max(bbox.left) < line.right.min(bbox.right);
    let distance = (bbox.bottom - line.top).max(line.bottom - bbox.top);
    overlaps && distance <= MAX_CAPTION_GAP
}

/// A row of a table that the text of the page runs beside (`frames`): the text's table, never the words of a picture near it.
fn is_table_in_text(line: &Line) -> bool {
    line.is_grid_row && line.in_box
}

/// Text that is never part of a picture: shown and read, even where a picture reaches over it.
fn is_text(line: &Line, profile: &Profile) -> bool {
    is_running_text(line, profile) || is_code(line, profile)
}

/// A line of the text between two blocks can have only a few words.
fn is_text_beside_a_block(line: &Line, profile: &Profile) -> bool {
    line.beside_block != Edges::default() && profile.is_body_size(line.size) && FontStyle::parse(&line.font).family == profile.body_style.family
}

pub(super) fn is_running_text(line: &Line, profile: &Profile) -> bool {
    !line.has_cells() && line.word_count() >= MIN_PROSE_WORDS && profile.ratio(line.size) >= MIN_PROSE_SIZE_RATIO
}

fn is_code(line: &Line, profile: &Profile) -> bool {
    line.style.monospace && !profile.monospace_body()
}

/// Axis titles and arrow labels stick out of the drawn lines: the figure grows to hold them, but never over a caption.
fn with_labels(group: &Group<'_>, page: &Page, PageWords { labels, captions }: &PageWords<'_>, profile: &Profile) -> Figure {
    let mut bbox = group.bbox;
    // Beside a picture only another typeface tells a label from the book's own small text.
    let has_picture = group.pieces.iter().any(|piece| is_picture(piece));
    let beside = |label: &Label| label.bbox.bottom < group.bbox.top && label.bbox.top > group.bbox.bottom;
    let usable: Vec<&Label> =
        labels.iter().filter(|label| if has_picture { label.other_typeface } else { true }).filter(|label| !label.in_table || beside(label)).collect();
    // The type of the words in the drawing itself.
    let inner_fonts: HashSet<&str> = page.content_lines().filter(|line| contains(&group.bbox, line)).map(|line| line.font.as_str()).collect();
    for _ in 0..MAX_LABEL_ROUNDS {
        let grown = usable.iter().filter(|label| label.belongs_to(&bbox, &group.bbox, &inner_fonts)).fold(bbox, |grown, label| {
            let with_label = grown.union(label.bbox);
            let from = captions.partition_point(|caption| middle_height(caption) < with_label.bottom);
            let mut level = captions[from..].iter().take_while(|caption| middle_height(caption) <= with_label.top);
            if level.any(|caption| contains(&with_label, caption) && !contains(&group.bbox, caption)) { grown } else { with_label }
        });
        if grown == bbox {
            break;
        }
        bbox = grown;
    }
    // Between a figure's caption and its drawing, lines in the type of the drawing's own words and within its width are its
    // words too (a sentence over each half of a picture), however long they are, when their middle is over the drawing.
    let caption_above =
        captions.iter().filter(|caption| caption.baseline > bbox.top && is_figure_caption(&caption.text)).map(|caption| caption.baseline).reduce(f32::min);
    let mut words = Vec::new();
    if let Some(caption) = caption_above {
        let between: Vec<&Line> = page.content_lines().filter(|line| line.baseline > bbox.top && line.baseline < caption - line.size).collect();
        let own_fonts: HashSet<&str> = page.content_lines().filter(|line| contains(&bbox, line)).map(|line| line.font.as_str()).collect();
        let body_family = &profile.body_style.family;
        let within = |line: &&Line| {
            let own_type = own_fonts.contains(line.font.as_str()) && FontStyle::parse(&line.font).family != *body_family;
            own_type && (bbox.left..=bbox.right).contains(&((line.left + line.right) / 2.0))
        };
        if !between.is_empty() && between.len() <= MAX_LINES_OVER_DRAWING && between.iter().all(within) {
            words = between.iter().map(|line| line_box(line)).collect();
            bbox = words.iter().fold(bbox, |grown, line| grown.union(*line));
        }
    }
    Figure { bbox: on_page(bbox, page), holds_text: true, emblem: emblem_of(group).map(|emblem| (emblem, group.bbox)), words }
}

fn on_page(bbox: BoundingBox, page: &Page) -> BoundingBox {
    BoundingBox { left: bbox.left.max(0.0), bottom: bbox.bottom.max(0.0), right: bbox.right.min(page.width), top: bbox.top.min(page.height) }
}

/// The room between the caption of a figure and the next line under it that is no label.
struct Zone {
    bbox: BoundingBox,
}

impl Zone {
    fn holds(&self, bbox: &BoundingBox) -> bool {
        let (x, y) = ((bbox.left + bbox.right) / 2.0, (bbox.top + bbox.bottom) / 2.0);
        (self.bbox.left..=self.bbox.right).contains(&x) && (self.bbox.bottom..=self.bbox.top).contains(&y)
    }
}

/// Where a book sets its captions above its figures, all that is drawn down to the next text is the one figure.
fn zones_under_captions(page: &Page, labels: &[Label]) -> Vec<Zone> {
    let label_boxes: HashSet<[u32; 4]> = labels.iter().filter_map(|label| box_key(&label.bbox)).collect();
    let is_label = |line: &Line| box_key(&line_box(line)).is_some_and(|key| label_boxes.contains(&key));
    // The lines that are no labels: each caption looks for the next one under it that shares its column's width. A table beside
    // the text ends no zone: the drawing's last words may stand next to its first row.
    let ends_a_zone = |line: &&Line| !is_label(line) && !is_table_in_text(line);
    let mut texts: Vec<BoundingBox> = page.content_lines().filter(ends_a_zone).map(line_box).filter(|bbox| !bbox.top.is_nan()).collect();
    texts.sort_by(|one, other| one.top.total_cmp(&other.top));
    // The tops of the texts across each column, lowest first: gathered once, however many captions a column has.
    let mut tops_in: HashMap<usize, Vec<f32>> = HashMap::new();
    let zone_under = |caption: &Line| {
        let top = line_box(caption).bottom;
        let (left, right) = page.areas.get(caption.region).map_or((0.0, page.width), |area| (area.left, area.right));
        let tops =
            tops_in.entry(caption.region).or_insert_with(|| texts.iter().filter(|text| text.left < right && text.right > left).map(|text| text.top).collect());
        let next = tops.partition_point(|text| *text <= top + 1.0).checked_sub(1);
        // The caption of a photo in a box or a margin says nothing about the drawings under the box.
        let floor = page.areas.get(caption.region).filter(|_| caption.in_box).map_or(0.0, |area| area.bottom.max(0.0));
        let bottom = next.map_or(floor, |next| tops[next].max(floor));
        (top - bottom >= MIN_FIGURE_SIDE).then_some(Zone { bbox: BoundingBox { left, bottom, right, top } })
    };
    page.content_lines().filter(|line| is_figure_caption(&line.text)).filter_map(zone_under).collect()
}

/// Equal for equal boxes, so a set can hold them. `None` for a box that equals nothing, not even itself.
fn box_key(bbox: &BoundingBox) -> Option<[u32; 4]> {
    let edges = [bbox.left, bbox.bottom, bbox.right, bbox.top];
    // 0.0 and -0.0 are equal.
    edges.iter().all(|edge| !edge.is_nan()).then(|| edges.map(|edge| (edge + 0.0).to_bits()))
}

/// What the drawings of a page can take in or must keep out, gathered once for all of them.
struct PageWords<'a> {
    labels: Vec<Label>,
    /// The captions of figures and tables, from the bottom.
    captions: Vec<&'a Line>,
}

struct Label {
    bbox: BoundingBox,
    other_typeface: bool,
    /// In the type of the text: only a word or two under, over or beside a chart can be told from the text.
    in_body_type: bool,
    /// A word or two.
    is_word: bool,
    /// In another typeface and smaller than the text.
    set_apart: bool,
    font: String,
    /// A row of a table (`table_rows`): a label only beside a drawing, never over or under it.
    in_table: bool,
}

impl Label {
    fn belongs_to(&self, figure: &BoundingBox, drawn: &BoundingBox, inner_fonts: &HashSet<&str>) -> bool {
        if !self.in_body_type && gap(&self.bbox, figure) <= MAX_LABEL_GAP {
            return true;
        }
        // From the drawing itself, so that one word doesn't bring in the next.
        let distance = gap(&self.bbox, drawn);
        let is_within = self.bbox.left >= drawn.left - MAX_LABEL_GAP && self.bbox.right <= drawn.right + MAX_LABEL_GAP;
        let middle = (self.bbox.top + self.bbox.bottom) / 2.0;
        let is_beside = (drawn.bottom..=drawn.top).contains(&middle);
        let is_centered = ((self.bbox.left + self.bbox.right) - (drawn.left + drawn.right)).abs() <= drawn.width() * MAX_TITLE_SHIFT;
        let is_title = is_centered && self.bbox.bottom >= drawn.top && distance <= MAX_TITLE_GAP;
        // Words in the small type of the drawing's own words stand further out over or under it (`north gate`, `south ramp`).
        let is_set_apart_label = self.set_apart && inner_fonts.contains(self.font.as_str()) && is_within && distance <= MAX_LEGEND_GAP;
        is_set_apart_label || self.is_word && (is_within && distance <= MAX_AXIS_GAP || is_beside && distance <= MAX_LEGEND_GAP || is_title)
    }
}

/// The words of the longest label in a line: labels side by side are one line, with more than a space between them.
fn words_of_label(line: &Line) -> usize {
    let labels = line.pieces.chunk_by(|one: &Piece, other: &Piece| other.left - one.right <= line.size);
    labels.map(|label| label.iter().map(|piece| piece.text.split_whitespace().count()).sum()).max().unwrap_or_default()
}

/// The lines of running text and captions with their place, without borrowing the page.
fn running_lines(page: &Page, profile: &Profile) -> Vec<(usize, BoundingBox)> {
    let is_caption = |line: &Line| is_figure_caption(&line.text) || is_table_caption(&line.text);
    page.content_lines().filter(|line| is_running_text(line, profile) && !is_caption(line)).map(|line| (line.region, line_box(line))).collect()
}

/// The short last line of a note beside the drawing, or the source under a quote: text stands right above it. Or the first line of
/// a paragraph that starts where the next one does.
/// `running`: the lines of running text and the region of each. The text of a box ends no paragraph outside it.
fn ends_a_paragraph(line: &Line, running: &[(usize, BoundingBox)]) -> bool {
    let place = line_box(line);
    running.iter().filter(|(region, _)| !line.in_box || *region == line.region).any(|(_, other)| {
        let is_near = (other.bottom - place.bottom).abs() <= line.size * MAX_PARAGRAPH_PITCH_RATIO && *other != place;
        let overlaps = other.left < place.right && place.left < other.right;
        is_near && if other.bottom > place.bottom { overlaps } else { (other.left - place.left).abs() <= line.size }
    })
}

/// The lines of captions under their first one: right under it, in its type and from its left edge.
fn caption_ends(page: &Page) -> HashSet<*const Line> {
    let goes_on = |upper: &Line, lower: &Line| {
        let pitch = upper.baseline - lower.baseline;
        let is_same_type = upper.style.family == lower.style.family && (upper.size - lower.size).abs() < f32::EPSILON;
        let is_under = pitch > 0.0 && pitch <= lower.size * MAX_PARAGRAPH_PITCH_RATIO && (upper.left - lower.left).abs() <= SAME_CAPTION_EDGE;
        upper.region == lower.region && is_same_type && is_under
    };
    let mut ends = HashSet::new();
    let mut last: Option<&Line> = None;
    for line in page.content_lines() {
        let is_caption = is_figure_caption(&line.text) || is_table_caption(&line.text);
        let is_end = !is_caption && last.is_some_and(|upper| goes_on(upper, line));
        if is_end {
            ends.insert(std::ptr::from_ref(line));
        }
        last = (is_caption || is_end).then_some(line);
    }
    ends
}

/// The page's lines that can be a label of a drawing: found once, because every drawing of the page asks.
fn label_boxes(page: &Page, profile: &Profile) -> Vec<Label> {
    let running = running_lines(page, profile);
    let rows = table_rows(page);
    let captions = caption_ends(page);
    page.content_lines()
        .filter(|line| !is_table_in_text(line) && !captions.contains(&std::ptr::from_ref(*line)))
        .filter_map(|line| {
            let other_typeface = FontStyle::parse(&line.font).family != profile.body_style.family;
            let is_small = profile.ratio(line.size) <= MAX_LABEL_SIZE_RATIO;
            // Labels side by side are one line.
            let words = words_of_label(line);
            let in_body_type = !other_typeface && !is_small;
            let most_words = if in_body_type {
                MAX_AXIS_WORDS
            } else if other_typeface && is_small {
                MAX_SET_APART_LABEL_WORDS
            } else {
                MAX_LABEL_WORDS
            };
            let is_caption = is_figure_caption(&line.text) || is_table_caption(&line.text);
            let is_sentence = in_body_type && ends_sentence(&line.text) || list_glyph_length(&line.text) > 0;
            let is_heading = line.all_bold && !is_small || profile.ratio(line.size) > MAX_HEADING_FREE_RATIO;
            let is_label = words <= most_words && !is_caption && !is_sentence && !is_heading && !is_code(line, profile);
            (is_label && !is_text_beside_a_block(line, profile) && !ends_a_paragraph(line, &running)).then(|| Label {
                bbox: line_box(line),
                in_table: rows.contains(&std::ptr::from_ref(line)),
                other_typeface,
                in_body_type,
                is_word: words <= MAX_AXIS_WORDS,
                set_apart: other_typeface && is_small,
                font: line.font.clone(),
            })
        })
        .collect()
}

/// Lines of a table: three or more cells that start where those of a line close above or below do. A drawing's labels can
/// stand in a row, but not row under row in the same columns.
fn table_rows(page: &Page) -> HashSet<*const Line> {
    let mut split: Vec<(&Line, Vec<f32>)> = page
        .content_lines()
        .filter(|line| line.cell_lefts.len() >= MIN_TABLE_ROW_CELLS)
        .take(MAX_GROUPED_PIECES)
        .map(|line| (line, sorted_edges(&line.cell_lefts)))
        .collect();
    split.sort_by(|(one, _), (other, _)| other.baseline.total_cmp(&one.baseline));
    let mut rows = HashSet::new();
    for (index, (upper, edges)) in split.iter().enumerate() {
        let near = split[index + 1..]
            .iter()
            .take_while(|(lower, _)| upper.baseline - lower.baseline <= upper.size * MAX_TABLE_ROW_PITCH_RATIO)
            .take(MAX_TABLE_NEIGHBOURS);
        for (lower, _) in near.filter(|(_, below)| share_columns(edges, below)) {
            rows.extend([std::ptr::from_ref(*upper), std::ptr::from_ref(*lower)]);
        }
    }
    rows
}

fn sorted_edges(edges: &[f32]) -> Vec<f32> {
    let mut sorted: Vec<f32> = edges.iter().copied().filter(|edge| !edge.is_nan()).collect();
    sorted.sort_by(f32::total_cmp);
    sorted
}

/// Whether enough of the `upper` cells start where one of the `lower` ones does. Both are sorted, so they are walked side by
/// side: a line of a hostile PDF has thousands of cells.
fn share_columns(upper: &[f32], lower: &[f32]) -> bool {
    let mut next = 0;
    let starts_a_cell_below = |left: &&f32| {
        next += lower[next..].iter().take_while(|start| **start - **left < -PLACE_TOLERANCE).count();
        lower.get(next).is_some_and(|start| *start - **left <= PLACE_TOLERANCE)
    };
    upper.iter().filter(starts_a_cell_below).take(MIN_TABLE_ROW_CELLS).count() == MIN_TABLE_ROW_CELLS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cancellation::Cancellation;
    use crate::cleaning::lines::tests::{lines_of, profile_of_body, run};
    use crate::deadline::Deadline;
    use crate::pdf::TextRun;

    const IMAGE: GraphicKind = GraphicKind::Image { fingerprint: 7 };

    fn bbox(left: f32, bottom: f32, right: f32, top: f32) -> BoundingBox {
        BoundingBox { left, bottom, right, top }
    }

    fn graphic(pdf_page: u32, kind: GraphicKind, bbox: BoundingBox) -> PageGraphic {
        PageGraphic { pdf_page, bbox, kind }
    }

    fn page(index: u32, runs: &[TextRun]) -> Page {
        Page {
            index,
            width: 612.0,
            height: 792.0,
            quarter_turns: 0,
            embedded_label: None,
            lines: lines_of(runs),
            areas: Vec::new(),
            slanted: Vec::new(),
            role: PageRole::Body,
        }
    }

    fn prose(baseline: f32) -> TextRun {
        run("one two three four five six seven eight nine ten", 54.0, baseline, 10.0, "Body")
    }

    fn figures(pages: &mut [Page], graphics: &[PageGraphic]) -> Vec<(u32, BoundingBox)> {
        let limits = WorkLimits { deadline: &Deadline::never(), cancellation: &Cancellation::default() };
        let found = take_figures(pages, graphics, &profile_of_body(), &limits).unwrap();
        let mut found: Vec<_> = found.into_iter().flat_map(|(page, boxes)| boxes.into_iter().map(move |bbox| (page, bbox))).collect();
        found.sort_by_key(|(page, _)| *page);
        found
    }

    #[test]
    fn tiles_of_one_picture_are_one_figure() {
        let tiles = [graphic(1, IMAGE, bbox(60.0, 400.0, 160.0, 500.0)), graphic(1, GraphicKind::Image { fingerprint: 8 }, bbox(160.0, 400.0, 260.0, 500.0))];
        assert_eq!(figures(&mut [page(1, &[prose(700.0)])], &tiles), [(1, bbox(60.0, 400.0, 260.0, 500.0))]);
    }

    #[test]
    fn the_frame_of_a_note_doesnt_join_the_picture_above_it() {
        let runs = [prose(480.0), prose(400.0), prose(388.0)];
        let graphics = [graphic(1, IMAGE, bbox(60.0, 500.0, 260.0, 700.0)), graphic(1, GraphicKind::Straight, bbox(50.0, 380.0, 400.0, 792.0))];
        assert_eq!(figures(&mut [page(1, &runs)], &graphics), [(1, bbox(60.0, 500.0, 260.0, 700.0))]);
    }

    #[test]
    fn logos_rules_and_icons_are_decoration() {
        let mut graphics: Vec<PageGraphic> = (1..=3).map(|page| graphic(page, IMAGE, bbox(500.0, 740.0, 560.0, 780.0))).collect();
        graphics.push(graphic(1, GraphicKind::Straight, bbox(54.0, 600.0, 400.0, 600.5)));
        graphics.push(graphic(1, GraphicKind::Image { fingerprint: 9 }, bbox(54.0, 500.0, 64.0, 510.0)));
        let mut pages = [page(1, &[prose(700.0)]), page(2, &[prose(700.0)]), page(3, &[prose(700.0)])];
        assert_eq!(figures(&mut pages, &graphics), []);
    }

    #[test]
    fn the_last_line_of_a_note_stays_text_though_the_box_of_its_sign_reaches_over_it() {
        let note = |page: u32| {
            [
                graphic(page, GraphicKind::Shape, bbox(54.0, 500.0, 90.0, 530.0)),
                graphic(page, GraphicKind::Shape, bbox(60.0, 505.0, 80.0, 525.0)),
                graphic(page, GraphicKind::Straight, bbox(54.0, 531.0, 400.0, 532.0)),
            ]
        };
        let text = [run("one two three four five six seven eight nine", 130.0, 520.0, 9.0, "Note"), run("the end", 130.0, 509.0, 9.0, "Note")];
        let once = [prose(700.0), text[0].clone(), text[1].clone()];
        let mut pages = [page(1, &once)];
        assert_eq!(figures(&mut pages, &note(1)).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 3);
        let mut book = [page(1, &once), page(2, &once), page(3, &once)];
        assert_eq!(figures(&mut book, &[note(1), note(2), note(3)].concat()), [], "a sign on every page is decoration");
    }

    #[test]
    fn the_bars_of_a_chart_and_its_words_are_one_figure() {
        let bars = [30.0, 60.0, 20.0, 45.0].iter().zip([100.0, 140.0, 180.0, 220.0]);
        let graphics: Vec<PageGraphic> = bars.map(|(height, left)| graphic(1, GraphicKind::Straight, bbox(left, 500.0, left + 18.0, 500.0 + height))).collect();
        let days = [("Mon", 100.0), ("Tue", 140.0), ("Wed", 180.0), ("Thu", 220.0)].map(|(day, left)| run(day, left, 486.0, 10.0, "Body"));
        let runs = [&[prose(640.0), run("Boats", 150.0, 570.0, 10.0, "Body")][..], &days, &[prose(440.0)]].concat();
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &graphics).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 2, "only the text above and below is left");
    }

    #[test]
    fn bars_between_a_label_and_a_number_and_boxes_with_one_word_are_figures() {
        let rows = [("Bakers", 120.0), ("Masons", 60.0), ("Tailors", 150.0)];
        let mut runs = vec![prose(700.0), prose(400.0)];
        let mut bars = Vec::new();
        for (row, (name, width)) in rows.into_iter().enumerate() {
            let baseline = 600.0 - row as f32 * 20.0;
            runs.extend([run(name, 54.0, baseline, 10.0, "Body"), run("40", 114.0 + width, baseline, 10.0, "Body")]);
            bars.push(graphic(1, GraphicKind::Straight, bbox(110.0, baseline - 3.0, 110.0 + width, baseline + 10.0)));
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &bars).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 2);

        let boxes = [100.0, 250.0].map(|left| graphic(1, GraphicKind::Straight, bbox(left, 560.0, left + 90.0, 596.0)));
        let arrow = graphic(1, GraphicKind::Straight, bbox(190.0, 578.0, 250.0, 578.0));
        let words = [("Farmer", 120.0, 572.0), ("Miller", 270.0, 572.0), ("grain", 205.0, 582.0), ("sacks", 262.0, 586.0)];
        let runs: Vec<TextRun> = [prose(700.0), prose(400.0)].into_iter().chain(words.map(|(word, left, y)| run(word, left, y, 10.0, "Body"))).collect();
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &[boxes[0].clone(), boxes[1].clone(), arrow]).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 2);
    }

    #[test]
    fn boxes_joined_by_slanted_lines_that_stop_short_are_one_drawing() {
        let boxed = |left: f32, bottom: f32| graphic(1, GraphicKind::Straight, bbox(left, bottom, left + 60.0, bottom + 34.0));
        let link = |left: f32, bottom: f32| graphic(1, GraphicKind::Shape, bbox(left, bottom, left + 26.0, bottom + 24.0));
        let drawn = [boxed(70.0, 600.0), link(128.0, 564.0), boxed(154.0, 547.0), link(212.0, 564.0), boxed(238.0, 600.0)];
        let labels = [("Lamp", 80.0, 613.0), ("Gate", 164.0, 560.0), ("Mill", 248.0, 613.0)];
        let runs: Vec<TextRun> = [prose(700.0), prose(400.0)].into_iter().chain(labels.map(|(word, left, y)| run(word, left, y, 8.0, "Sans"))).collect();
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 2, "the labels are part of the drawing");
    }

    #[test]
    fn small_words_in_the_drawings_own_type_further_out_belong_to_it() {
        let boxed = |left: f32| graphic(1, GraphicKind::Straight, bbox(left, 560.0, left + 60.0, 594.0));
        let link = graphic(1, GraphicKind::Straight, bbox(130.0, 577.0, 160.0, 577.5));
        let runs = [
            prose(700.0),
            run("Lamp", 80.0, 574.0, 8.0, "Sans"),
            run("Mill", 170.0, 574.0, 8.0, "Sans"),
            run("north gate", 90.0, 624.0, 8.0, "Sans"),
            run("south ramp", 150.0, 528.0, 8.0, "Sans"),
            run("a footnote in small type", 54.0, 500.0, 8.0, "Body"),
            prose(440.0),
        ];
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &[boxed(70.0), link, boxed(160.0)]).len(), 1);
        let kept: Vec<&str> = pages[0].content_lines().map(|line| line.text.as_str()).collect();
        assert_eq!(kept.len(), 3, "the prose and the text in the book's type stay: {kept:?}");
    }

    #[test]
    fn symbols_that_repeat_make_a_drawing_together_and_are_decoration_alone() {
        let icon = |page: u32, left: f32| {
            graphic(page, GraphicKind::Image { fingerprint: 5 }, bbox(left, 500.0 + page as f32 * 9.0, left + 36.0, 536.0 + page as f32 * 9.0))
        };
        let line = graphic(1, GraphicKind::Straight, bbox(96.0, 527.0, 200.0, 527.5));
        let graphics = [icon(1, 60.0), icon(1, 200.0), line, icon(2, 60.0), icon(3, 60.0)];
        let mut pages = [page(1, &[prose(700.0)]), page(2, &[prose(700.0)]), page(3, &[prose(700.0)])];
        let found = figures(&mut pages, &graphics);
        assert_eq!(found, [(1, bbox(60.0, 509.0, 236.0, 545.0))]);
    }

    #[test]
    fn boxes_around_text_and_table_grids_are_not_figures() {
        let framed = [prose(500.0), prose(488.0), prose(476.0)];
        let frame = [graphic(1, GraphicKind::Straight, bbox(50.0, 470.0, 400.0, 515.0))];
        assert_eq!(figures(&mut [page(1, &framed)], &frame), []);
        let cells = [500.0, 480.0, 460.0].map(|baseline| [run("lamp", 60.0, baseline, 10.0, "Body"), run("red", 200.0, baseline, 10.0, "Body")]).concat();
        let grid: Vec<PageGraphic> = [455.0, 475.0, 495.0, 515.0].map(|y| graphic(1, GraphicKind::Straight, bbox(50.0, y, 300.0, y))).to_vec();
        assert_eq!(figures(&mut [page(1, &cells)], &grid), []);
    }

    #[test]
    fn rounded_cards_side_by_side_keep_their_text_also_when_an_arrow_joins_them_as_steps() {
        let card = |left: f32| graphic(1, GraphicKind::Shape, bbox(left, 480.0, left + 150.0, 600.0));
        let mut runs = vec![prose(700.0), prose(400.0)];
        for left in [60.0, 220.0] {
            runs.push(run("Quiet Harbour", left + 10.0, 580.0, 12.0, "Body-Bold"));
            runs.extend([560.0, 546.0, 532.0].map(|baseline| run("• one two three", left + 10.0, baseline, 10.0, "Body")));
            runs.push(run("four five.", left + 10.0, 518.0, 10.0, "Body"));
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &[card(60.0), card(220.0)]), []);
        assert_eq!(pages[0].content_lines().count(), runs.len());

        let arrow = graphic(1, GraphicKind::Shape, bbox(210.0, 536.0, 220.0, 544.0));
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &[card(60.0), arrow, card(220.0)]), [], "boxes of text joined by an arrow are the steps of a process");
    }

    #[test]
    fn highlights_behind_lines_of_text_are_not_a_diagram() {
        let runs = [
            prose(700.0),
            run("p { color }", 54.0, 680.0, 10.0, "Body"),
            run("Cascading", 54.0, 660.0, 10.0, "Body"),
            run("Over to you", 54.0, 640.0, 10.0, "Body"),
        ];
        let highlights: Vec<PageGraphic> =
            runs.iter().map(|run| graphic(1, GraphicKind::Straight, bbox(run.bbox.left, run.baseline - 3.0, run.bbox.right, run.baseline + 9.0))).collect();
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &highlights), []);
        assert_eq!(pages[0].content_lines().count(), 4);
    }

    #[test]
    fn a_picture_whose_margin_reaches_over_text_is_a_figure_and_the_text_stays() {
        let mut pages = [page(1, &[prose(500.0), prose(488.0), prose(250.0)])];
        assert_eq!(figures(&mut pages, &[graphic(1, IMAGE, bbox(54.0, 280.0, 300.0, 510.0))]).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 3);
    }

    #[test]
    fn labels_in_a_diagram_belong_to_the_picture_and_body_text_does_not() {
        let runs = [
            prose(700.0),
            run("Client", 70.0, 520.0, 8.0, "Label"),
            run("Store", 220.0, 520.0, 8.0, "Label"),
            run("sends", 140.0, 545.0, 8.0, "Label"),
            prose(440.0),
        ];
        let boxes = [
            graphic(1, GraphicKind::Straight, bbox(60.0, 500.0, 130.0, 540.0)),
            graphic(1, GraphicKind::Straight, bbox(136.0, 520.0, 204.0, 520.0)),
            graphic(1, GraphicKind::Straight, bbox(210.0, 500.0, 280.0, 540.0)),
        ];
        let mut pages = [page(1, &runs)];
        let found = figures(&mut pages, &boxes);
        assert_eq!(found.len(), 1);
        assert!(found[0].1.top > 545.0, "the label above the arrow is in the picture: {found:?}");
        let kept: Vec<&str> = pages[0].content_lines().map(|line| line.text.as_str()).collect();
        assert_eq!(kept.len(), 2, "{kept:?}");
    }

    #[test]
    fn a_full_page_picture_is_shown_unless_it_lies_behind_a_page_of_text() {
        let picture = [graphic(1, IMAGE, bbox(0.0, 0.0, 612.0, 792.0))];
        let mut empty = [page(1, &[])];
        empty[0].role = PageRole::Empty;
        assert_eq!(figures(&mut empty, &picture).len(), 1);
        assert_eq!(empty[0].role, PageRole::Body);
        let full: Vec<TextRun> = (0..10).map(|row| prose(700.0 - row as f32 * 12.0)).collect();
        assert_eq!(figures(&mut [page(1, &full)], &picture), []);
    }

    /// Each label is only near the one below it. Following thousands of them from every drawing of a page took minutes.
    #[test]
    fn a_long_chain_of_labels_is_not_followed_to_its_end() {
        let mut runs = vec![prose(100.0)];
        runs.extend((0..40).map(|step| run("k", 70.0, 446.0 + step as f32 * 5.0, 4.0, "Label")));
        let drawing = [graphic(1, GraphicKind::Shape, bbox(60.0, 400.0, 100.0, 440.0)), graphic(1, GraphicKind::Shape, bbox(62.0, 402.0, 98.0, 438.0))];
        let found = figures(&mut [page(1, &runs)], &drawing);
        assert_eq!(found.len(), 1);
        let chain_end = 446.0 + 39.0 * 5.0;
        assert!(found[0].1.top > 446.0 && found[0].1.top < chain_end - 100.0, "{found:?}");
    }

    /// Every caption asked every line under it whether it is one of the page's labels.
    #[test]
    fn thousands_of_captions_over_thousands_of_labels_take_no_time() {
        let count = 2500;
        let top = 100.0 + count as f32 * 24.0;
        let mut runs = vec![prose(top + 40.0)];
        runs.extend((0..count).map(|index| run(&format!("Figure {} Lamp", index + 1), 54.0, top - index as f32 * 12.0, 10.0, "Body")));
        runs.extend((0..count).map(|index| run("ab", 60.0, 100.0 + (count - index) as f32 * 12.0, 7.0, "Label")));
        let drawing = [graphic(1, GraphicKind::Shape, bbox(300.0, 20.0, 360.0, 80.0)), graphic(1, GraphicKind::Shape, bbox(302.0, 22.0, 358.0, 78.0))];
        let started = std::time::Instant::now();
        let found = figures(&mut [page(1, &runs)], &drawing);
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "took {:?}", started.elapsed());
        assert_eq!(found.len(), 1, "the drawing under the last caption");
    }

    #[test]
    fn a_book_keeps_no_more_figures_than_the_limit() {
        let extra = 5;
        let pages = MAX_FIGURES_PER_DOCUMENT as u32 + extra;
        let pictures: Vec<PageGraphic> =
            (1..=pages).map(|index| graphic(index, GraphicKind::Image { fingerprint: u64::from(index) + 100 }, bbox(60.0, 300.0, 400.0, 500.0))).collect();
        let mut book: Vec<Page> = (1..=pages).map(|index| page(index, &[prose(700.0)])).collect();
        let found = figures(&mut book, &pictures);
        assert_eq!(found.len(), MAX_FIGURES_PER_DOCUMENT);
        assert_eq!(found.last().map(|(page, _)| *page), Some(pages - extra));
    }

    #[test]
    fn address_cards_a_framed_total_and_process_boxes_joined_by_arrows_are_text() {
        let card = |left: f32| {
            [
                graphic(1, GraphicKind::Shape, bbox(left, 640.0, left + 220.0, 720.0)),
                graphic(1, GraphicKind::Shape, bbox(left + 1.0, 641.0, left + 219.0, 719.0)),
            ]
        };
        let runs = vec![
            prose(760.0),
            run("Heron Boatyard", 72.0, 700.0, 11.0, "Body"),
            run("4 Quay Lane", 72.0, 685.0, 11.0, "Body"),
            run("Date: 3 May", 316.0, 700.0, 11.0, "Body"),
            run("Due: 3 June", 316.0, 685.0, 11.0, "Body"),
            run("Total 553.00", 470.0, 520.0, 11.0, "Body"),
            prose(400.0),
        ];
        let total = graphic(1, GraphicKind::Shape, bbox(460.0, 505.0, 560.0, 540.0));
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &[card(60.0).to_vec(), card(305.0).to_vec(), vec![total]].concat()), []);
        assert_eq!(pages[0].content_lines().count(), runs.len());

        let steps = ["Check the weather", "Lower the trailer", "Push off gently"];
        let mut runs = vec![prose(760.0), prose(400.0)];
        let mut drawn = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            let left = 40.0 + index as f32 * 200.0;
            runs.push(run(step, left + 20.0, 610.0, 14.0, "Sans"));
            drawn.push(graphic(1, GraphicKind::Shape, bbox(left, 600.0, left + 170.0, 630.0)));
            drawn.push(graphic(1, GraphicKind::Shape, bbox(left + 176.0, 608.0, left + 194.0, 622.0)));
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn), [], "steps of a process are read");
    }

    #[test]
    fn tiles_of_short_words_a_stack_of_totals_and_boxes_joined_by_wide_arrows_are_text() {
        let mut runs = vec![prose(760.0), prose(400.0)];
        let mut drawn = Vec::new();
        for (index, (figure, label)) in [("1,204", "boats in"), ("36", "new members"), ("4", "rescues")].into_iter().enumerate() {
            let left = 60.0 + index as f32 * 160.0;
            runs.push(run(figure, left + 70.0 - figure.len() as f32 * 5.0, 690.0, 20.0, "Bold"));
            runs.push(run(label, left + 70.0 - label.len() as f32 * 2.5, 670.0, 10.0, "Body"));
            drawn.push(graphic(1, GraphicKind::Shape, bbox(left, 660.0, left + 140.0, 720.0)));
        }
        let totals = ["Subtotal 425.00", "Tax 85.00", "Total 510.00"];
        for (row, line) in totals.iter().enumerate() {
            runs.push(run(line, 522.0 - line.len() as f32 * 5.0, 600.0 - row as f32 * 15.0, 11.0, "Body"));
        }
        drawn.push(graphic(1, GraphicKind::Shape, bbox(400.0, 560.0, 530.0, 620.0)));
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn), [], "tiles and totals hold text and nothing joins them");
        assert_eq!(pages[0].content_lines().count(), runs.len());

        let mut runs = vec![prose(760.0), prose(400.0)];
        let mut drawn = Vec::new();
        for (index, step) in ["Plan", "Build", "Test"].into_iter().enumerate() {
            let left = 40.0 + index as f32 * 190.0;
            runs.push(run(step, left + 50.0, 615.0, 14.0, "Sans"));
            drawn.push(graphic(1, GraphicKind::Shape, bbox(left, 600.0, left + 150.0, 640.0)));
            drawn.push(graphic(1, GraphicKind::Shape, bbox(left + 151.0, 608.0, left + 189.0, 632.0)));
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn).len(), 1, "one word in each box, joined by arrows: a diagram");

        let mut runs = vec![prose(760.0), prose(400.0)];
        let mut drawn = Vec::new();
        for (index, step) in ["Plan the hull", "Build the frame", "Test it afloat"].into_iter().enumerate() {
            let left = 40.0 + index as f32 * 190.0;
            runs.push(run(step, left + 20.0, 615.0, 14.0, "Sans"));
            drawn.push(graphic(1, GraphicKind::Shape, bbox(left, 600.0, left + 150.0, 640.0)));
            if index < 2 {
                drawn.push(graphic(1, GraphicKind::Shape, bbox(left + 151.0, 608.0, left + 189.0, 632.0)));
            }
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn), [], "steps joined by arrows wider than a thin line are read");
    }

    #[test]
    fn a_phrase_box_with_small_arrows_beside_it_is_text_and_a_chart_in_a_panel_beside_a_list_is_a_figure() {
        let mut runs = vec![prose(760.0), prose(300.0), run("Clean", 345.0, 640.0, 16.0, "Bold"), run("Rinse the deck well.", 345.0, 625.0, 12.0, "Body")];
        let mut drawn = vec![graphic(1, GraphicKind::Shape, bbox(310.0, 600.0, 482.0, 660.0))];
        drawn.extend([264.0, 490.0].map(|left| graphic(1, GraphicKind::Shape, bbox(left, 620.0, left + 34.0, 642.0))));
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn), [], "arrows pointing on from a box of text");

        runs.truncate(2);
        runs.push(run("Repairs per day", 74.0, 627.0, 13.0, "Bold"));
        runs.extend((0..3).map(|row| run("an item on the list for the week", 334.0, 600.0 - row as f32 * 17.0, 11.0, "Body")));
        let mut drawn = vec![graphic(1, GraphicKind::Shape, bbox(63.0, 498.0, 294.0, 648.0)), graphic(1, GraphicKind::Shape, bbox(302.0, 498.0, 533.0, 648.0))];
        drawn.extend([30.0, 52.0, 71.0, 45.0].iter().enumerate().map(|(index, height)| {
            let left = 89.0 + index as f32 * 30.0;
            graphic(1, GraphicKind::Straight, bbox(left, 524.0, left + 21.0, 524.0 + height))
        }));
        drawn.push(graphic(1, GraphicKind::Straight, bbox(81.0, 523.0, 260.0, 524.5)));
        let mut pages = [page(1, &runs)];
        let found = figures(&mut pages, &drawn);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.right < 302.0 && found[0].1.top < 627.0, "the bars only, not the panels: {found:?}");
    }

    #[test]
    fn the_last_row_of_a_table_over_a_note_sign_and_its_long_rule_stays_text() {
        let row = |name: &str, baseline: f32| {
            [(name, 72.0), ("Oil", 138.0), ("12h", 191.0), ("30 Paces", 246.0)].map(|(text, left)| run(text, left, baseline, 8.4, "Sans"))
        };
        let mut runs = vec![prose(700.0), prose(300.0)];
        runs.extend(row("BrassLamp", 480.0));
        runs.extend(row("WoodLamp", 450.0));
        runs.push(run("An advantage of the one over the other is longer runs.", 144.0, 398.0, 8.4, "Sans"));
        let mut drawn: Vec<PageGraphic> = [(72.0, 399.0, 86.0, 413.0), (77.0, 388.0, 102.0, 401.0), (100.0, 398.0, 116.0, 408.0)]
            .map(|(left, bottom, right, top)| graphic(1, GraphicKind::Shape, bbox(left, bottom, right, top)))
            .to_vec();
        drawn.push(graphic(1, GraphicKind::Straight, bbox(70.0, 412.8, 455.0, 416.8)));
        drawn.extend([71.0, 138.0, 191.0, 246.0].windows(2).map(|pair| graphic(1, GraphicKind::Straight, bbox(pair[0], 407.2, pair[1], 408.1))));
        let mut pages = [page(1, &runs)];
        let found = figures(&mut pages, &drawn);
        assert!(found.iter().all(|(_, figure)| figure.top < 440.0 && figure.right < 200.0), "{found:?}");
        assert!(pages[0].content_lines().any(|line| line.text.starts_with("WoodLamp")));
    }

    #[test]
    fn a_drawing_under_its_caption_ends_at_the_text_under_it_also_in_another_region() {
        let mut runs = vec![run("FIGURE 4.1 The masts of the harbour", 54.0, 700.0, 8.0, "Sans")];
        runs.extend((0..3).map(|row| prose(500.0 - row as f32 * 12.0)));
        let mut pages = [page(1, &runs)];
        pages[0].lines.iter_mut().skip(1).for_each(|line| line.region = 1);
        let drawn = [graphic(1, GraphicKind::Shape, bbox(80.0, 540.0, 300.0, 680.0)), graphic(1, GraphicKind::Shape, bbox(60.0, 300.0, 90.0, 330.0))];
        let found = figures(&mut pages, &drawn);
        assert!(found.iter().all(|(_, figure)| figure.bottom >= 500.0 || figure.top <= 340.0), "{found:?}");
    }

    /// Numbers that look random and are the same on every run.
    fn numbers(mut seed: u32) -> impl FnMut(u32) -> f32 {
        move |range| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) % range) as f32
        }
    }

    #[test]
    fn pieces_without_text_are_found_as_by_reading_the_text_in_each() {
        let mut next = numbers(11);
        for round in 0..200 {
            let runs: Vec<TextRun> = (0..12).map(|_| run("ab", next(200) * 2.0, next(60) * 5.0, 4.0 + next(6), "Body")).collect();
            let page = page(1, &runs);
            let pieces: Vec<PageGraphic> = (0..20)
                .map(|_| {
                    let (left, bottom) = (next(200) * 2.0, next(60) * 5.0);
                    graphic(1, GraphicKind::Shape, bbox(left, bottom, left + next(4) * next(60), bottom + next(4) * next(60)))
                })
                .collect();
            let group = Group { bbox: pieces[0].bbox, pieces: pieces.iter().collect(), reach: GROUP_GAP };
            let has_text = |bbox: &BoundingBox| page.content_lines().any(|line| line.pieces.iter().any(|piece| is_in(bbox, piece)));
            let read: Vec<&PageGraphic> = pieces.iter().filter(|piece| !has_text(&piece.bbox)).collect();
            assert_eq!(TextPlaces::of(&page).textless_pieces(&group), read, "round {round}");
        }
    }

    #[test]
    fn a_chart_in_a_panel_of_thousands_of_lines_over_a_page_full_of_text_takes_no_time() {
        let mut runs = vec![prose(20.0), prose(8.0)];
        runs.extend((0..40_000).map(|index| run("ab", 700.0 + (index % 100) as f32 * 12.0, 40.0 + (index / 100) as f32 * 5.0, 4.0, "Body")));
        let mut drawn = vec![graphic(1, GraphicKind::Shape, bbox(0.0, 0.0, 600.0, 2100.0))];
        drawn.extend((0..4_000).map(|index| {
            let left = 236.0 + index as f32 * 0.015;
            graphic(1, GraphicKind::Shape, bbox(left, 40.0, left + 0.02, 2050.0))
        }));
        drawn.extend((0..198).map(|index| {
            let (left, bottom) = (240.0 + (index % 3) as f32 * 20.0, 50.0 + (index / 3) as f32 * 30.0);
            graphic(1, GraphicKind::Straight, bbox(left, bottom, left + 12.0, bottom + 10.0 + (index % 3) as f32 * 5.0))
        }));
        // Large enough that the panel is no background of the page.
        let mut pages = [Page { width: 2500.0, height: 2200.0, ..page(1, &runs) }];
        let started = std::time::Instant::now();
        assert!(!figures(&mut pages, &drawn).is_empty());
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "took {:?}", started.elapsed());
    }

    #[test]
    fn rows_that_share_their_columns_are_found_as_by_comparing_every_cell() {
        let mut next = numbers(5);
        for round in 0..2_000 {
            let mut edges = |count: usize| -> Vec<f32> { (0..count).map(|_| next(80) * 1.5).collect() };
            let (upper, lower) = (edges(9), edges(6));
            let shared = upper.iter().filter(|left| lower.iter().any(|start| (*start - **left).abs() <= PLACE_TOLERANCE)).count();
            assert_eq!(share_columns(&sorted_edges(&upper), &sorted_edges(&lower)), shared >= MIN_TABLE_ROW_CELLS, "round {round}: {upper:?} {lower:?}");
        }
    }

    #[test]
    fn close_lines_of_thousands_of_cells_take_no_time() {
        let mut runs = vec![prose(700.0)];
        // No cell stands under one of the line above.
        runs.extend((0..40).flat_map(|line| (0..6_000).map(move |cell| run("a", (cell * 40 + line) as f32 * 10.0, 100.0 + line as f32 * 0.5, 4.0, "Body"))));
        let mut one_line_each = page(1, &runs[..1]);
        one_line_each.lines.extend(runs[1..].chunks(6_000).flat_map(lines_of));
        assert_eq!(one_line_each.lines.len(), 41);
        let started = std::time::Instant::now();
        table_rows(&one_line_each);
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "took {:?}", started.elapsed());
    }

    /// Each caption's zone ends at the text under it in its own column; the thousands of lines beside it don't count.
    #[test]
    fn thousands_of_captions_beside_thousands_of_lines_take_no_time() {
        let count = 50_000;
        let mut runs: Vec<TextRun> =
            (0..count).map(|index| run(&format!("Figure {} Lamp", index + 1), 54.0, 100.0 + index as f32 * 30.0, 10.0, "Body")).collect();
        runs.extend((0..count).map(|index| run("one two three four five six seven", 400.0, 90.0 + index as f32 * 30.0, 10.0, "Body")));
        let mut page = page(1, &runs);
        page.areas = vec![bbox(0.0, 0.0, 300.0, 1e6), bbox(300.0, 0.0, 612.0, 1e6)];
        page.lines.iter_mut().filter(|line| line.left >= 300.0).for_each(|line| line.region = 1);
        let started = std::time::Instant::now();
        let zones = zones_under_captions(&page, &[]);
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "took {:?}", started.elapsed());
        // Under the lowest caption, down to the end of the page.
        let lowest = zones.iter().map(|zone| zone.bbox).find(|zone| zone.bottom == 0.0).unwrap();
        assert!((90.0..100.0).contains(&lowest.top) && lowest.right == 300.0, "{lowest:?}");
    }

    /// The definition: every line shares an edge with another one.
    fn each_shares_an_edge(texts: &[BoxText]) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() <= PLACE_TOLERANCE;
        let shares =
            |one: &BoxText, other: &BoxText| near(one.left, other.left) || near(one.right, other.right) || near(one.left + one.right, other.left + other.right);
        texts.len() >= 2 && texts.iter().enumerate().all(|(index, one)| texts.iter().enumerate().any(|(other, text)| other != index && shares(one, text)))
    }

    #[test]
    fn lines_set_as_text_are_found_as_by_comparing_every_two() {
        let mut seed = 7_u32;
        let mut next = |range: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % range
        };
        for round in 0..400 {
            let count = next(7) as usize;
            let spread = [12, 40, 200][round % 3];
            let texts: Vec<BoxText> = (0..count)
                .map(|_| {
                    let left = next(spread) as f32 * 1.5;
                    BoxText { left, right: left + next(spread) as f32 * 1.5, text: String::new() }
                })
                .collect();
            assert_eq!(is_set_as_text(&texts), each_shares_an_edge(&texts), "round {round}");
        }
    }

    #[test]
    fn a_box_of_thousands_of_lines_takes_no_time() {
        const LINES: usize = 120_000;
        // Each line starts where only one other does, as far from it in the box as can be.
        let column = |index: usize| index.min(LINES - 1 - index) as f32 * (PLACE_TOLERANCE + 0.5);
        let texts: Vec<BoxText> = (0..LINES).map(|index| BoxText { left: column(index), right: column(index) + 2.0, text: String::new() }).collect();
        let started = std::time::Instant::now();
        assert!(is_set_as_text(&texts));
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "{:?}", started.elapsed());
    }

    #[test]
    fn the_dots_and_dates_of_a_timeline_mark_a_list() {
        let mut runs = vec![prose(760.0)];
        let mut drawn = vec![graphic(1, GraphicKind::Straight, bbox(78.0, 520.0, 80.0, 730.0))];
        for row in 0..4 {
            let baseline = 700.0 - row as f32 * 50.0;
            drawn.push(graphic(1, GraphicKind::Shape, bbox(73.0, baseline - 2.0, 84.0, baseline + 9.0)));
            drawn.push(graphic(1, GraphicKind::Straight, bbox(92.0, baseline - 5.0, 125.0, baseline + 13.0)));
            runs.push(run(&format!("{}", 1800 + row * 50), 97.0, baseline, 10.0, "Body"));
            runs.push(run("one two three four five six seven eight nine", 134.0, baseline + 2.0, 10.0, "Body"));
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn), []);
        let read: String = pages[0].content_lines().map(|line| line.text.clone()).collect();
        assert!(["1800", "1850", "1900", "1950"].iter().all(|year| read.contains(year)), "the dates are read: {read}");
    }

    #[test]
    fn fields_drawn_as_boxes_that_touch_are_a_drawing_and_a_table_of_boxes_is_not() {
        let rows: [&[(f32, f32, &str)]; 3] = [
            &[(100.0, 220.0, "Bow lamp"), (220.0, 340.0, "Stern lamp")],
            &[(100.0, 340.0, "Mast")],
            &[(100.0, 160.0, "Oars"), (160.0, 260.0, "Rope"), (260.0, 340.0, "Sail")],
        ];
        let mut runs = vec![prose(760.0), prose(400.0)];
        let mut drawn = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let bottom = 600.0 - index as f32 * 24.0;
            for (left, right, name) in row.iter() {
                drawn.push(graphic(1, GraphicKind::Straight, bbox(*left, bottom, *right, bottom + 24.0)));
                runs.push(run(name, left + 6.0, bottom + 9.0, 8.0, "Sans"));
            }
        }
        let mut pages = [page(1, &runs)];
        assert_eq!(figures(&mut pages, &drawn).len(), 1);
        assert_eq!(pages[0].content_lines().count(), 2, "the field names belong to the drawing");
    }

    #[test]
    fn labels_drawn_just_under_a_drawing_join_it() {
        let upper = [graphic(1, GraphicKind::Straight, bbox(180.0, 525.0, 300.0, 585.0)), graphic(1, GraphicKind::Shape, bbox(200.0, 530.0, 260.0, 580.0))];
        let lower = [graphic(1, GraphicKind::Straight, bbox(180.0, 488.0, 214.0, 513.0)), graphic(1, GraphicKind::Straight, bbox(257.0, 488.0, 300.0, 513.0))];
        let runs = [prose(700.0), run("Kettle", 184.0, 495.0, 7.0, "Label"), run("Ladder", 260.0, 495.0, 7.0, "Label"), prose(300.0)];
        let mut pages = [page(1, &runs)];
        let found = figures(&mut pages, &[upper.to_vec(), lower.to_vec()].concat());
        assert_eq!(found.len(), 1);
        assert!(found[0].1.bottom <= 488.0, "{found:?}");
        assert_eq!(pages[0].content_lines().count(), 2);
    }
}
