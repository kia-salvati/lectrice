//! B2: the pure PDF cleaning rules (`PdfContent` -> `CleanedDocument`) and the `DocumentCleaner`
//! implementation. Rule numbers follow the order the pipeline below applies them in.

mod assemble;
mod bands;
mod beside_text;
mod between;
mod block_text;
mod bullets;
mod chapters;
mod code;
mod decoration;
mod figure_places;
mod figures;
mod fonts;
mod footnote_places;
mod footnotes;
mod frames;
mod grids;
mod headings;
mod hyphenation;
mod junk;
mod line_kinds;
mod lines;
mod margin_notes;
mod normalize;
mod note_marks;
mod open_tables;
mod page;
mod page_labels;
mod page_roles;
mod places;
mod points;
mod profile;
mod reading_order;
mod references;
mod removed;
mod signs;
mod slanted;
mod small_forms;
mod speech_filters;
mod table_edges;
mod table_headers;
mod tables;
mod term_lists;
mod toc;

pub use speech_filters::say_powers;
pub use toc::build_toc;

use std::collections::{HashMap, HashSet};

use assemble::{Assembler, PageContent, PageItem, PlacedLine};
use bands::{mark_loose_page_numbers, mark_running_headers};
use beside_text::{BlockBesideText, Drawn, blocks_beside_text};
use bullets::mark_drawn_bullets;
use chapters::chapters_in_headers;
use figure_places::{cut_columns_at_wide_figures, place_among};
use figures::{pictures_among, take_figures};
use fonts::FontStyle;
use footnotes::{Footnote, FootnoteReader, note_rules, raise_letters};
use frames::{Found, lay_out, overlaps, split_by_frames};
use grids::{GridTable, take_grid_tables};
use hyphenation::Vocabulary;
use junk::mark_junk_lines;
use line_kinds::{
    Column, LineKind, classify_line, demote_continuations, demote_fixed_width_prose, demote_lone_inline_code, mark_command_sessions, mark_lettered_items,
    mark_listings_by_shape, mark_numbered_items, mark_wrapped_headings, starts_caption,
};
use lines::{Line, LineRole, build_lines, split_captions};
use margin_notes::{margin_notes, split_margin_notes};
use note_marks::take_marks;
use open_tables::take_open_tables;
use page::{Page, PageRole};
use page_labels::{page_labels, resolve_labels};
use page_roles::classify_pages;
use places::{keep_unplaced, take_unplaced};
use points::{put_points_back, take_points};
use profile::Profile;
use reading_order::fragments_from_the_top;
use references::take_reference_lists;
use removed::removed_lines;
use signs::take_signs;
use slanted::{mark_slanted, side_notes, slanted_lines};
use table_headers::take_header_rows;
use tables::mark_table_rows;
use term_lists::term_lists;

use crate::cancellation::Cancellation;
use crate::cleaned::{CleanedDocument, FigureRegion};
use crate::deadline::{Deadline, WorkLimits};
use crate::error::{AppError, AppResult, ErrorName};
use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, PdfContent, TextRun};
use crate::ports::DocumentCleaner;

/// Raise this whenever a rule changes what a cleaned document looks like.
pub const CLEANER_VERSION: u32 = 21;

/// A region with fewer body lines than this says nothing about where its column starts and ends.
const MIN_COLUMN_LINES: usize = 3;
/// A region at most this share of the page's text column wide is a column of its own.
const MAX_NARROW_COLUMN_SHARE: f32 = 0.5;

/// On a page with more graphics than this, those shorter than a line or a box are left out of the search for tables and boxes.
const MAX_COMPARED_GRAPHICS: usize = 1_500;
const MIN_LINE_LENGTH: f32 = 8.0;
/// More lines than this on a page are no text boxes.
const MAX_COMPARED_LINES: usize = 500;

/// A page whose text is narrower than this share of it (a title page) says nothing about the column width…
const MIN_COLUMN_SHARE: f32 = 0.4;
/// …and a usual one is taken.
const DEFAULT_COLUMN_SHARE: f32 = 0.75;

/// The pipeline (rules 0–20).
#[derive(Debug, Default, Clone, Copy)]
pub struct RuleBasedCleaner;

impl DocumentCleaner for RuleBasedCleaner {
    fn version(&self) -> u32 {
        CLEANER_VERSION
    }

    fn clean(&self, content: PdfContent, deadline: &Deadline, cancellation: &Cancellation) -> AppResult<CleanedDocument> {
        let cleaned = clean_within(content, &WorkLimits { deadline, cancellation })?;
        if cleaned.blocks.is_empty() {
            return Err(AppError::new(ErrorName::PdfNoText).with_detail(format!("no blocks left after cleaning {} pages", cleaned.page_count)));
        }
        Ok(cleaned)
    }
}

/// [`RuleBasedCleaner`]'s cleaning without limits.
pub fn clean_content(content: &PdfContent) -> CleanedDocument {
    unlimited(|limits| clean_within(content.clone(), limits))
}

/// For work that can fail only at a limit.
fn unlimited<T>(work: impl FnOnce(&WorkLimits<'_>) -> AppResult<T>) -> T {
    let limits = WorkLimits { deadline: &Deadline::never(), cancellation: &Cancellation::default() };
    work(&limits).unwrap_or_else(|error| unreachable!("only a limit can fail: {error}"))
}

/// The limits are looked at before each page of every step that compares the things on a page with each other, and in the steps after the
/// pages, which go through the whole document.
fn clean_within(mut content: PdfContent, limits: &WorkLimits<'_>) -> AppResult<CleanedDocument> {
    let unplaced = take_unplaced(&mut content);
    let mut tables: HashMap<u32, Vec<BoundingBox>> = HashMap::new();
    let mut pages = build_pages(&content, &mut tables, limits)?;
    let labels = resolve_labels(&pages);
    mark_running_headers(&mut pages, &labels);
    let chapters = if content.outline.is_empty() { chapters_in_headers(&pages, &labels) } else { Vec::new() };
    mark_loose_page_numbers(&mut pages);
    pages.iter_mut().for_each(|page| mark_junk_lines(&mut page.lines));
    let bullets = mark_drawn_bullets(&mut pages, &content.graphics);
    classify_pages(&mut pages, &content.outline);
    let kept_pages: Vec<&Page> = pages.iter().filter(|page| !page.role.is_dropped()).collect();
    let profile = Profile::from_pages(&kept_pages);
    let is_table_line = |graphic: &PageGraphic| {
        graphic.kind == GraphicKind::Straight && tables.get(&graphic.pdf_page).is_some_and(|boxes| boxes.iter().any(|table| holds(table, &graphic.bbox)))
    };
    let is_bullet = |graphic: &PageGraphic| bullets.get(&graphic.pdf_page).is_some_and(|marks| marks.contains(&graphic.bbox));
    let drawings: Vec<PageGraphic> = content.graphics.iter().filter(|graphic| !is_table_line(graphic) && !is_bullet(graphic)).cloned().collect();
    let figures = take_figures(&mut pages, &drawings, &profile, limits)?;
    for page in &mut pages {
        cut_columns_at_wide_figures(page, figures.get(&page.index).map_or(&[][..], Vec::as_slice));
    }
    mark_slanted(&mut pages, &figures);
    keep_unplaced(&mut pages, &unplaced);
    let mut reader = FootnoteReader::new(note_rules(&content.graphics));
    for page in pages.iter_mut().filter(|page| page.role == PageRole::Body) {
        reader.read(page, &profile);
    }
    let mut footnotes = reader.into_footnotes();
    pages.iter_mut().for_each(|page| raise_letters(page, &footnotes));
    for page in pages.iter_mut().filter(|page| !page.role.is_dropped()) {
        let beside = margin_notes(page, figures.get(&page.index).map_or(&[][..], Vec::as_slice));
        footnotes.entry(page.index).or_default().extend(beside);
    }
    for page in &pages {
        footnotes.entry(page.index).or_default().extend(side_notes(page));
    }
    let vocabulary = Vocabulary::from_lines(pages.iter().flat_map(Page::content_lines));

    // The last line of a page inside a command session.
    let mut open_session: Option<Line> = None;
    let contents: Vec<PageContent> = pages
        .iter()
        .filter(|page| !page.role.is_dropped())
        .map(|page| {
            limits.check()?;
            let figures = figures.get(&page.index).map_or(&[][..], Vec::as_slice);
            Ok(page_content(page, footnotes.remove(&page.index).unwrap_or_default(), figures, &profile, &mut open_session))
        })
        .collect::<AppResult<_>>()?;
    let mut blocks = Assembler::new(&profile, &vocabulary, &content.outline).assemble(contents, limits)?;
    let references = take_reference_lists(&mut blocks, limits)?;
    let marks = take_marks(&mut blocks, !references.is_empty());
    limits.check()?;
    let removed = removed_lines(&pages).into_iter().chain(references).chain(marks).collect();

    Ok(CleanedDocument {
        title: content.title,
        page_count: u32::try_from(pages.len()).unwrap_or(u32::MAX),
        pages: page_labels(&pages, &labels),
        outline: content.outline,
        chapters,
        blocks,
        removed,
    })
}

fn holds(outer: &BoundingBox, inner: &BoundingBox) -> bool {
    inner.left >= outer.left && inner.right <= outer.right && inner.bottom >= outer.bottom && inner.top <= outer.top
}

fn build_pages(content: &PdfContent, tables: &mut HashMap<u32, Vec<BoundingBox>>, limits: &WorkLimits<'_>) -> AppResult<Vec<Page>> {
    let mut graphics_by_page: HashMap<u32, Vec<&PageGraphic>> = HashMap::new();
    for graphic in &content.graphics {
        graphics_by_page.entry(graphic.pdf_page).or_default().push(graphic);
    }
    let mut runs_by_page: HashMap<u32, Vec<&TextRun>> = HashMap::new();
    for run in &content.runs {
        runs_by_page.entry(run.pdf_page).or_default().push(run);
    }
    content
        .pages
        .iter()
        .map(|info| {
            limits.check()?;
            let runs = runs_by_page.get(&info.index).map_or(&[][..], Vec::as_slice);
            let graphics = graphics_by_page.get(&info.index).map_or(&[][..], Vec::as_slice);
            let (lines, areas) = page_lines(info.index, runs, graphics, tables.entry(info.index).or_default());
            Ok(Page {
                index: info.index,
                width: info.width,
                height: info.height,
                quarter_turns: info.quarter_turns,
                embedded_label: info.label.clone(),
                lines,
                areas,
                slanted: slanted_lines(info.index, runs),
                role: PageRole::Body,
            })
        })
        .collect()
}

/// The page's lines and the areas of its regions. `tables` gets the place of each table.
fn page_lines(page: u32, runs: &[&TextRun], graphics: &[&PageGraphic], tables: &mut Vec<BoundingBox>) -> (Vec<Line>, Vec<BoundingBox>) {
    let upright: Vec<&TextRun> = runs.iter().copied().filter(|run| !run.slanted).collect();
    let (signs, upright) = take_signs(upright, graphics);
    let graphics = &without_specks(graphics);
    let signs = build_lines(page, 0, &signs).into_iter().map(|line| Line { role: LineRole::InsideFigure, ..line });
    let (grids, text) = take_grid_tables(upright, graphics);
    let (points, text) = take_points(&text);
    // The lines of a drawn grid are no rules of a table without lines: between grids of one width they would make one zone.
    let outside_grids: Vec<&PageGraphic> = graphics.iter().copied().filter(|graphic| !grids.iter().any(|grid| holds(&grid.bbox, &graphic.bbox))).collect();
    let pieces = fragments_from_the_top(&text);
    let drawn_tables: Vec<BoundingBox> = grids.iter().map(|grid| grid.bbox).collect();
    let pictures = pictures_among(&outside_grids, &text);
    let drawn = Drawn { tables: &drawn_tables, pictures: &pictures };
    let blocks = blocks_beside_text(&text, &pieces, &drawn);
    let mut lists = term_lists(&text, &pieces, &outside_grids);
    // Some rows of a block can stand beside lines that start a sentence, like terms.
    lists.retain(|list| !list.iter().any(|entry| blocks.iter().any(|block| block.is_wrapped && overlaps(&block.bbox, &entry.area))));
    let own: HashSet<*const TextRun> = lists.iter().flatten().flat_map(|entry| &entry.texts).map(|run| std::ptr::from_ref(*run)).collect();
    let (listed, text): (Vec<&TextRun>, Vec<&TextRun>) = text.into_iter().partition(|run| own.contains(&std::ptr::from_ref(*run)));
    let blocks = if listed.is_empty() { blocks } else { blocks_beside_text(&text, &fragments_from_the_top(&text), &drawn) };
    let (mut open, mut left) = take_open_tables_apart(text.clone(), &outside_grids, &blocks);
    // Numbers beside the rows of a table are a column of it.
    let is_column = points.iter().any(|run| open.iter().any(|table| (table.bbox.bottom..=table.bbox.top).contains(&run.baseline)));
    let points = if is_column {
        (open, left) = take_open_tables_apart(as_drawn(runs, &[text, points]), &outside_grids, &blocks);
        Vec::new()
    } else {
        points
    };
    let mut grids: Vec<_> = grids.into_iter().chain(open).collect();
    let text = take_header_rows(&mut grids, left);
    tables.extend(grids.iter().map(|table| table.bbox));
    let rows: Vec<&TextRun> = grids.iter().flat_map(|table| &table.rows).collect();
    let (beside, text) = split_margin_notes(text, |run| blocks.iter().any(|block| block.has_picture && holds(&block.bbox, &run.bbox)));
    let beside = build_lines(page, 0, &beside).into_iter().map(|line| Line { role: LineRole::MarginNote, ..line });
    let is_row = |line: &Line| rows.iter().any(|row| row.baseline == line.baseline && row.bbox.left == line.left && row.bbox.right == line.right);
    let mut ordered = if listed.is_empty() { text } else { as_drawn(runs, &[text, listed]) };
    for table in &grids {
        ordered = in_drawing_order(runs, ordered, &table.rows);
    }
    let (mut lines, areas) = lay_out(page, &ordered, &outside_grids, &Found { tables, blocks, lists });
    put_points_back(page, &mut lines, &points);
    let lines = lines
        .into_iter()
        .map(|line| Line { is_grid_row: is_row(&line), ..line })
        .flat_map(|line| split_captions(line, starts_caption))
        .chain(beside)
        .chain(signs)
        .collect();
    (lines, areas)
}

/// What the rules for tables and boxes look at on a page full of drawings: they compare a number of them only, and the dots of a map
/// are neither lines nor boxes.
fn without_specks<'a>(graphics: &[&'a PageGraphic]) -> Vec<&'a PageGraphic> {
    let is_line_or_box =
        |graphic: &&&PageGraphic| graphics.len() <= MAX_COMPARED_GRAPHICS || graphic.bbox.width().max(graphic.bbox.height()) >= MIN_LINE_LENGTH;
    graphics.iter().filter(is_line_or_box).copied().collect()
}

/// Tables without lines never run over the edge of a drawn box or of a block beside the text: each of them and the text
/// outside all of them are looked at apart. The runs left keep their drawing order.
fn take_open_tables_apart<'a>(text: Vec<&'a TextRun>, graphics: &[&PageGraphic], blocks: &[BlockBesideText]) -> (Vec<GridTable>, Vec<&'a TextRun>) {
    let mut tables = Vec::new();
    // The lines beside a block are running text, however wide the spaces between their words.
    let is_in_a_block = |run: &TextRun| blocks.iter().any(|block| holds(&block.bbox, &run.bbox));
    let (beside, searched): (Vec<&TextRun>, Vec<&TextRun>) =
        text.iter().partition(|run| blocks.iter().any(|block| block.has_beside(run)) && !is_in_a_block(run));
    let mut left = vec![beside];
    let mut parts = split_by_frames(searched, graphics);
    for block in blocks {
        // Also the text in the shades behind its rows, each a box of its own.
        let inside: Vec<&TextRun> = parts.iter_mut().flat_map(|part| part.extract_if(.., |run| holds(&block.bbox, &run.bbox)).collect::<Vec<_>>()).collect();
        parts.push(as_drawn(&text, &[inside]));
        // Never more parts than texts.
        parts.retain(|part| !part.is_empty());
    }
    for part in parts {
        let (found, rest) = take_open_tables(part, graphics);
        tables.extend(found);
        left.push(rest);
    }
    let text = if tables.is_empty() { text } else { as_drawn(&text, &left) };
    (tables, text)
}

/// The runs of all `parts` in the order the PDF drew them.
fn as_drawn<'a>(runs: &[&'a TextRun], parts: &[Vec<&'a TextRun>]) -> Vec<&'a TextRun> {
    let kept: HashSet<*const TextRun> = parts.iter().flatten().map(|run| std::ptr::from_ref(*run)).collect();
    runs.iter().copied().filter(|run| kept.contains(&std::ptr::from_ref(*run))).collect()
}

/// Puts the rows of a table where the PDF drew their first text.
fn in_drawing_order<'a>(runs: &[&'a TextRun], text: Vec<&'a TextRun>, rows: &'a [TextRun]) -> Vec<&'a TextRun> {
    let is_of = |row: &TextRun, run: &TextRun| run.baseline == row.baseline && run.bbox.left >= row.bbox.left - 1.0 && run.bbox.right <= row.bbox.right + 1.0;
    let start = runs.iter().position(|run| rows.iter().any(|row| is_of(row, run))).unwrap_or(runs.len());
    let drawn_before: HashSet<*const TextRun> = runs[..start].iter().map(|run| std::ptr::from_ref(*run)).collect();
    let before = text.iter().rposition(|kept| drawn_before.contains(&std::ptr::from_ref(*kept))).map_or(0, |last| last + 1);
    let (before, after) = text.split_at(before);
    before.iter().copied().chain(rows).chain(after.iter().copied()).collect()
}

/// A prose line set mostly in inline code (`run tool build and tool check commands.`) takes the size of
/// its prose, so paragraph joining sees one size across the paragraph.
fn prose_sized(line: &Line, kind: LineKind, profile: &Profile) -> Line {
    let mut line = line.clone();
    if kind != LineKind::Code && profile.is_inline_code_style(&line) {
        let prose_sizes = line.pieces.iter().filter(|piece| !piece.superscript && !FontStyle::parse(&piece.font).monospace).map(|piece| piece.size);
        line.size = prose_sizes.reduce(f32::max).unwrap_or(profile.body_size);
    }
    line
}

/// The text column of each region; a region of a line or two (a heading over two columns) takes the page's.
fn region_columns(lines: &[&Line], profile: &Profile) -> HashMap<usize, Column> {
    let page_column = Column::of(lines.iter().copied(), profile);
    let regions: HashSet<usize> = lines.iter().map(|line| line.region).collect();
    let column_of = |region: usize| {
        let body = || lines.iter().copied().filter(move |line| line.region == region && profile.is_body_size(line.size));
        let in_box = || lines.iter().copied().filter(move |line| line.region == region && line.in_box);
        let own = || lines.iter().copied().filter(move |line| line.region == region);
        if body().count() >= MIN_COLUMN_LINES {
            Column::of(body(), profile)
        } else if own().count() >= MIN_COLUMN_LINES && Column::of(own(), profile).width() <= page_column.width() * MAX_NARROW_COLUMN_SHARE {
            // A narrow column of smaller text (the entries of a timeline) starts where its own lines do.
            Column::of(own(), profile)
        } else if in_box().next().is_some() {
            Column::of(in_box(), profile)
        } else {
            page_column
        }
    };
    regions.into_iter().map(|region| (region, column_of(region))).collect()
}

/// Where the text around a line ends. Text boxes beside each other share a region, but each has an edge of its own.
fn right_edge(lines: &[&Line], line: &Line, column: Column) -> f32 {
    let in_region = || lines.iter().filter(|other| other.region == line.region);
    let on_the_right = |other: &&&Line| other.left >= line.right && (other.baseline - line.baseline).abs() <= line.size;
    if lines.len() > MAX_COMPARED_LINES {
        return column.right;
    }
    // A drawn box beside the text is a region of its own; the text beside it runs up to it.
    if let Some(boxed) = lines.iter().filter(|other| other.in_box && !line.in_box).filter(on_the_right).min_by(|one, other| one.left.total_cmp(&other.left)) {
        let box_lines = || lines.iter().filter(|other| other.region == boxed.region).map(|other| other.baseline);
        let (bottom, top) = (box_lines().fold(f32::INFINITY, f32::min) - line.size, box_lines().fold(f32::NEG_INFINITY, f32::max) + line.size);
        let wrapped = in_region().filter(|other| other.right <= boxed.left && (bottom..=top).contains(&other.baseline) && (other.size - line.size).abs() < 0.5);
        return wrapped.map(|other| other.right).fold(line.right, f32::max);
    }
    if !in_region().any(|other| on_the_right(&other)) {
        return column.right;
    }
    let same_box = in_region().filter(|other| other.left < line.right && line.left < other.right && (other.size - line.size).abs() < 0.5);
    same_box.map(|other| other.right).fold(line.right, f32::max)
}

/// The areas of the page's regions. A box whose words all belong to a picture is no place where a picture can stand.
fn areas_of_text(page: &Page) -> Vec<BoundingBox> {
    let read: HashSet<usize> = page.content_lines().map(|line| line.region).collect();
    let mut areas = page.areas.clone();
    for line in page.lines.iter().filter(|line| line.in_box && !read.contains(&line.region)) {
        areas[line.region].top = areas[line.region].bottom;
    }
    areas
}

fn page_content(page: &Page, footnotes: Vec<Footnote>, figures: &[BoundingBox], profile: &Profile, open_session: &mut Option<Line>) -> PageContent {
    let lines: Vec<&Line> = page.content_lines().collect();
    let columns = region_columns(&lines, profile);
    let mut kinds: Vec<LineKind> = lines.iter().map(|line| classify_line(line, profile, columns[&line.region].beside_block(line.beside_block))).collect();
    mark_lettered_items(&lines, &mut kinds);
    mark_numbered_items(&lines, &mut kinds, profile);
    demote_lone_inline_code(&lines, &mut kinds, profile);
    demote_fixed_width_prose(&lines, &mut kinds, profile, &columns);
    demote_continuations(&lines, &mut kinds, profile, &columns);
    mark_listings_by_shape(&lines, &mut kinds);
    *open_session = mark_command_sessions(&lines, &mut kinds, profile, open_session.as_ref());
    mark_wrapped_headings(&lines, &mut kinds, profile);
    mark_table_rows(&lines, &mut kinds);
    let column = Column::of(lines.iter().copied(), profile);
    let column_width = if column.width() >= page.width * MIN_COLUMN_SHARE { column.width() } else { page.width * DEFAULT_COLUMN_SHARE };
    let areas = areas_of_text(page);
    let mut places: Vec<(usize, FigureRegion)> = figures
        .iter()
        .map(|bbox| {
            let region =
                FigureRegion { pdf_page: page.index, bbox: *bbox, quarter_turns: page.quarter_turns, column_share: (bbox.width() / column_width).min(1.0) };
            (place_among(&lines, &areas, bbox), region)
        })
        .collect();
    places.sort_by_key(|(place, _)| *place);
    let right_edges: Vec<f32> = lines.iter().map(|line| right_edge(&lines, line, columns[&line.region])).collect();
    let mut heads: Vec<f32> = page.lines.iter().filter(|line| line.role == LineRole::RunningHeader).map(|line| line.baseline).collect();
    heads.sort_by(f32::total_cmp);
    let mut upper: Option<f32> = None;
    let placed = lines
        .into_iter()
        .zip(kinds)
        .zip(right_edges)
        .map(|((line, kind), right)| {
            let column = Column { right, ..columns[&line.region] }.beside_block(line.beside_block);
            let upper = upper.replace(line.baseline);
            let starts_a_page = upper.is_some_and(|upper| heads.get(heads.partition_point(|head| *head < line.baseline)).is_some_and(|head| *head < upper));
            PlacedLine { starts_a_page, ..PlacedLine::new(prose_sized(line, kind, profile), kind, column) }
        })
        .map(|line| PageItem::Line(Box::new(line)));
    let mut items: Vec<PageItem> = Vec::new();
    let mut waiting = places.into_iter().peekable();
    for (index, line) in placed.enumerate() {
        items.extend(std::iter::from_fn(|| waiting.next_if(|(place, _)| *place <= index)).map(|(_, region)| PageItem::Figure(region)));
        items.push(line);
    }
    items.extend(waiting.map(|(_, region)| PageItem::Figure(region)));
    PageContent { silent: page.role.is_silent(), items, footnotes }
}
