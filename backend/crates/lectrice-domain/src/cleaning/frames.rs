//! Rule 0b: text in drawn frames. A box drawn around text (a card, a box of a poster or a slide, a step, the date of a
//! timeline) is a region of its own: its lines are read whole, box by box, and never mixed with the text beside it. Boxes
//! are read in rows from the left when their rows line up, else column by column (an XY cut). Between the other text of
//! the page a box stands where a figure would (`figure_places`). A box inside a box is laid out the same way, inside it.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use super::beside_text::BlockBesideText;
use super::figure_places::place_among;
use super::lines::{Edges, Line, build_lines};
use super::reading_order::reading_regions;
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, TextRun};

/// Smaller boxes are bullets, ticks or underlines.
const MIN_FRAME_WIDTH: f32 = 16.0;
const MIN_FRAME_HEIGHT: f32 = 10.0;
/// A box drawn twice (its fill and its outline, a shadow): edges this close are the same edge.
const SAME_EDGE: f32 = 3.0;
/// Rules above and below a pull quote: thin, at least this wide, and at most this far apart.
const MAX_RULE_THICKNESS: f32 = 3.0;
const MIN_RULED_WIDTH: f32 = 60.0;
const MAX_RULED_HEIGHT: f32 = 300.0;
/// A vertical timeline has at least this many dates; its last entry reaches at most this many date gaps under its date.
const MIN_TIMELINE_DATES: usize = 3;
const MAX_LAST_ENTRY_GAPS: f32 = 1.5;
/// A cycle has three to a dozen boxes, each this share of the mean as far from the middle as the others.
const MIN_CYCLE_BOXES: usize = 3;
const MAX_CYCLE_BOXES: usize = 12;
const MAX_RING_DEVIATION: f32 = 0.3;
/// Text stands inside a box up to this much over its edge.
const SLACK: f32 = 1.5;
/// Text on the same baseline as the text in a box and this close to it, in sizes, runs through the box: a highlight or a
/// key, not a box of its own.
const SAME_ROW_RATIO: f32 = 0.15;
const RUNS_ON_RATIO: f32 = 1.0;
/// A box is beside other text when they share this much of the lower one's height.
const MIN_SHARED_HEIGHT: f32 = 0.5;
/// A box of a few words on one row is a label; text beside it with this many words is a sentence it belongs to.
const MAX_LABEL_WORDS: usize = 3;
const MIN_SENTENCE_WORDS: usize = 4;
const MIN_PHRASE_WORDS: usize = 3;
/// A label heads the box under it when the gap between them is at most this many times the box's height.
const MAX_HEAD_GAP_RATIO: f32 = 2.0;
/// A PDF is untrusted input: pages with more drawn shapes or text than this keep the plain reading order.
const MAX_GRAPHICS: usize = 2_000;
const MAX_CANDIDATES: usize = 600;
const MAX_RUNS: usize = 3_000;
/// …and so do pages where the text outside the boxes is compared this often with the rows inside them. A page of cards
/// needs some ten thousand.
const MAX_ROW_LOOKS: usize = 3_000_000;
/// Boxes inside boxes inside boxes: deeper ones are read as plain text of the box around them.
const MAX_DEPTH: usize = 4;
/// The middle of a line of text, as a share of its size above the baseline.
const LINE_MIDDLE_RATIO: f32 = 0.3;
/// Lines of one paragraph follow each other at most this many sizes apart.
const MAX_LINE_PITCH_RATIO: f32 = 1.8;

/// What earlier rules found on the page.
#[derive(Default)]
pub struct Found<'a> {
    /// Where the tables stand. A table with running text beside it is a box of its own, however close that text comes to its rows.
    pub tables: &'a [BoundingBox],
    pub blocks: Vec<BlockBesideText>,
    /// The entries of each list of terms (`term_lists`).
    pub lists: Vec<Vec<Entry<'a>>>,
}

/// The page's lines in reading order, and the area of each region (a line's `region` is its index).
pub fn lay_out(page: u32, runs: &[&TextRun], graphics: &[&PageGraphic], found: &Found<'_>) -> (Vec<Line>, Vec<BoundingBox>) {
    let mut frames = if runs.len() > MAX_RUNS || graphics.len() > MAX_GRAPHICS { Vec::new() } else { text_frames(runs, graphics) };
    let mut areas = Vec::new();
    // The shades and boxes of a block beside the text are its own, and so are the rows of its tables, which can be wider than their words.
    let is_part_of = |part: &BoundingBox, block: &BlockBesideText| overlaps(&block.bbox, part) && !holds(part, &block.bbox);
    let own: Vec<BoundingBox> = frames.extract_if(.., |frame| found.blocks.iter().any(|block| is_part_of(frame, block))).collect();
    let entries = timeline_entries(runs, &frames).or_else(|| cycle_entries(runs, &frames, graphics));
    let (own_tables, tables): (Vec<BoundingBox>, Vec<BoundingBox>) =
        found.tables.iter().partition(|table| found.blocks.iter().any(|block| overlaps(&block.bbox, table)));
    let with_its_parts = |block: &BlockBesideText| {
        let its_tables: Vec<&BoundingBox> = own_tables.iter().filter(|table| overlaps(&block.bbox, table)).collect();
        let is_own_row = |run: &TextRun| its_tables.iter().any(|table| holds(table, &run.bbox));
        let with_rows = runs.iter().filter(|run| is_own_row(run)).fold(block.bbox, |whole, run| whole.union(run.bbox));
        let with_shades = own.iter().filter(|part| is_part_of(part, block)).fold(with_rows, |whole, part| whole.union(*part));
        let takes_text = runs.iter().any(|run| overlaps(&with_shades, &run.bbox) && !holds(&with_rows, &run.bbox));
        if takes_text { with_rows } else { with_shades }
    };
    let tables = tables.into_iter().filter(|table| has_sentence_beside(table, runs));
    // A picture without text is no box to read: it is placed as every figure is.
    for bbox in tables.chain(found.blocks.iter().filter(|block| !block.is_picture).map(with_its_parts)) {
        if !frames.iter().any(|frame| is_same_box(frame, &bbox)) {
            frames.push(bbox);
        }
    }
    let lists: Vec<&[Entry]> = entries.as_deref().map_or_else(|| found.lists.iter().map(Vec::as_slice).collect(), |entries| vec![entries]);
    let lines = lay_out_in(page, runs, &Parts { frames: &frames, blocks: &found.blocks, lists: &lists }, None, 0, &mut areas);
    (lines, areas)
}

/// What a part of the page holds besides plain text.
#[derive(Default, Clone, Copy)]
struct Parts<'a> {
    frames: &'a [BoundingBox],
    /// All of the page.
    blocks: &'a [BlockBesideText],
    lists: &'a [&'a [Entry<'a>]],
}

/// A part of the page read whole and in a set order: the entry of a timeline or a list of terms (its date or term, `head`, first, and
/// what is remarked at its right last) or a box of a cycle.
pub struct Entry<'a> {
    pub head: Option<BoundingBox>,
    pub remark: Option<BoundingBox>,
    pub area: BoundingBox,
    /// Its own text, the head's included. The area can hold more: a font may claim that its letters are as high as the page.
    pub texts: Vec<&'a TextRun>,
}

/// The place of all entries of a list together.
fn area_of(entries: &[Entry<'_>]) -> BoundingBox {
    entries.iter().skip(1).fold(entries[0].area, |whole, entry| whole.union(entry.area))
}

/// Entries that are told by their areas: each text belongs to the first one that holds it.
fn entries_in<'a>(areas: impl Iterator<Item = (Option<BoundingBox>, BoundingBox)>, runs: &[&'a TextRun]) -> Vec<Entry<'a>> {
    let mut entries: Vec<Entry> = areas.map(|(head, area)| Entry { head, remark: None, area, texts: Vec::new() }).collect();
    for run in runs.iter().copied() {
        if let Some(entry) = entries.iter_mut().find(|entry| holds(&entry.area, &run.bbox)) {
            entry.texts.push(run);
        }
    }
    entries
}

/// Three or more dates (labels in boxes of one width) stacked in a column, with text on either side of them and nothing
/// across the column between the first date and the last entry: a vertical timeline. An entry is the date and the text that
/// starts beside the column from the date down to the next date. Entries may alternate sides and start lower than their
/// date, so the plain order would pair a date with the wrong entry.
fn timeline_entries<'a>(runs: &[&'a TextRun], frames: &[BoundingBox]) -> Option<Vec<Entry<'a>>> {
    let near = |a: f32, b: f32| (a - b).abs() <= SAME_EDGE;
    let labels: Vec<&BoundingBox> = frames.iter().filter(|frame| holds_a_label(frame, runs)).collect();
    let mut dates: Vec<BoundingBox> = labels
        .iter()
        .copied()
        .filter(|frame| labels.iter().filter(|other| near(other.left, frame.left) && near(other.right, frame.right)).count() >= MIN_TIMELINE_DATES)
        .copied()
        .collect();
    if dates.len() < MIN_TIMELINE_DATES {
        return None;
    }
    dates.sort_by(|one, other| other.top.total_cmp(&one.top));
    if dates.windows(2).any(|pair| !near(pair[0].left, pair[1].left) || pair[1].top >= pair[0].bottom) {
        return None;
    }
    let (spine_left, spine_right) = (dates[0].left, dates[0].right);
    let in_a_date = |run: &TextRun| dates.iter().any(|date| holds(date, &run.bbox));
    let crosses = |run: &TextRun| run.bbox.left < spine_right && run.bbox.right > spine_left;
    let tallest_gap = dates.windows(2).map(|pair| pair[0].top - pair[1].top).fold(0.0, f32::max);
    let first_top = dates[0].top + SLACK;
    // The timeline ends at the first text across the column below the last date, or a gap's length under it.
    let last_top = dates[dates.len() - 1].top;
    let end = runs
        .iter()
        .filter(|run| !in_a_date(run) && crosses(run) && run.bbox.top < last_top)
        .map(|run| run.bbox.top)
        .fold(last_top - tallest_gap * MAX_LAST_ENTRY_GAPS, f32::max);
    let mut areas = dates.clone();
    for run in runs.iter().filter(|run| !in_a_date(run) && run.bbox.top <= first_top && run.bbox.top > end) {
        if crosses(run) {
            return None;
        }
        let owner = dates.iter().rposition(|date| run.bbox.top <= date.top + SLACK)?;
        areas[owner] = areas[owner].union(run.bbox);
    }
    let every_date_has_an_entry = areas.iter().zip(&dates).all(|(area, date)| area != date);
    let apart = areas.windows(2).all(|pair| pair[1].top < pair[0].bottom);
    (every_date_has_an_entry && apart).then(|| entries_in(dates.iter().copied().map(Some).zip(areas), runs))
}

/// Three to a dozen boxes of text set round an empty middle, not in a grid, with lines or arrows among them and no text
/// between them: a cycle, read clockwise from the top box. A grid of boxes keeps its rows.
fn cycle_entries<'a>(runs: &[&'a TextRun], frames: &[BoundingBox], graphics: &[&PageGraphic]) -> Option<Vec<Entry<'a>>> {
    // A box around all the text is the page's or the slide's background.
    let around_all = |frame: &BoundingBox| runs.iter().all(|run| holds(frame, &run.bbox));
    let usable: Vec<&BoundingBox> = frames.iter().filter(|frame| !around_all(frame)).collect();
    let boxes: Vec<BoundingBox> =
        usable.iter().filter(|frame| !usable.iter().any(|other| other != *frame && encloses(other, frame))).map(|frame| **frame).collect();
    if !(MIN_CYCLE_BOXES..=MAX_CYCLE_BOXES).contains(&boxes.len()) {
        return None;
    }
    let centre_of = |bbox: &BoundingBox| ((bbox.left + bbox.right) / 2.0, (bbox.bottom + bbox.top) / 2.0);
    let centres: Vec<(f32, f32)> = boxes.iter().map(centre_of).collect();
    let count = centres.len() as f32;
    let middle = (centres.iter().map(|centre| centre.0).sum::<f32>() / count, centres.iter().map(|centre| centre.1).sum::<f32>() / count);
    let spread = |axis: fn(&(f32, f32)) -> f32| {
        let values = centres.iter().map(axis);
        values.clone().fold(f32::NEG_INFINITY, f32::max) - values.fold(f32::INFINITY, f32::min)
    };
    let (width, height) = (spread(|centre| centre.0), spread(|centre| centre.1));
    let smallest = boxes.iter().map(|bbox| bbox.width().min(bbox.height())).fold(f32::INFINITY, f32::min);
    if width < smallest || height < smallest {
        return None;
    }
    // On one ring: each box as far from the middle as the others, measured on the ring's own width and height.
    let distances: Vec<f32> = centres.iter().map(|centre| ((centre.0 - middle.0) / width).hypot((centre.1 - middle.1) / height)).collect();
    let mean = distances.iter().sum::<f32>() / count;
    if distances.iter().any(|distance| (distance - mean).abs() > mean * MAX_RING_DEVIATION) {
        return None;
    }
    let shares = |one: &BoundingBox, other: &BoundingBox, row: bool| {
        let (a, b) = if row { ((one.bottom, one.top), (other.bottom, other.top)) } else { ((one.left, one.right), (other.left, other.right)) };
        let (a_middle, b_middle) = ((a.0 + a.1) / 2.0, (b.0 + b.1) / 2.0);
        a_middle > b.0 && a_middle < b.1 || b_middle > a.0 && b_middle < a.1
    };
    let in_a_grid = boxes.iter().all(|one| {
        let others = || boxes.iter().filter(move |other| *other != one);
        others().any(|other| shares(one, other, true)) && others().any(|other| shares(one, other, false))
    });
    let ring = boxes.iter().fold(boxes[0], |ring, bbox| ring.union(*bbox));
    let in_a_box = |bbox: &BoundingBox| boxes.iter().any(|frame| holds(frame, bbox));
    let text_between = runs.iter().any(|run| !in_a_box(&run.bbox) && overlaps(&ring, &run.bbox));
    let connectors = graphics
        .iter()
        .filter(|graphic| !matches!(graphic.kind, GraphicKind::Image { .. }) && overlaps(&ring, &graphic.bbox))
        .filter(|graphic| !in_a_box(&graphic.bbox) && !boxes.iter().any(|frame| holds(&graphic.bbox, frame)))
        .take(MAX_CANDIDATES)
        .count();
    if in_a_grid || text_between || connectors + 1 < boxes.len() {
        return None;
    }
    let angle = |centre: &(f32, f32)| (centre.1 - middle.1).atan2(centre.0 - middle.0);
    let top = centres.iter().enumerate().max_by(|(_, one), (_, other)| one.1.total_cmp(&other.1).then(other.0.total_cmp(&one.0)))?.0;
    let start = angle(&centres[top]);
    let clockwise = |centre: &(f32, f32)| (start - angle(centre)).rem_euclid(std::f32::consts::TAU);
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|one, other| clockwise(&centres[*one]).total_cmp(&clockwise(&centres[*other])));
    Some(entries_in(order.into_iter().map(|index| (None, boxes[index])), runs))
}

/// The lines of a list, each entry read whole, in the entries' order.
fn lay_out_entries(page: u32, runs: &[&TextRun], parts: &Parts<'_>, entries: &[Entry<'_>], depth: usize, areas: &mut Vec<BoundingBox>) -> Vec<Line> {
    let owned = entries.iter().enumerate().flat_map(|(index, entry)| entry.texts.iter().map(move |run| (std::ptr::from_ref(*run), index)));
    let owners: HashMap<*const TextRun, usize> = owned.collect();
    // In the order they were drawn.
    let mut texts: Vec<Vec<&TextRun>> = vec![Vec::new(); entries.len()];
    for run in runs.iter().copied() {
        if let Some(owner) = owners.get(&std::ptr::from_ref(run)) {
            texts[*owner].push(run);
        }
    }
    let mut read = Vec::new();
    for (entry, own) in entries.iter().zip(texts) {
        let (in_head, own): (Vec<&TextRun>, Vec<&TextRun>) = own.into_iter().partition(|run| entry.head.is_some_and(|head| holds(&head, &run.bbox)));
        let (in_remark, text): (Vec<&TextRun>, Vec<&TextRun>) = own.into_iter().partition(|run| entry.remark.is_some_and(|remark| holds(&remark, &run.bbox)));
        if let Some(head) = entry.head {
            read.extend(lay_out_in(page, &in_head, &Parts::default(), Some(head), depth, areas));
        }
        let inner: Vec<BoundingBox> =
            parts.frames.iter().copied().filter(|frame| Some(*frame) != entry.head && *frame != entry.area && holds(&entry.area, frame)).collect();
        read.extend(lay_out_in(page, &text, &Parts { frames: &inner, blocks: parts.blocks, lists: &[] }, Some(entry.area), depth, areas));
        if let Some(remark) = entry.remark {
            read.extend(lay_out_in(page, &in_remark, &Parts::default(), Some(remark), depth, areas));
        }
    }
    read
}

/// The runs of each box that holds text and doesn't cut a line, and the runs outside all of them.
pub fn split_by_frames<'a>(runs: Vec<&'a TextRun>, graphics: &[&PageGraphic]) -> Vec<Vec<&'a TextRun>> {
    if runs.len() > MAX_RUNS || graphics.len() > MAX_GRAPHICS {
        return vec![runs];
    }
    let frames = text_frames(&runs, graphics);
    let outermost = outermost(&frames, &[], &runs);
    let mut parts: Vec<Vec<&TextRun>> = vec![Vec::new(); outermost.len() + 1];
    for run in runs {
        let part = outermost.iter().position(|frame| holds(frame, &run.bbox)).map_or(0, |index| index + 1);
        parts[part].push(run);
    }
    parts.retain(|part| !part.is_empty());
    parts
}

fn lay_out_in(page: u32, runs: &[&TextRun], parts: &Parts<'_>, bounds: Option<BoundingBox>, depth: usize, areas: &mut Vec<BoundingBox>) -> Vec<Line> {
    let Parts { frames, blocks, lists } = *parts;
    // The boxes around a date or an entry are the list's own.
    let of_a_list = |frame: &BoundingBox| lists.iter().map(|list| area_of(list)).any(|area| overlaps(frame, &area) && !holds(frame, &area));
    let beside_lists: Vec<BoundingBox> = frames.iter().copied().filter(|frame| !of_a_list(frame)).collect();
    let outermost = if depth < MAX_DEPTH { heads_first(in_reading_order(outermost(&beside_lists, blocks, runs)), runs) } else { Vec::new() };
    let (boxed_lists, lists): (Vec<&[Entry]>, Vec<&[Entry]>) =
        lists.iter().copied().partition(|list| outermost.iter().any(|frame| holds(frame, &area_of(list))));
    let listed: HashSet<*const TextRun> = lists.iter().copied().flatten().flat_map(|entry| &entry.texts).map(|run| std::ptr::from_ref(*run)).collect();
    let is_apart = |run: &TextRun| listed.contains(&std::ptr::from_ref(run)) || outermost.iter().any(|frame| holds(frame, &run.bbox));
    let outside: Vec<&TextRun> = runs.iter().copied().filter(|run| !is_apart(run)).collect();
    let regions = reading_regions(&outside);
    let local_areas: Vec<BoundingBox> = regions.iter().map(|region| bounds.map_or(region.area, |bounds| clip(region.area, bounds))).collect();
    let mut lines: Vec<Line> = regions.iter().enumerate().flat_map(|(index, region)| build_lines(page, index, &region.content)).collect();
    let mut places: Vec<usize> = {
        let placed: Vec<&Line> = lines.iter().collect();
        // A heading beside the top of a box stands higher than the box: the box comes after it.
        let stands_higher = |line: &Line, frame: &BoundingBox| line.right <= frame.left && line.baseline + line.size * LINE_MIDDLE_RATIO > frame.top;
        outermost
            .iter()
            .map(|frame| {
                if let Some(place) = place_beside_text(frame, blocks, &placed) {
                    return place;
                }
                let place = place_among(&placed, &local_areas, frame);
                place + placed[place..].iter().take_while(|line| stands_higher(line, frame)).count()
            })
            .collect()
    };
    // Boxes side by side are read one after the other, where the first of them stands.
    let mut row_start = 0;
    for index in 1..=outermost.len() {
        if index == outermost.len() || !is_beside(&outermost[index - 1], &outermost[index]) {
            let first = places[row_start..index].iter().copied().min().unwrap_or_default();
            places[row_start..index].fill(first);
            row_start = index;
        }
    }
    let list_places: Vec<usize> = {
        let placed: Vec<&Line> = lines.iter().collect();
        lists.iter().map(|list| place_among(&placed, &local_areas, &area_of(list))).collect()
    };
    let base = areas.len();
    areas.extend(local_areas);
    let boxed_blocks = outermost.iter().filter_map(|frame| Some((frame, blocks.iter().find(|block| holds(frame, &block.bbox))?)));
    let pictures = blocks.iter().filter(|block| block.is_picture).map(|block| (&block.bbox, block));
    let boxed_blocks: Vec<(&BoundingBox, &BlockBesideText)> = boxed_blocks.chain(pictures).collect();
    for line in &mut lines {
        line.region += base;
        line.in_box = bounds.is_some();
        if blocks.iter().any(|block| block.has_line(line)) {
            continue;
        }
        let beside = boxed_blocks.iter().filter(|(frame, block)| block.sets_edges_of(frame, line)).map(|(_, block)| block.edges);
        if let Some(edges) = beside.reduce(|all, edges| Edges { left: all.left.or(edges.left), right: all.right.or(edges.right) }) {
            line.beside_block = edges;
            // Running text: the spaces of a justified line can be as wide as those between cells.
            line.cell_lefts.truncate(1);
        }
    }
    let mut boxed: Vec<(usize, Vec<Line>)> = Vec::new();
    for (frame, place) in outermost.iter().zip(places) {
        let inside: Vec<&TextRun> = runs.iter().copied().filter(|run| holds(frame, &run.bbox)).collect();
        let inner: Vec<BoundingBox> = frames.iter().copied().filter(|other| other != frame && encloses(frame, other)).collect();
        let inner_lists: Vec<&[Entry]> = boxed_lists.iter().copied().filter(|list| holds(frame, &area_of(list))).collect();
        boxed.push((place, lay_out_in(page, &inside, &Parts { frames: &inner, blocks, lists: &inner_lists }, Some(*frame), depth + 1, areas)));
    }
    for (list, place) in lists.iter().zip(list_places) {
        let entries = lay_out_entries(page, runs, parts, list, depth + 1, areas);
        let next = boxed.iter().position(|(other, _)| *other > place).unwrap_or(boxed.len());
        boxed.insert(next, (place, entries));
    }
    // Boxes at the same place keep their reading order: the last one goes in first. One on the left can stand lower than one on the right.
    boxed.sort_by_key(|(place, _)| *place);
    for (place, box_lines) in boxed.into_iter().rev() {
        lines.splice(place..place, box_lines);
    }
    lines
}

/// A block beside running text (`beside_text`) stands before the first line beside it, or beside the box drawn around it. A line right
/// over the block that follows closely on the one above it can end that paragraph, so the block comes after it.
fn place_beside_text(frame: &BoundingBox, blocks: &[BlockBesideText], lines: &[&Line]) -> Option<usize> {
    let block = blocks.iter().find(|block| holds(frame, &block.bbox)).filter(|block| block.is_read_beside())?;
    let first = lines.iter().position(|line| block.is_beside(frame, line))?;
    let ends_the_text_above = |index: usize| {
        let (Some(upper), Some(line)) = (index.checked_sub(1).and_then(|above| lines.get(above)), lines.get(index)) else { return false };
        let pitch = upper.baseline - line.baseline;
        line.baseline > frame.top && pitch > 0.0 && pitch <= line.size * MAX_LINE_PITCH_RATIO
    };
    (first..).find(|index| !ends_the_text_above(*index))
}

/// The boxes of the page that hold text, each once.
fn text_frames(runs: &[&TextRun], graphics: &[&PageGraphic]) -> Vec<BoundingBox> {
    let candidates = graphics
        .iter()
        .filter(|graphic| !matches!(graphic.kind, GraphicKind::Image { .. }))
        .map(|graphic| graphic.bbox)
        .filter(|bbox| bbox.width() >= MIN_FRAME_WIDTH && bbox.height() >= MIN_FRAME_HEIGHT && bbox.width().is_finite() && bbox.height().is_finite())
        .take(MAX_CANDIDATES)
        .chain(ruled_areas(runs, graphics))
        .filter(|bbox| runs.iter().any(|run| holds(bbox, &run.bbox)));
    let mut frames: Vec<BoundingBox> = Vec::new();
    for candidate in candidates {
        let mut joined = candidate;
        while let Some(same) = frames.iter().position(|frame| is_same_box(frame, &joined)) {
            joined = joined.union(frames.swap_remove(same));
        }
        frames.push(joined);
    }
    let looks = Cell::new(0);
    frames.retain(|frame| !cuts_a_line(frame, runs, &looks));
    if looks.get() > MAX_ROW_LOOKS {
        frames.clear();
    }
    frames
}

/// The area between a rule and the next rule under it of the same width, when its text is lines one under the other (a
/// pull quote ruled above and below). Rows of several pieces between rules are a table's.
fn ruled_areas(runs: &[&TextRun], graphics: &[&PageGraphic]) -> Vec<BoundingBox> {
    let mut rules: Vec<BoundingBox> = graphics
        .iter()
        .filter(|graphic| matches!(graphic.kind, GraphicKind::Straight))
        .map(|graphic| graphic.bbox)
        .filter(|bbox| bbox.height() <= MAX_RULE_THICKNESS && bbox.width() >= MIN_RULED_WIDTH && bbox.width().is_finite())
        .take(MAX_CANDIDATES)
        .collect();
    rules.sort_by(|one, other| other.top.total_cmp(&one.top));
    let near = |a: f32, b: f32| (a - b).abs() <= SAME_EDGE;
    // The border of a table cell goes on into the next cell's, or meets a line down its side.
    let in_a_grid = |rule: &BoundingBox| {
        graphics.iter().take(MAX_CANDIDATES).filter(|graphic| matches!(graphic.kind, GraphicKind::Straight)).any(|graphic| {
            let other = graphic.bbox;
            let touches_an_end = near(other.right, rule.left) || near(other.left, rule.right);
            other != *rule && touches_an_end && other.bottom <= rule.top + SAME_EDGE && other.top >= rule.bottom - SAME_EDGE
        })
    };
    let mut areas = Vec::new();
    for (index, upper) in rules.iter().enumerate() {
        let Some(lower) = rules[index + 1..].iter().find(|lower| near(lower.left, upper.left) && near(lower.right, upper.right)) else { continue };
        let area = upper.union(*lower);
        if area.height() < MIN_FRAME_HEIGHT || area.height() > MAX_RULED_HEIGHT || in_a_grid(upper) || in_a_grid(lower) {
            continue;
        }
        let mut held: Vec<&&TextRun> = runs.iter().filter(|run| holds(&area, &run.bbox)).collect();
        held.sort_by(|one, other| one.baseline.total_cmp(&other.baseline));
        let one_per_row = held.windows(2).all(|pair| pair[1].baseline - pair[0].baseline > pair[0].font_size.max(pair[1].font_size) * SAME_ROW_RATIO);
        if !held.is_empty() && one_per_row {
            areas.push(area);
        }
    }
    areas
}

/// One box drawn twice: its fill and its outline, or with a shadow.
fn is_same_box(one: &BoundingBox, other: &BoundingBox) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= SAME_EDGE;
    near(one.left, other.left) && near(one.right, other.right) && near(one.top, other.top) && near(one.bottom, other.bottom)
}

/// Text that reaches over the edge of the box, or goes on right after the text in it on the same baseline. `looks` counts
/// the comparisons of the whole page; past [`MAX_ROW_LOOKS`] the answer is yes at once.
fn cuts_a_line(frame: &BoundingBox, runs: &[&TextRun], looks: &Cell<usize>) -> bool {
    let mut rows: Vec<&TextRun> = runs.iter().copied().filter(|run| holds(frame, &run.bbox)).collect();
    rows.sort_by(|one, other| one.baseline.total_cmp(&other.baseline));
    let largest = rows.iter().map(|run| run.font_size).fold(0.0, f32::max);
    let runs_on = |outside: &TextRun| {
        let near_rows = rows.partition_point(|run| run.baseline < outside.baseline - largest * SAME_ROW_RATIO);
        rows[near_rows..].iter().take_while(|run| run.baseline <= outside.baseline + largest * SAME_ROW_RATIO).any(|run| {
            looks.set(looks.get() + 1);
            let gap = (outside.bbox.left - run.bbox.right).max(run.bbox.left - outside.bbox.right);
            (outside.baseline - run.baseline).abs() <= run.font_size * SAME_ROW_RATIO && gap <= run.font_size * RUNS_ON_RATIO
        })
    };
    runs.iter().any(|run| looks.get() > MAX_ROW_LOOKS || !holds(frame, &run.bbox) && (overlaps(frame, &run.bbox) || runs_on(run)))
}

/// The boxes not inside another one that have text or another box beside them. A box around all the text, or alone in its
/// band of the page, says nothing about the order and is left out; boxes that touch are the cells of a table.
fn outermost(frames: &[BoundingBox], blocks: &[BlockBesideText], runs: &[&TextRun]) -> Vec<BoundingBox> {
    let usable: Vec<&BoundingBox> = frames
        .iter()
        .filter(|frame| {
            let held = runs.iter().filter(|run| holds(frame, &run.bbox)).count();
            held > 0 && held < runs.len()
        })
        .collect();
    let unrelated = |one: &BoundingBox, other: &BoundingBox| one != other && !holds(one, other) && !holds(other, one);
    let cells: Vec<&BoundingBox> = frames.iter().filter(|frame| frames.iter().any(|other| unrelated(frame, other) && gap(frame, other) <= SAME_EDGE)).collect();
    let in_a_cell = |frame: &BoundingBox| cells.iter().any(|cell| holds(cell, frame));
    // Asked for every pair of boxes: worked out once for each box.
    let labels: Vec<bool> = usable.iter().map(|frame| holds_a_label(frame, runs)).collect();
    let phrases: Vec<bool> = usable.iter().map(|frame| words_in(frame, runs) >= MIN_PHRASE_WORDS).collect();
    // Labels of a list stand in a column of their own: the dates of a timeline. A lone one is a tab (a page number).
    let labelled_items: Vec<&BoundingBox> =
        usable.iter().zip(&labels).filter(|(frame, is_label)| **is_label && has_sentence_beside(frame, runs)).map(|(frame, _)| *frame).collect();
    let in_a_column = |frame: &BoundingBox| {
        let near = |a: f32, b: f32| (a - b).abs() <= SAME_EDGE;
        labelled_items.iter().any(|other| other != &frame && near(other.left, frame.left) && near(other.right, frame.right))
    };
    let heading: Vec<bool> = usable
        .iter()
        .zip(&labels)
        .map(|(frame, is_label)| *is_label && usable.iter().zip(&labels).any(|(other, other_label)| !other_label && heads(frame, other)))
        .collect();
    let has_neighbour = |index: usize| {
        let frame = usable[index];
        // Only a word or two can stand under a picture beside the text.
        let is_block = |block: &BlockBesideText| holds(frame, &block.bbox) && runs.iter().all(|run| !holds(frame, &run.bbox) || holds(&block.bbox, &run.bbox));
        if blocks.iter().any(is_block) {
            return true;
        }
        if labels[index] {
            // Short phrases in boxes side by side (the steps of a process) are read box by box; single words are a diagram's.
            let box_beside = usable
                .iter()
                .zip(labels.iter().zip(&phrases))
                .any(|(other, (is_label, is_phrase))| unrelated(frame, other) && is_beside(frame, other) && (!is_label || phrases[index] && *is_phrase));
            // The dates of a timeline in a row, each over its entry.
            let heads_in_a_row =
                heading[index] && usable.iter().zip(&heading).any(|(other, heads)| *heads && unrelated(frame, other) && is_beside(frame, other));
            return box_beside || heads_in_a_row || labelled_items.contains(&frame) && in_a_column(frame);
        }
        let text_beside = runs.iter().any(|run| !holds(frame, &run.bbox) && is_beside(frame, &run.bbox));
        text_beside || usable.iter().any(|other| unrelated(frame, other) && is_beside(frame, other))
    };
    let kept: Vec<&BoundingBox> = (0..usable.len()).filter(|index| !in_a_cell(usable[*index]) && has_neighbour(*index)).map(|index| usable[index]).collect();
    kept.iter().filter(|frame| !kept.iter().any(|other| other != *frame && encloses(other, frame))).map(|frame| **frame).collect()
}

/// One label (a word or two on one row) is a box of a diagram among other labels, and an item of a list beside a sentence.
fn holds_a_label(frame: &BoundingBox, runs: &[&TextRun]) -> bool {
    let held: Vec<&&TextRun> = runs.iter().filter(|run| holds(frame, &run.bbox)).collect();
    let one_row = held.iter().all(|run| (run.baseline - held[0].baseline).abs() <= run.font_size * SAME_ROW_RATIO);
    one_row && words_in(frame, runs) <= MAX_LABEL_WORDS
}

fn has_sentence_beside(frame: &BoundingBox, runs: &[&TextRun]) -> bool {
    runs.iter().any(|run| !holds(frame, &run.bbox) && is_beside(frame, &run.bbox) && run.text.split_whitespace().count() >= MIN_SENTENCE_WORDS)
}

fn words_in(frame: &BoundingBox, runs: &[&TextRun]) -> usize {
    runs.iter().filter(|run| holds(frame, &run.bbox)).map(|run| run.text.split_whitespace().count()).sum()
}

/// A label centred over a box of its own below it heads that box: the date of a timeline over its entry.
fn heads(label: &BoundingBox, other: &BoundingBox) -> bool {
    let centre = |bbox: &BoundingBox| (bbox.left + bbox.right) / 2.0;
    let under = other.top <= label.bottom + SLACK && label.bottom - other.top <= other.height() * MAX_HEAD_GAP_RATIO;
    under && (centre(label) - centre(other)).abs() <= label.width().min(other.width()) / 2.0
}

/// A row of labels over a row of as many boxes, one over each, is read label by label, each with the box it heads.
fn heads_first(frames: Vec<BoundingBox>, runs: &[&TextRun]) -> Vec<BoundingBox> {
    let row_end = |start: usize| (start + 1..frames.len()).find(|index| !is_beside(&frames[index - 1], &frames[*index])).unwrap_or(frames.len());
    let mut ordered = Vec::with_capacity(frames.len());
    let mut start = 0;
    while start < frames.len() {
        let end = row_end(start);
        let next_end = if end < frames.len() { row_end(end) } else { end };
        let (labels, boxes) = (&frames[start..end], &frames[end..next_end]);
        let pairs = labels.len() >= 2 && labels.len() == boxes.len();
        if pairs && labels.iter().zip(boxes).all(|(label, under)| holds_a_label(label, runs) && heads(label, under)) {
            ordered.extend(labels.iter().zip(boxes).flat_map(|(label, under)| [*label, *under]));
            start = next_end;
        } else {
            ordered.extend_from_slice(labels);
            start = end;
        }
    }
    ordered
}

/// Left or right of the box, over at least half the height of the lower of the two.
fn is_beside(frame: &BoundingBox, other: &BoundingBox) -> bool {
    let apart = other.right <= frame.left + SLACK || other.left >= frame.right - SLACK;
    let shared = frame.top.min(other.top) - frame.bottom.max(other.bottom);
    apart && shared >= frame.height().min(other.height()) * MIN_SHARED_HEIGHT
}

/// The larger of the horizontal and vertical distance; negative when the boxes overlap.
fn gap(one: &BoundingBox, other: &BoundingBox) -> f32 {
    (one.left.max(other.left) - one.right.min(other.right)).max(one.bottom.max(other.bottom) - one.top.min(other.top))
}

/// Rows of boxes from the top when white space runs across the whole set between them, else columns from the left, and so on
/// inside each part.
fn in_reading_order(mut frames: Vec<BoundingBox>) -> Vec<BoundingBox> {
    if frames.len() < 2 {
        return frames;
    }
    frames.sort_by(|one, other| other.top.total_cmp(&one.top));
    let mut lowest = f32::INFINITY;
    for index in 1..frames.len() {
        lowest = lowest.min(frames[index - 1].bottom);
        if frames[index].top <= lowest + SAME_EDGE {
            let lower = frames.split_off(index);
            return [in_reading_order(frames), in_reading_order(lower)].concat();
        }
    }
    frames.sort_by(|one, other| one.left.total_cmp(&other.left));
    let mut rightmost = f32::NEG_INFINITY;
    for index in 1..frames.len() {
        rightmost = rightmost.max(frames[index - 1].right);
        if frames[index].left >= rightmost - SAME_EDGE {
            let right = frames.split_off(index);
            return [in_reading_order(frames), in_reading_order(right)].concat();
        }
    }
    // Boxes over each other: the drawing order of the text inside decides.
    frames
}

fn holds(frame: &BoundingBox, bbox: &BoundingBox) -> bool {
    bbox.left >= frame.left - SLACK && bbox.right <= frame.right + SLACK && bbox.bottom >= frame.bottom - SLACK && bbox.top <= frame.top + SLACK
}

fn encloses(outer: &BoundingBox, inner: &BoundingBox) -> bool {
    holds(outer, inner) && !is_same_box(outer, inner)
}

pub fn overlaps(one: &BoundingBox, other: &BoundingBox) -> bool {
    one.left < other.right && other.left < one.right && one.bottom < other.top && other.bottom < one.top
}

fn clip(area: BoundingBox, bounds: BoundingBox) -> BoundingBox {
    BoundingBox { left: area.left.max(bounds.left), bottom: area.bottom.max(bounds.bottom), right: area.right.min(bounds.right), top: area.top.min(bounds.top) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaning::lines::tests::run;

    fn frame(left: f32, bottom: f32, right: f32, top: f32) -> PageGraphic {
        PageGraphic { pdf_page: 1, bbox: BoundingBox { left, bottom, right, top }, kind: GraphicKind::Shape }
    }

    fn texts(runs: &[TextRun], graphics: &[PageGraphic]) -> Vec<String> {
        let (lines, _) = lay_out(1, &runs.iter().collect::<Vec<_>>(), &graphics.iter().collect::<Vec<_>>(), &Found::default());
        lines.into_iter().map(|line| line.text).collect()
    }

    /// A box with a title and three items, `rows` apart, all lines on the same heights as in the other boxes.
    fn card(name: &str, left: f32) -> Vec<TextRun> {
        let mut runs = vec![run(&format!("Title {name}"), left + 8.0, 690.0, 12.0, "Bold")];
        runs.extend((0..3).map(|row| run(&format!("item {row} of {name}"), left + 8.0, 670.0 - row as f32 * 14.0, 10.0, "Body")));
        runs
    }

    #[test]
    fn boxes_side_by_side_are_read_whole_one_after_the_other() {
        let lefts = [60.0, 220.0, 380.0];
        let runs: Vec<TextRun> =
            [vec![run("A Poster", 60.0, 740.0, 20.0, "Bold")], lefts.iter().zip(["one", "two", "three"]).flat_map(|(left, name)| card(name, *left)).collect()]
                .concat();
        let boxes: Vec<PageGraphic> = lefts.iter().map(|left| frame(*left, 620.0, left + 150.0, 710.0)).collect();
        let read = texts(&runs, &boxes);
        let names: Vec<&str> = read.iter().skip(1).map(|text| text.rsplit(' ').next().unwrap_or_default()).collect();
        assert_eq!(names, ["one", "one", "one", "one", "two", "two", "two", "two", "three", "three", "three", "three"], "{read:?}");
    }

    #[test]
    fn a_grid_of_boxes_is_read_row_by_row_and_columns_of_boxes_column_by_column() {
        let tall = |name: &str, left: f32, top: f32, height: f32| {
            (run(&format!("box {name} holds a sentence"), left + 6.0, top - 16.0, 10.0, "Body"), frame(left, top - height, left + 150.0, top))
        };
        let at = |name: &str, left: f32, top: f32| tall(name, left, top, 30.0);
        let names = |runs: &[TextRun], boxes: &[PageGraphic]| texts(runs, boxes).iter().map(|text| text[4..5].to_string()).collect::<Vec<_>>();
        let grid = [at("a", 60.0, 700.0), at("b", 220.0, 700.0), at("c", 60.0, 600.0), at("d", 220.0, 600.0)];
        let (runs, boxes): (Vec<TextRun>, Vec<PageGraphic>) = grid.into_iter().rev().unzip();
        assert_eq!(names(&runs, &boxes), ["a", "b", "c", "d"]);
        let columns = [at("a", 60.0, 700.0), at("b", 60.0, 660.0), tall("c", 220.0, 690.0, 50.0), at("d", 220.0, 630.0)];
        let (runs, boxes): (Vec<TextRun>, Vec<PageGraphic>) = columns.into_iter().rev().unzip();
        assert_eq!(names(&runs, &boxes), ["a", "b", "c", "d"]);
    }

    #[test]
    fn short_phrases_in_boxes_on_one_row_are_read_box_by_box_and_single_words_stay_together() {
        let row = |words: [&str; 3]| {
            let runs: Vec<TextRun> = words.iter().enumerate().map(|(index, text)| run(text, 50.0 + index as f32 * 200.0, 600.0, 14.0, "Body")).collect();
            let boxes: Vec<PageGraphic> = (0..3).map(|index| frame(40.0 + index as f32 * 200.0, 590.0, 190.0 + index as f32 * 200.0, 625.0)).collect();
            texts(&runs, &boxes)
        };
        assert_eq!(row(["Check the weather", "Lower the trailer", "Push off gently"]), ["Check the weather", "Lower the trailer", "Push off gently"]);
        assert_eq!(row(["Client", "Proxy", "Store"]).len(), 1, "the labels of a diagram");
    }

    #[test]
    fn the_dates_of_a_timeline_in_boxes_are_read_each_with_the_entry_under_it() {
        let mut runs = Vec::new();
        let mut boxes = Vec::new();
        for (index, year) in ["1890", "1921", "1958"].into_iter().enumerate() {
            let left = 40.0 + index as f32 * 190.0;
            runs.push(run(year, left + 70.0, 690.0, 12.0, "Body"));
            boxes.push(frame(left + 40.0, 680.0, left + 140.0, 710.0));
            runs.push(run(&format!("entry of {year} holds a sentence"), left + 6.0, 600.0, 10.0, "Body"));
            boxes.push(frame(left, 580.0, left + 180.0, 640.0));
        }
        let read = texts(&runs, &boxes);
        assert_eq!(read, ["1890", "entry of 1890 holds a sentence", "1921", "entry of 1921 holds a sentence", "1958", "entry of 1958 holds a sentence"]);
    }

    #[test]
    fn a_box_alone_in_its_band_and_a_highlight_inside_a_line_change_nothing() {
        let runs =
            [run("before the box", 60.0, 700.0, 10.0, "Body"), run("inside the box", 70.0, 660.0, 10.0, "Body"), run("after", 60.0, 620.0, 10.0, "Body")];
        assert_eq!(texts(&runs, &[frame(60.0, 645.0, 400.0, 680.0)]), ["before the box", "inside the box", "after"]);
        let (lines, _) = lay_out(1, &runs.iter().collect::<Vec<_>>(), &[&frame(60.0, 645.0, 400.0, 680.0)], &Found::default());
        assert!(lines.iter().all(|line| !line.in_box), "nothing beside it: not a region of its own");
        let line = [run("a word", 60.0, 700.0, 10.0, "Body"), run("key", 92.0, 700.0, 10.0, "Body"), run("in a line", 111.0, 700.0, 10.0, "Body")];
        assert_eq!(texts(&line, &[frame(90.0, 696.0, 108.0, 710.0)]), ["a word key in a line"]);
    }

    #[test]
    fn the_dates_of_a_timeline_stand_before_their_events_and_a_lone_tab_is_no_box() {
        let mut runs = Vec::new();
        let mut boxes = Vec::new();
        for (row, year) in ["1790", "1850", "1902"].iter().enumerate() {
            let baseline = 700.0 - row as f32 * 40.0;
            runs.push(run(year, 96.0, baseline, 11.0, "Body"));
            boxes.push(PageGraphic { kind: GraphicKind::Straight, ..frame(92.0, baseline - 6.0, 125.0, baseline + 12.0) });
            runs.push(run(&format!("Something happened in the harbour that year {row}."), 134.0, baseline + 2.0, 11.0, "Body"));
        }
        let read = texts(&runs.iter().rev().cloned().collect::<Vec<_>>(), &boxes);
        assert_eq!(read.iter().step_by(2).map(String::as_str).collect::<Vec<_>>(), ["1790", "1850", "1902"], "{read:?}");
        let tab = [run("412", 80.0, 594.0, 8.0, "Bold"), run("Part Four of the Harbour Guide Book", 140.0, 594.0, 9.0, "Body")];
        let (lines, _) = lay_out(1, &tab.iter().collect::<Vec<_>>(), &[&frame(26.0, 590.0, 131.0, 611.0)], &Found::default());
        assert!(lines.iter().all(|line| !line.in_box));
    }

    #[test]
    fn labels_in_boxes_of_a_diagram_and_cells_that_touch_are_no_regions() {
        let labels = [run("Client", 70.0, 600.0, 9.0, "Sans"), run("Gateway", 190.0, 600.0, 9.0, "Sans"), run("Store", 310.0, 600.0, 9.0, "Sans")];
        let boxes: Vec<PageGraphic> = [60.0, 180.0, 300.0].iter().map(|left| frame(*left, 590.0, left + 80.0, 615.0)).collect();
        let (lines, _) = lay_out(1, &labels.iter().collect::<Vec<_>>(), &boxes.iter().collect::<Vec<_>>(), &Found::default());
        assert!(lines.iter().all(|line| !line.in_box));
        let cells: Vec<PageGraphic> = [60.0, 140.0, 220.0].iter().map(|left| frame(*left, 590.0, left + 80.0, 640.0)).collect();
        let text = [run("Name of the first", 64.0, 620.0, 9.0, "Sans"), run("Name of the second", 144.0, 620.0, 9.0, "Sans")];
        let (lines, _) = lay_out(1, &text.iter().collect::<Vec<_>>(), &cells.iter().collect::<Vec<_>>(), &Found::default());
        assert!(lines.iter().all(|line| !line.in_box));
    }

    fn rule(left: f32, bottom: f32, right: f32) -> PageGraphic {
        PageGraphic { kind: GraphicKind::Straight, ..frame(left, bottom, right, bottom + 2.0) }
    }

    #[test]
    fn a_pull_quote_ruled_above_and_below_beside_the_body_is_read_whole() {
        let mut runs: Vec<TextRun> = (0..3).map(|row| run(&format!("quote line {row}"), 358.0, 704.0 - row as f32 * 20.0, 15.0, "Italic")).collect();
        runs.extend((0..6).map(|row| run(&format!("body line {row} of the paragraph beside the quote"), 63.0, 715.0 - row as f32 * 15.0, 11.0, "Body")));
        let read = texts(&runs, &[rule(354.0, 651.0, 533.0), rule(354.0, 723.0, 533.0)]);
        let quote_at: Vec<usize> = read.iter().enumerate().filter(|(_, text)| text.starts_with("quote")).map(|(index, _)| index).collect();
        assert_eq!(quote_at.len(), 3, "{read:?}");
        assert!(quote_at.windows(2).all(|pair| pair[1] == pair[0] + 1), "the quote stays together: {read:?}");
        let cells =
            [run("Name", 100.0, 690.0, 10.0, "Body"), run("Value", 200.0, 690.0, 10.0, "Body"), run("a note beside it all", 400.0, 690.0, 10.0, "Body")];
        let (lines, _) = lay_out(1, &cells.iter().collect::<Vec<_>>(), &[&rule(90.0, 680.0, 300.0), &rule(90.0, 700.0, 300.0)], &Found::default());
        assert!(lines.iter().all(|line| !line.in_box), "a table row between rules is no quote");
    }

    #[test]
    fn the_dates_on_the_line_of_a_vertical_timeline_are_each_read_with_the_entry_that_starts_beside_them() {
        let mut runs = Vec::new();
        let mut boxes = Vec::new();
        for (index, year) in ["1820", "1866", "1901", "1944"].into_iter().enumerate() {
            let top = 670.0 - index as f32 * 45.0;
            runs.push(run(year, 285.0, top - 10.0, 9.0, "Body"));
            boxes.push(frame(279.0, top - 13.5, 309.0, top));
            let left = if index % 2 == 0 { 120.0 } else { 322.0 };
            runs.push(run(&format!("The keepers of {year} kept the"), left, top - 23.0, 10.0, "Body"));
            runs.push(run(&format!("lamp lit through {year}."), left + 40.0, top - 36.0, 10.0, "Body"));
        }
        runs.push(run("A paragraph across the page after the timeline ends.", 63.0, 450.0, 11.0, "Body"));
        let read = texts(&runs.iter().rev().cloned().collect::<Vec<_>>(), &boxes);
        let years: Vec<&str> = read.iter().filter(|text| text.len() == 4).map(String::as_str).collect();
        assert_eq!(years, ["1820", "1866", "1901", "1944"], "{read:?}");
        for year in ["1820", "1866", "1901", "1944"] {
            let at = read.iter().position(|text| text == year).unwrap_or_default();
            assert!(read[at + 1].ends_with(&format!("{year} kept the")), "{year} is followed by its own entry: {read:?}");
        }
        assert!(read.last().is_some_and(|text| text.starts_with("A paragraph")), "{read:?}");
    }

    #[test]
    fn boxes_round_an_empty_middle_with_arrows_are_read_clockwise_and_a_grid_by_rows() {
        let at = |name: &str, centre: (f32, f32)| {
            (
                run(&format!("{name} holds a phrase"), centre.0 - 40.0, centre.1, 10.0, "Body"),
                frame(centre.0 - 70.0, centre.1 - 20.0, centre.0 + 70.0, centre.1 + 20.0),
            )
        };
        let arrows: Vec<PageGraphic> =
            [(200.0, 600.0), (390.0, 600.0), (390.0, 410.0), (200.0, 410.0)].iter().map(|(x, y)| frame(*x, *y, x + 34.0, y + 22.0)).collect();
        let first = |read: Vec<String>| read.iter().map(|text| text.split(' ').next().unwrap_or_default().to_string()).collect::<Vec<_>>();
        let diamond = [at("top", (310.0, 620.0)), at("left", (130.0, 500.0)), at("right", (490.0, 500.0)), at("bottom", (310.0, 380.0))];
        let (runs, mut graphics): (Vec<TextRun>, Vec<PageGraphic>) = diamond.into_iter().unzip();
        graphics.extend(arrows.iter().cloned());
        assert_eq!(first(texts(&runs, &graphics)), ["top", "right", "bottom", "left"]);
        let grid = [at("a", (130.0, 620.0)), at("b", (490.0, 620.0)), at("c", (130.0, 380.0)), at("d", (490.0, 380.0))];
        let (runs, mut graphics): (Vec<TextRun>, Vec<PageGraphic>) = grid.into_iter().unzip();
        graphics.extend(arrows);
        assert_eq!(first(texts(&runs, &graphics)), ["a", "b", "c", "d"]);
    }

    /// Thousands of boxes and runs: the page keeps its plain order, at once.
    #[test]
    fn a_page_of_thousands_of_boxes_takes_no_time() {
        let runs: Vec<TextRun> = (0..MAX_RUNS).map(|index| run("w", (index % 60) as f32 * 9.0, (index / 60) as f32 * 9.0, 6.0, "Body")).collect();
        let boxes: Vec<PageGraphic> = (0..MAX_GRAPHICS)
            .map(|index| {
                frame((index % 60) as f32 * 9.0 - 1.0, (index / 60) as f32 * 9.0 - 3.0, (index % 60) as f32 * 9.0 + 6.0, (index / 60) as f32 * 9.0 + 6.0)
            })
            .collect();
        let started = std::time::Instant::now();
        let (lines, _) = lay_out(1, &runs.iter().collect::<Vec<_>>(), &boxes.iter().collect::<Vec<_>>(), &Found::default());
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "took {:?}", started.elapsed());
        assert!(!lines.is_empty());
    }

    /// Hundreds of boxes one inside the other around one long row, and as much text on that row outside them: every box
    /// compared all the text outside with its whole row.
    #[test]
    fn text_compared_too_often_with_the_rows_of_boxes_keeps_the_plain_order() {
        let row = |first: f32, word: &str| (0..1400).map(move |index| run(word, first + index as f32 * 8.0, 3008.0, 2.0, "Body")).collect::<Vec<_>>();
        let nested = |count: usize| -> Vec<PageGraphic> {
            (0..count).map(|index| index as f32 * 4.0).map(|grown| frame(3000.0 - grown, 3000.0 - grown, 14_300.0 + grown, 3020.0 + grown)).collect()
        };
        let runs = [row(3010.0, "ab"), row(20_000.0, "cd")].concat();
        let in_boxes = |boxes: &[PageGraphic]| {
            let (lines, _) = lay_out(1, &runs.iter().collect::<Vec<_>>(), &boxes.iter().collect::<Vec<_>>(), &Found::default());
            lines.iter().filter(|line| line.in_box).count()
        };
        assert!(in_boxes(&nested(1)) > 0, "one box is a region");
        assert_eq!(in_boxes(&nested(MAX_CANDIDATES)), 0);
    }

    /// Hundreds of labels in boxes side by side: every box asked every other one for the text it holds.
    #[test]
    fn hundreds_of_labelled_boxes_side_by_side_take_no_time() {
        let lefts = || (0..MAX_CANDIDATES).map(|index| 20.0 + index as f32 * 40.0);
        let labels = lefts().flat_map(|left| (0..3).map(move |word| run("ab", left + 2.0 + word as f32 * 9.0, 105.0, 2.0, "Body")));
        let above = (0..1100).map(|index| run("cd", 20.0 + (index % 500) as f32 * 12.0, 300.0 + (index / 500) as f32 * 6.0, 2.0, "Body"));
        let runs: Vec<TextRun> = labels.chain(above).collect();
        let boxes: Vec<PageGraphic> = lefts().map(|left| frame(left, 100.0, left + 30.0, 112.0)).collect();
        let started = std::time::Instant::now();
        let (lines, _) = lay_out(1, &runs.iter().collect::<Vec<_>>(), &boxes.iter().collect::<Vec<_>>(), &Found::default());
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "took {:?}", started.elapsed());
        assert!(lines.iter().all(|line| !line.in_box), "labels among labels are no regions");
    }
}
