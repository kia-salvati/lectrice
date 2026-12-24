use std::collections::HashSet;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lectrice_domain::{
    AppError, AppResult, BoundingBox, Cancellation, Deadline, EncodedImage, ErrorName, FigureRegion, OutlineItem, PdfContent, PdfFigureSource,
    PdfPage as PageInfo, PdfTextSource, TextRun,
};
use pdfium_render::prelude::*;

use crate::sync::{Turns, lock};

use super::blank_text::reveal_blank_text;
use super::cell_borders::CellBorders;
use super::double_letters::keep_double_letters;
use super::figure_renderer::{DrawnFigure, draw_figure, draw_page};
use super::graphics::read_graphics;
use super::page_frame::{PageFrame, QuarterTurns};
use super::run_builder::{CharInfo, RunBuilder, SlantedPlace, strip_subset_prefix};
use super::unicode_maps;
use super::unnamed_fonts::UnnamedFonts;

const TOP_OUTLINE_LEVEL: u8 = 1;
/// Limits what a huge or broken bookmark tree can cost.
pub(super) const MAX_OUTLINE_ITEMS: usize = 20_000;
/// Deeper bookmarks are dropped; the cleaner caps heading levels at 4 anyway.
const MAX_OUTLINE_DEPTH: u8 = 16;

/// The clock is looked at once per this many characters within a page.
const CHARS_PER_DEADLINE_CHECK: usize = 4096;
/// A page's characters are all in memory at once, at several hundred bytes each. A dense page has under ten thousand.
const MAX_PAGE_CHARS: usize = 200_000;

/// Real letters are wider than this share of the font size.
const MAX_BLANK_LETTER_WIDTH: f32 = 0.12;

/// What reading one PDF may cost. A PDF is untrusted input, and the file-size limit alone
/// doesn't bound the work: a small file can declare a huge page tree or pages with millions of characters. Past a
/// limit the import fails with `PdfTooComplex` instead of holding a thread or the memory.
///
/// The time budget is checked between pages and every few thousand characters; one call into PDFium that never
/// returns can't be interrupted from here (that needs a separate process).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfLimits {
    pub max_pages: usize,
    /// Characters read from all pages together; what the import keeps in memory grows with it.
    pub max_chars: usize,
    /// Texts (pieces in one type on one line) on a page, and on all pages together. The cleaning compares those of a page with
    /// each other, and keeps many times the size of each in memory, also of a text of one letter.
    pub max_page_texts: usize,
    pub max_texts: usize,
    pub max_duration: Duration,
}

impl PdfLimits {
    /// Far above a real book, with time for a slow phone: a dense one of 1 000 pages has 2 to 3 million characters in 49 000
    /// texts, and its fullest page 242 texts.
    pub const DEFAULT: Self = Self {
        max_pages: 20_000,
        max_chars: 20_000_000,
        max_page_texts: PdfContent::MAX_PAGE_TEXTS,
        max_texts: PdfContent::MAX_TEXTS,
        max_duration: Duration::from_secs(300),
    };
}

impl Default for PdfLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The limits and what one read has used of them so far.
struct Budget<'a> {
    limits: &'a PdfLimits,
    cancellation: &'a Cancellation,
    started: Instant,
    chars: usize,
    texts: usize,
}

impl<'a> Budget<'a> {
    fn new(limits: &'a PdfLimits, cancellation: &'a Cancellation) -> Self {
        Self { limits, cancellation, started: Instant::now(), chars: 0, texts: 0 }
    }

    fn check_pages(&self, pages: usize) -> AppResult<()> {
        if pages > self.limits.max_pages {
            return Err(too_complex(format!("{pages} pages, limit {}", self.limits.max_pages)));
        }
        Ok(())
    }

    fn add_chars(&mut self, chars: usize) -> AppResult<()> {
        self.chars = self.chars.saturating_add(chars);
        if self.chars > self.limits.max_chars {
            return Err(too_complex(format!("more than {} characters", self.limits.max_chars)));
        }
        Ok(())
    }

    fn add_page_texts(&mut self, page: u32, texts: usize) -> AppResult<()> {
        if texts > self.limits.max_page_texts {
            return Err(too_complex(format!("page {page} has {texts} texts, limit {}", self.limits.max_page_texts)));
        }
        self.texts = self.texts.saturating_add(texts);
        if self.texts > self.limits.max_texts {
            return Err(too_complex(format!("more than {} texts", self.limits.max_texts)));
        }
        Ok(())
    }

    /// Whether the read may go on.
    fn check_time(&self) -> AppResult<()> {
        self.cancellation.check()?;
        if self.started.elapsed() > self.limits.max_duration {
            return Err(too_complex(format!("reading took longer than {} s", self.limits.max_duration.as_secs())));
        }
        Ok(())
    }
}

fn too_complex(detail: String) -> AppError {
    AppError::new(ErrorName::PdfTooComplex).with_detail(detail)
}

/// PDFium is made for one thread, and keeps fonts and caches for the whole process. pdfium-render's own lock leaves many of
/// its calls out (drawing a page among them), so the PDFs of a process take turns here, each for a whole read or a whole
/// round of drawing.
static PDFIUM_TURNS: Turns = Turns::new();

/// Reads text runs, page labels and the outline with PDFium (pdfium-render).
pub struct PdfiumTextSource {
    pdfium: Pdfium,
    limits: PdfLimits,
}

impl PdfiumTextSource {
    /// Binds the pdfium library at `library_path`. A bare file name (`libpdfium.so`, no directory) lets the system
    /// linker search for it, e.g. in an Android app's native library directory. Fails with `Internal` when the library
    /// can't be loaded.
    pub fn new(library_path: &Path) -> AppResult<Self> {
        let bindings = Pdfium::bind_to_library(library_path).map_err(|error| {
            AppError::new(ErrorName::Internal).with_detail(format!("cannot load pdfium from {}", library_path.display())).with_source(error)
        })?;
        Ok(Self { pdfium: Pdfium::new(bindings), limits: PdfLimits::DEFAULT })
    }

    /// Other limits than [`PdfLimits::DEFAULT`] for every read.
    pub fn with_limits(mut self, limits: PdfLimits) -> Self {
        self.limits = limits;
        self
    }

    /// [`PdfTextSource::read_runs`] within `limits` instead of this source's own.
    pub fn read_runs_within(&self, pdf: &[u8], limits: &PdfLimits, cancellation: &Cancellation) -> AppResult<PdfContent> {
        let _turn = PDFIUM_TURNS.wait(cancellation)?;
        let mut budget = Budget::new(limits, cancellation);
        let document = self.pdfium.load_pdf_from_byte_slice(pdf, None).map_err(load_error)?;
        budget.check_pages(usize::try_from(document.pages().len()).unwrap_or(usize::MAX))?;
        let completed = self.with_complete_fonts(&document, &budget)?;
        let mut pages = Vec::new();
        let mut runs = Vec::new();
        let mut graphics = Vec::new();
        let mut unnamed_fonts = UnnamedFonts::default();
        for (zero_based, mut page) in completed.document.as_ref().unwrap_or(&document).pages().iter().enumerate() {
            budget.check_time()?;
            let index = page_number(zero_based);
            let label = if completed.lost_labels {
                i32::try_from(zero_based).ok().and_then(|zero_based| document.pages().get(zero_based).ok()).as_ref().and_then(page_label)
            } else {
                page_label(&page)
            };
            keep_double_letters(&page);
            let chars = read_chars(&mut page, index, completed.has_blank_letters, &mut budget)?;
            let frame = PageFrame::new(visible_box(&page), reading_turns(&page, &chars));
            let page_graphics = read_graphics(&page, index, &frame, graphics.len(), &|| budget.check_time())?;
            let page_runs = build_runs(index, chars, &frame, &CellBorders::of(&page_graphics), &mut unnamed_fonts);
            budget.add_page_texts(index, page_runs.len())?;
            runs.extend(page_runs);
            graphics.extend(page_graphics);
            let (width, height) = frame.size();
            pages.push(PageInfo { index, width, height, quarter_turns: frame.turns().count(), label });
        }
        let unknown_glyphs: usize = runs.iter().map(|run| run.text.matches(char::REPLACEMENT_CHARACTER).count()).sum();
        if unknown_glyphs > 0 {
            tracing::warn!(unknown_glyphs, "some glyphs of the PDF can't be identified and are shown as a mark");
        }
        let has_letters = runs.iter().any(|run| run.text.contains(char::is_alphanumeric));
        if runs.is_empty() || (unknown_glyphs > 0 && !has_letters) {
            return Err(AppError::new(ErrorName::PdfNoText).with_detail(format!("no readable text on {} pages, {unknown_glyphs} unknown glyphs", pages.len())));
        }
        unnamed_fonts.name_fixed_width(&mut runs);
        let outline = read_outline(&document);
        let title = document.metadata().get(PdfDocumentMetadataTagType::Title).map(|tag| tag.value().trim().to_string()).filter(|title| !title.is_empty());
        Ok(PdfContent { title, pages, runs, graphics, outline })
    }
}

/// What the text is read from instead of the PDF itself.
#[derive(Default)]
struct CompletedPdf<'a> {
    document: Option<PdfDocument<'a>>,
    /// The copy of an encrypted PDF has its pages, but not their labels.
    lost_labels: bool,
    has_blank_letters: bool,
}

impl PdfiumTextSource {
    /// A copy of the PDF whose fonts say which letters all their glyphs are, when some don't, and without tags. A copy that
    /// can't be made or read leaves the PDF as it is.
    fn with_complete_fonts(&self, document: &PdfDocument<'_>, budget: &Budget<'_>) -> AppResult<CompletedPdf<'_>> {
        let is_encrypted = !matches!(document.permissions().security_handler_revision(), Ok(PdfSecurityHandlerRevision::Unprotected));
        let saved = if is_encrypted { self.save_decrypted(document) } else { document.save_to_bytes().ok() };
        let Some(saved) = saved else { return Ok(CompletedPdf::default()) };
        let Some(reading) = unicode_maps::complete(saved, &|| budget.check_time())? else { return Ok(CompletedPdf::default()) };
        let completed = reading.pdf.and_then(|pdf| self.pdfium.load_pdf_from_byte_vec(pdf, None).ok());
        let completed = completed.filter(|completed| completed.pages().len() == document.pages().len());
        if completed.is_some() {
            tracing::info!(fonts = reading.repaired_fonts, untagged = reading.untagged, "reading a completed copy of the PDF");
        }
        Ok(CompletedPdf { lost_labels: is_encrypted && completed.is_some(), document: completed, has_blank_letters: reading.has_blank_letters })
    }

    /// PDFium keeps the encryption when it saves, so the pages are copied into a new PDF first.
    fn save_decrypted(&self, document: &PdfDocument<'_>) -> Option<Vec<u8>> {
        let mut copy = self.pdfium.create_new_pdf().ok()?;
        copy.pages_mut().append(document).ok()?;
        copy.save_to_bytes().ok()
    }
}

/// What the images of one book may cost. Figures past a limit are left out, and the book still opens.
pub(super) const MAX_FIGURES: usize = 3_000;
const MAX_IMAGE_BYTES: usize = 300 * 1024 * 1024;
/// Figures encoded at once. Each takes up to 15 MB, so with the one being drawn this is at most 75 MB.
const MAX_ENCODERS: usize = 4;

impl PdfFigureSource for PdfiumTextSource {
    fn render_figures(
        &self,
        pdf: &[u8],
        regions: &[FigureRegion],
        start: &mut dyn FnMut() -> AppResult<Deadline>,
        cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        if regions.is_empty() {
            return Ok(Vec::new());
        }
        let _turn = PDFIUM_TURNS.wait(cancellation)?;
        let deadline = start()?;
        let original = self.pdfium.load_pdf_from_byte_slice(pdf, None).map_err(load_error)?;
        // Saving unpacks every object of the PDF in memory, so only a tagged PDF is saved.
        let saved = if original.catalog().is_tagged() { original.save_to_bytes().ok() } else { None };
        let untagged = saved.and_then(unicode_maps::untagged).and_then(|copy| self.pdfium.load_pdf_from_byte_vec(copy, None).ok());
        let document = untagged.as_ref().filter(|copy| copy.pages().len() == original.pages().len()).unwrap_or(&original);
        let workers = std::thread::available_parallelism().map_or(1, NonZeroUsize::get).clamp(1, MAX_ENCODERS);
        let (to_encode, drawn) = mpsc::sync_channel::<(usize, DrawnFigure)>(0);
        let drawn = Arc::new(Mutex::new(drawn));
        let (done, encoded) = mpsc::channel();
        // Not `std::thread::scope`: it catches what the drawing below it throws, and the PDF worker counts on nothing doing
        // that (`lectrice-pdf-worker`'s `job_thread`).
        let encoders: Vec<_> = (0..workers).map(|_| spawn_encoder(drawn.clone(), done.clone())).collect();
        // Only the encoders hold these now, so either side ends when the other does.
        drop((drawn, done));
        let mut bytes = 0;
        let mut keep = |(index, image): (usize, AppResult<EncodedImage>)| {
            let image = image?;
            bytes += image.bytes.len();
            store(index, image)?;
            Ok::<_, AppError>(bytes)
        };
        let mut room = true;
        let mut left = Vec::new();
        for (index, region) in regions.iter().enumerate().take(MAX_FIGURES) {
            cancellation.check()?;
            if !room {
                break;
            }
            if deadline.is_over() {
                left.extend(index..regions.len().min(MAX_FIGURES));
                break;
            }
            let Some(page) = region.pdf_page.checked_sub(1).and_then(|page| i32::try_from(page).ok()).and_then(|page| document.pages().get(page).ok()) else {
                continue;
            };
            // Waits until an encoder is free: besides this one, only the figures being encoded are in memory.
            if let Some(figure) = draw_figure(&page, visible_box(&page), own_turns(&page), region)
                && to_encode.send((index, figure)).is_err()
            {
                break;
            }
            for finished in encoded.try_iter() {
                room = keep(finished)? < MAX_IMAGE_BYTES;
            }
        }
        drop(to_encode);
        encoded.iter().try_for_each(|finished| keep(finished).map(drop))?;
        let failed = encoders.into_iter().filter_map(|encoder| encoder.join().err()).count();
        if failed == 0 { Ok(left) } else { Err(AppError::new(ErrorName::Internal).with_detail(format!("{failed} image encoders failed"))) }
    }
}

impl PdfiumTextSource {
    /// Page `page_index` (from 1) as a picture. For the PDF worker alone, which answers the app's `PdfPageSource` with it.
    pub(super) fn render_page(&self, pdf: &[u8], page_index: u32, max_side: u32) -> AppResult<EncodedImage> {
        let _turn = PDFIUM_TURNS.wait(&Cancellation::default())?;
        let document = self.pdfium.load_pdf_from_byte_slice(pdf, None).map_err(load_error)?;
        let zero_based = page_index.checked_sub(1).and_then(|index| i32::try_from(index).ok()).filter(|index| *index < document.pages().len());
        let zero_based = zero_based
            .ok_or_else(|| AppError::new(ErrorName::PageNotFound).with_detail(format!("page {page_index} of a PDF with {}", document.pages().len())))?;
        let undrawable = || AppError::new(ErrorName::PdfReadFailed).with_detail(format!("page {page_index} can't be drawn"));
        let page = document.pages().get(zero_based).map_err(|_| undrawable())?;
        draw_page(&page, visible_box(&page), own_turns(&page), max_side).ok_or_else(undrawable)?.encode()
    }
}

/// Encodes the figures that come in until no more can come, or no one takes them any more.
fn spawn_encoder(drawn: Arc<Mutex<mpsc::Receiver<(usize, DrawnFigure)>>>, done: mpsc::Sender<(usize, AppResult<EncodedImage>)>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        loop {
            // Taken out first: the lock must not be held while encoding.
            let next = lock(&drawn).recv();
            let Ok((index, figure)) = next else { break };
            if done.send((index, figure.encode())).is_err() {
                break;
            }
        }
    })
}

impl PdfTextSource for PdfiumTextSource {
    fn read_runs(&self, pdf: &[u8], cancellation: &Cancellation) -> AppResult<PdfContent> {
        self.read_runs_within(pdf, &self.limits, cancellation)
    }
}

fn load_error(error: PdfiumError) -> AppError {
    let name = match error {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError | PdfiumInternalError::SecurityError) => ErrorName::PdfEncrypted,
        _ => ErrorName::PdfInvalid,
    };
    AppError::new(name).with_detail("pdfium could not open the document").with_source(error)
}

fn page_label(page: &PdfPage<'_>) -> Option<String> {
    page.label().map(|label| start_of(label, PageInfo::MAX_LABEL_CHARS)).filter(|label| !label.is_empty()).map(String::from)
}

/// The text without the spaces around it, and at most `max_chars` of it.
fn start_of(text: &str, max_chars: usize) -> &str {
    let text = text.trim();
    text.char_indices().nth(max_chars).map_or(text, |(end, _)| text[..end].trim_end())
}

fn page_number(zero_based: usize) -> u32 {
    u32::try_from(zero_based + 1).unwrap_or(u32::MAX)
}

/// One char as PDFium reports it, in PDF user space.
struct RawChar {
    info: CharInfo,
    origin: (f32, f32),
    /// Where the char's line runs to.
    direction: (f32, f32),
}

/// The page's chars in PDFium order. With `has_blank_letters`, chars drawn blank are included if there are letters among them.
fn read_chars(page: &mut PdfPage<'_>, index: u32, has_blank_letters: bool, budget: &mut Budget<'_>) -> AppResult<Vec<RawChar>> {
    let chars = visible_chars(page, index, budget)?;
    if !has_blank_letters || !reveal_blank_text(page) {
        return Ok(chars);
    }
    let revealed = visible_chars(page, index, budget)?;
    Ok(if letter_count(&revealed) > letter_count(&chars) { widen_blank_letters(revealed) } else { chars })
}

/// A blank letter's box is only as wide as the outline it got. It really reaches to the next char, so no word gap follows it.
fn widen_blank_letters(mut chars: Vec<RawChar>) -> Vec<RawChar> {
    for index in 1..chars.len() {
        let (before, rest) = chars.split_at_mut(index);
        let (Some(letter), Some(next)) = (before.last_mut(), rest.first()) else { continue };
        let size = letter.info.font_size;
        let gap = next.info.bounds.left - letter.info.bounds.right;
        let is_blank = letter.info.bounds.width() < size * MAX_BLANK_LETTER_WIDTH;
        if is_blank && is_letter(letter) && is_letter(next) && letter.origin.1 == next.origin.1 && (0.0..size).contains(&gap) {
            letter.info.bounds.right = next.info.bounds.left;
        }
    }
    chars
}

fn letter_count(chars: &[RawChar]) -> usize {
    chars.iter().filter(|character| is_letter(character)).count()
}

fn is_letter(character: &RawChar) -> bool {
    char::from_u32(character.info.unicode).is_some_and(char::is_alphanumeric)
}

fn visible_chars(page: &PdfPage<'_>, index: u32, budget: &mut Budget<'_>) -> AppResult<Vec<RawChar>> {
    let text =
        page.text().map_err(|error| AppError::new(ErrorName::PdfInvalid).with_detail(format!("cannot read the text of page {index}")).with_source(error))?;
    let chars = text.chars();
    if chars.len() > MAX_PAGE_CHARS {
        return Err(too_complex(format!("page {index} has {} characters, limit {MAX_PAGE_CHARS}", chars.len())));
    }
    budget.add_chars(chars.len())?;
    let mut raw_chars = Vec::with_capacity(chars.len());
    for (position, character) in chars.iter().enumerate() {
        if position % CHARS_PER_DEADLINE_CHECK == 0 {
            budget.check_time()?;
        }
        raw_chars.extend(raw_char(&character));
    }
    Ok(raw_chars)
}

/// The runs of the chars, placed on the page turned upright.
fn build_runs(index: u32, chars: Vec<RawChar>, frame: &PageFrame, borders: &CellBorders, unnamed_fonts: &mut UnnamedFonts) -> Vec<TextRun> {
    let mut builder = RunBuilder::new(index, borders);
    for character in chars {
        let placed = place_char(character, frame);
        unnamed_fonts.measure(&placed);
        builder.push(placed);
    }
    builder.finish()
}

/// The crop box; a page without a usable one is taken from the origin.
fn visible_box(page: &PdfPage<'_>) -> BoundingBox {
    let sideways = own_turns(page).count() % 2 == 1;
    let (width, height) = (page.width().value, page.height().value);
    let (width, height) = if sideways { (height, width) } else { (width, height) };
    page.boundaries()
        .bounding()
        .map(|boundary| bounding_box(&boundary.bounds))
        .ok()
        .filter(|visible| visible.width() > 0.0 && visible.height() > 0.0)
        .unwrap_or(BoundingBox { left: 0.0, bottom: 0.0, right: width, top: height })
}

/// The turn the PDF asks for (`/Rotate`).
fn own_turns(page: &PdfPage<'_>) -> QuarterTurns {
    QuarterTurns::new(match page.rotation() {
        Ok(PdfPageRenderRotation::Degrees90) => 1,
        Ok(PdfPageRenderRotation::Degrees180) => 2,
        Ok(PdfPageRenderRotation::Degrees270) => 3,
        _ => 0,
    })
}

/// The turn most of the page's text needs to be read; the page's own when it has no text.
fn reading_turns(page: &PdfPage<'_>, chars: &[RawChar]) -> QuarterTurns {
    let mut votes = [0_usize; 4];
    for character in chars.iter().filter(|character| !character.info.generated) {
        if let Some(turns) = QuarterTurns::for_direction(character.direction.0, character.direction.1) {
            votes[usize::from(turns.count())] += 1;
        }
    }
    let own = own_turns(page);
    (0..4_u8).map(QuarterTurns::new).max_by_key(|turns| (votes[usize::from(turns.count())], *turns == own)).unwrap_or(own)
}

fn raw_char(character: &PdfPageTextChar<'_>) -> Option<RawChar> {
    let bounds = bounding_box(&character.loose_bounds().or_else(|_| character.tight_bounds()).ok()?);
    let matrix = character.matrix().ok();
    let size = character.unscaled_font_size().value;
    // Type of a negative size is drawn half a turn around: some programs write that, and turn it back with the text matrix.
    let half_turn = if size < 0.0 { -1.0 } else { 1.0 };
    let direction = matrix.as_ref().map_or((half_turn, 0.0), |matrix| (matrix.a() * half_turn, matrix.b() * half_turn));
    Some(RawChar {
        info: CharInfo {
            unicode: character.unicode_value(),
            generated: character.is_generated().unwrap_or(false),
            hyphen: character.is_hyphen().unwrap_or(false),
            font_name: strip_subset_prefix(&character.font_name()).to_string(),
            font_size: size.abs() * matrix.as_ref().map_or(1.0, line_height_scale),
            bounds,
            baseline: bounds.bottom,
            slanted: None,
        },
        origin: character.origin().map_or((bounds.left, bounds.bottom), |(x, y)| (x.value, y.value)),
        direction,
    })
}

/// How much the text matrix stretches a glyph across its line, whichever way the line runs.
fn line_height_scale(matrix: &PdfMatrix) -> f32 {
    let advance = matrix.a().hypot(matrix.b());
    if advance > 0.0 { (matrix.a() * matrix.d() - matrix.b() * matrix.c()).abs() / advance } else { matrix.d().abs() }
}

fn place_char(character: RawChar, frame: &PageFrame) -> CharInfo {
    let RawChar { info, origin, direction } = character;
    let (x, y) = frame.point(origin.0, origin.1);
    let (tip_x, tip_y) = frame.point(origin.0 + direction.0, origin.1 + direction.1);
    let (along_x, along_y) = (tip_x - x, tip_y - y);
    let length = along_x.hypot(along_y);
    let upright = QuarterTurns::for_direction(along_x, along_y) == Some(QuarterTurns::default());
    let slanted = (length > 0.0 && !upright && !info.generated).then(|| {
        let (cosine, sine) = (along_x / length, along_y / length);
        SlantedPlace { left: x * cosine + y * sine, baseline: y * cosine - x * sine }
    });
    CharInfo { bounds: frame.rect(info.bounds), baseline: y, slanted, ..info }
}

fn bounding_box(rect: &PdfRect) -> BoundingBox {
    BoundingBox { left: rect.left().value, bottom: rect.bottom().value, right: rect.right().value, top: rect.top().value }
}

/// Walks the bookmark tree depth first without recursion, so a deep or cyclic tree in a broken PDF
/// can't overflow the stack. Bookmarks already seen are skipped (cycles), children below
/// `MAX_OUTLINE_DEPTH` are dropped, and at most `MAX_OUTLINE_ITEMS` are kept.
fn read_outline(document: &PdfDocument<'_>) -> Vec<OutlineItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut pending: Vec<(PdfBookmark<'_>, u8)> = document.bookmarks().root().map(|root| (root, TOP_OUTLINE_LEVEL)).into_iter().collect();
    while let Some((bookmark, level)) = pending.pop() {
        if items.len() >= MAX_OUTLINE_ITEMS {
            break;
        }
        if !seen.insert(bookmark.clone()) {
            continue;
        }
        items.push(outline_item(&bookmark, level));
        if let Some(sibling) = bookmark.next_sibling() {
            pending.push((sibling, level));
        }
        if level < MAX_OUTLINE_DEPTH
            && let Some(child) = bookmark.first_child()
        {
            pending.push((child, level + 1));
        }
    }
    items
}

fn outline_item(bookmark: &PdfBookmark<'_>, level: u8) -> OutlineItem {
    let title = bookmark.title().map(|title| start_of(&title, OutlineItem::MAX_TITLE_CHARS).to_string()).unwrap_or_default();
    let pdf_page =
        bookmark.destination().and_then(|destination| destination.page_index().ok()).and_then(|zero_based| usize::try_from(zero_based).ok()).map(page_number);
    OutlineItem { title, level, pdf_page }
}
