//! `IsolatedPdfReader`: the PDF ports, answered by a worker in its own process. A worker that dies, runs over its
//! time or breaks the format ends the job with `PdfReadFailed`; the app itself is never at risk. A caller that gives up
//! ends its worker at once.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lectrice_domain::{
    AppError, AppResult, Cancellation, Deadline, EncodedImage, ErrorName, FigureRegion, ImageId, OriginalPdf, OutlineItem, PdfContent, PdfFigureSource,
    PdfPage, PdfPageSource, PdfTextSource,
};
use sha2::{Digest, Sha256};

use super::launcher::{WorkerControl, WorkerLauncher, WorkerPipes};
use super::protocol::{FrameError, FrameKind, ImageHead, Job, Region, WorkerError, decode, encode, read_frame_up_to, write_frame, write_frame_from};
use crate::pdf::PdfLimits;
use crate::pdf::image_encoder::encoded_size;
use crate::pdf::pdfium_text_source::{MAX_FIGURES, MAX_OUTLINE_ITEMS};
use crate::sync::Turns;

const SERVICE: &str = "pdfWorker";
/// The worker checks the time limit itself between pages; it is killed a tenth of the limit later (30 s of 5 min).
const GRACE_DIVISOR: u32 = 10;
const WATCH_TICK: Duration = Duration::from_millis(50);
/// The in-process renderer keeps a book's pictures under 300 MB; one more picture may pass that limit.
const MAX_IMAGE_BYTES_TOTAL: usize = 400 * 1024 * 1024;
const MAX_IMAGE_SIDE: u32 = 10_000;
/// Loading a PDF and drawing one page of it, counted from the start of the worker. Someone is looking at an empty page meanwhile.
const MAX_PAGE_DURATION: Duration = Duration::from_secs(20);
/// A page has at most 5 million pixels, and an encoded one is smaller than its pixels.
const MAX_PAGE_IMAGE_BYTES: usize = 16 * 1024 * 1024;
/// How many workers may try to draw the figures of one job, one after the other. A PDF that ends each of them must not go on.
const DRAWING_WORKERS: u32 = 2;
/// The errors a worker may name; anything else it says is treated as nonsense.
const WORKER_ERRORS: [ErrorName; 7] = [
    ErrorName::PdfInvalid,
    ErrorName::PdfEncrypted,
    ErrorName::PdfNoText,
    ErrorName::PdfTooComplex,
    ErrorName::PdfReadFailed,
    ErrorName::PdfReaderMissing,
    ErrorName::PageNotFound,
];

pub struct IsolatedPdfReader {
    launcher: Arc<dyn WorkerLauncher>,
    limits: PdfLimits,
    /// One worker at a time: PDFs take turns, as they do in process.
    turns: Turns,
}

impl IsolatedPdfReader {
    pub fn new(launcher: Arc<dyn WorkerLauncher>, limits: PdfLimits) -> Self {
        Self { launcher, limits, turns: Turns::new() }
    }

    /// Starts a worker, watched until `expiry`, and hands it the job and the PDF.
    fn open(&self, job: &Job, pdf: &mut dyn Read, pdf_bytes: u64, expiry: &Expiry) -> AppResult<Session> {
        let WorkerPipes { mut to_worker, from_worker, control, is_short_of_memory } = self.launcher.start()?;
        let control: Arc<dyn WorkerControl> = Arc::from(control);
        let watchdog = Watchdog::start(control.clone(), expiry.clone());
        let sent = encode(job).and_then(|job| write_frame(&mut to_worker, FrameKind::Job, &job));
        let sent = sent.and_then(|()| write_frame_from(&mut to_worker, FrameKind::Pdf, pdf, pdf_bytes));
        let sent = sent.and_then(|()| to_worker.flush().map_err(FrameError::from));
        drop(to_worker);
        Ok(Session { from_worker, control, watchdog, sent: sent.err(), is_short_of_memory, started: Instant::now() })
    }
}

/// When the watchdog ends a worker.
#[derive(Clone)]
struct Expiry {
    at: Instant,
    deadline: Deadline,
    cancellation: Cancellation,
}

impl Expiry {
    fn is_over(&self) -> bool {
        Instant::now() >= self.at || self.deadline.is_over()
    }
}

struct Session {
    from_worker: Box<dyn Read + Send>,
    control: Arc<dyn WorkerControl>,
    watchdog: Watchdog,
    /// Why the job or the PDF couldn't be sent. The worker may still have answered (a worker that can't load PDFium
    /// answers before it reads the job).
    sent: Option<FrameError>,
    is_short_of_memory: bool,
    started: Instant,
}

impl Session {
    fn next(&mut self, expected: &[FrameKind]) -> Result<(FrameKind, Vec<u8>), FrameError> {
        self.next_up_to(expected, usize::MAX)
    }

    fn next_up_to(&mut self, expected: &[FrameKind], max_bytes: usize) -> Result<(FrameKind, Vec<u8>), FrameError> {
        read_frame_up_to(&mut self.from_worker, expected, max_bytes)
    }

    /// Ends the worker and says how it went, for the log.
    fn end(self) -> Ended {
        let timed_out = self.watchdog.stop();
        let exit = self.control.finish();
        let ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ended { timed_out, exit, sent: self.sent, is_short_of_memory: self.is_short_of_memory, ms }
    }
}

struct Ended {
    timed_out: bool,
    exit: String,
    sent: Option<FrameError>,
    is_short_of_memory: bool,
    ms: u64,
}

impl Ended {
    /// A worker that was ended because nobody waits for its answer is no failure, whatever it managed to say.
    fn check_cancelled(&self, cancellation: &Cancellation) -> AppResult<()> {
        cancellation.check().inspect_err(|_| tracing::info!(service = SERVICE, exit = %self.exit, duration_ms = self.ms, "PDF worker ended: cancelled"))
    }

    /// `PdfReadFailed`, or `NotEnoughMemory` when a worker that got little of it died; with everything the log needs to tell
    /// a crash from a limit.
    fn failure(&self, cause: &FrameError) -> AppError {
        if let Some(FrameError::Source(error)) = &self.sent {
            return AppError::new(ErrorName::StorageFailed).with_detail(format!("reading the PDF for the worker: {error}"));
        }
        let died = !self.timed_out && matches!(cause, FrameError::Closed | FrameError::Truncated | FrameError::Io(_));
        let name = if died && self.is_short_of_memory { ErrorName::NotEnoughMemory } else { ErrorName::PdfReadFailed };
        let sent = self.sent.as_ref().map(|error| format!("; sending: {error}")).unwrap_or_default();
        let detail = format!("worker {}: {cause} ({}{sent})", if self.timed_out { "ran out of time" } else { "failed" }, self.exit);
        tracing::warn!(service = SERVICE, timed_out = self.timed_out, exit = %self.exit, duration_ms = self.ms, cause = %cause, "PDF worker failed");
        AppError::new(name).with_detail(detail)
    }
}

/// Kills the worker once its time is over or its caller has given up.
struct Watchdog {
    stop: mpsc::Sender<()>,
    fired: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watchdog {
    fn start(control: Arc<dyn WorkerControl>, expiry: Expiry) -> Self {
        let (stop, stopped) = mpsc::channel();
        let fired = Arc::new(AtomicBool::new(false));
        let thread = {
            let fired = fired.clone();
            std::thread::spawn(move || {
                loop {
                    match stopped.recv_timeout(WATCH_TICK) {
                        Err(RecvTimeoutError::Timeout) if expiry.cancellation.is_cancelled() => {
                            control.kill();
                            return;
                        }
                        Err(RecvTimeoutError::Timeout) if expiry.is_over() => {
                            fired.store(true, Ordering::SeqCst);
                            control.kill();
                            return;
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        _ => return,
                    }
                }
            })
        };
        Self { stop, fired, thread: Some(thread) }
    }

    /// Whether the worker ran out of its time.
    fn stop(mut self) -> bool {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.fired.load(Ordering::SeqCst)
    }
}

fn worker_error(payload: &[u8]) -> Result<AppError, FrameError> {
    let WorkerError { name, detail } = decode(payload, "error")?;
    let name = ErrorName::from_name(&name).filter(|name| WORKER_ERRORS.contains(name)).ok_or(FrameError::Undecodable("error name"))?;
    Ok(AppError::new(name).with_detail(detail))
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

impl IsolatedPdfReader {
    /// The worker reads within its own limit, but the text is cleaned in the app: past what is free, the system would end the app.
    fn check_room_for_cleaning(&self, content: &PdfContent) -> AppResult<()> {
        let needed = content.cleaning_bytes();
        match self.launcher.room_for_cleaning() {
            Some(room) if needed > room => {
                tracing::warn!(service = SERVICE, runs = content.runs.len(), needed_bytes = needed, room_bytes = room, "too little free memory to clean a PDF");
                Err(AppError::new(ErrorName::NotEnoughMemory).with_detail(format!("cleaning takes up to {needed} bytes, room for {room}")))
            }
            _ => Ok(()),
        }
    }
}

impl PdfTextSource for IsolatedPdfReader {
    fn read_runs(&self, pdf: &[u8], cancellation: &Cancellation) -> AppResult<PdfContent> {
        let _turn = self.turns.wait(cancellation)?;
        let limits = self.limits;
        let count = |limit: usize| u64::try_from(limit).unwrap_or(u64::MAX);
        let job = Job::ReadText {
            max_pages: count(limits.max_pages),
            max_chars: count(limits.max_chars),
            max_page_texts: count(limits.max_page_texts),
            max_texts: count(limits.max_texts),
            max_duration_ms: millis(limits.max_duration),
        };
        let at = Instant::now() + limits.max_duration + limits.max_duration / GRACE_DIVISOR;
        let mut session = self.open(&job, &mut &pdf[..], pdf.len() as u64, &Expiry { at, deadline: Deadline::never(), cancellation: cancellation.clone() })?;
        let answer = session.next(&[FrameKind::Content, FrameKind::Error]);
        let ended = session.end();
        ended.check_cancelled(cancellation)?;
        let answer = answer.and_then(|(kind, payload)| match kind {
            FrameKind::Content => decode::<PdfContent>(&payload, "content").and_then(|content| checked_content(content, &limits)).map(Ok),
            _ => worker_error(&payload).map(Err),
        });
        match answer {
            Ok(Ok(content)) => {
                self.check_room_for_cleaning(&content)?;
                tracing::info!(service = SERVICE, runs = content.runs.len(), pages = content.pages.len(), duration_ms = ended.ms, "PDF read in the worker");
                Ok(content)
            }
            Ok(Err(error)) => Err(error),
            Err(cause) => Err(ended.failure(&cause)),
        }
    }
}

type StoreImage<'a> = &'a mut dyn FnMut(usize, EncodedImage) -> AppResult<()>;

/// How the drawing of one worker ended.
enum Drawing {
    Finished,
    /// Its time was over, also when it said so itself.
    OutOfTime,
    Died(AppError),
}

impl IsolatedPdfReader {
    /// One worker draws the regions at `places`. Fails on what ends the import: an error of `store` or of the PDF itself,
    /// or too little memory, which passes, while the book would stay without its pictures.
    fn draw(
        &self,
        pdf: &[u8],
        regions: &[FigureRegion],
        places: &[usize],
        expiry: &Expiry,
        received: &mut ReceivedImages,
        store: StoreImage<'_>,
    ) -> AppResult<Drawing> {
        let budget = self.limits.max_duration;
        let job = Job::RenderFigures { regions: places.iter().map(|&place| Region::from(&regions[place])).collect(), budget_ms: millis(budget) };
        let mut session = self.open(&job, &mut &pdf[..], pdf.len() as u64, expiry)?;
        let outcome = loop {
            let image = match session.next(&[FrameKind::Image, FrameKind::Done, FrameKind::Error]) {
                Ok((FrameKind::Image, payload)) => payload,
                Ok((FrameKind::Done, _)) => break Ok(Ok(())),
                Ok((_, payload)) => break worker_error(&payload).map(Err),
                Err(cause) => break Err(cause),
            };
            let (place, image) = match received.checked(&image, places) {
                Ok(image) => image,
                Err(cause) => break Err(cause),
            };
            if let Err(error) = store(place, image) {
                session.control.kill();
                break Ok(Err(error));
            }
        };
        let used_its_budget = session.started.elapsed() >= budget;
        let ended = session.end();
        ended.check_cancelled(&expiry.cancellation)?;
        match outcome {
            Ok(Ok(())) if used_its_budget => Ok(Drawing::OutOfTime),
            Ok(Ok(())) => Ok(Drawing::Finished),
            Ok(Err(error)) => Err(error),
            Err(cause) => match ended.failure(&cause) {
                failure if failure.primary() == ErrorName::NotEnoughMemory => Err(failure),
                _ if ended.timed_out => Ok(Drawing::OutOfTime),
                failure => Ok(Drawing::Died(failure)),
            },
        }
    }
}

impl PdfFigureSource for IsolatedPdfReader {
    /// A worker that dies gets one successor, for the figures not drawn yet and within the same time. It starts from the
    /// other end: a figure that ends every worker then only takes the ones beside it along. What neither drew is left to
    /// a later try, because a book without some pictures is still a book. That one begins in the middle: two figures that
    /// end every worker, one at each end, must not hide all between them.
    fn render_figures(
        &self,
        pdf: &[u8],
        regions: &[FigureRegion],
        start: &mut dyn FnMut() -> AppResult<Deadline>,
        cancellation: &Cancellation,
        store: &mut dyn FnMut(usize, EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        let mut left: Vec<usize> = (0..regions.len().min(MAX_FIGURES)).collect();
        if left.is_empty() {
            return Ok(left);
        }
        let _turn = self.turns.wait(cancellation)?;
        let deadline = start()?;
        if deadline.is_over() {
            return Ok(left);
        }
        let started = Instant::now();
        let at = started + self.limits.max_duration + self.limits.max_duration / GRACE_DIVISOR;
        let expiry = Expiry { at, deadline, cancellation: cancellation.clone() };
        let mut received = ReceivedImages::new(regions.len());
        for worker in 1..=DRAWING_WORKERS {
            let drawing = match self.draw(pdf, regions, &left, &expiry, &mut received, store) {
                // The book was read, so only this start failed.
                Err(error) if worker > 1 && matches!(error.primary(), ErrorName::PdfReaderMissing | ErrorName::PdfReadFailed) => Drawing::Died(error),
                drawing => drawing?,
            };
            let asked = left.len();
            left.retain(|&place| !received.has(place));
            tracing::info!(
                service = SERVICE,
                worker,
                asked,
                stored = asked - left.len(),
                duration_ms = millis(started.elapsed()),
                "figures drawn in the worker"
            );
            match drawing {
                Drawing::Finished => return Ok(Vec::new()),
                Drawing::Died(error) if !left.is_empty() && !expiry.is_over() => {
                    tracing::warn!(service = SERVICE, worker, left = left.len(), error = %error, "the worker died while drawing");
                    left.reverse();
                }
                Drawing::Died(_) | Drawing::OutOfTime => break,
            }
        }
        left.sort_unstable();
        let middle = left.len() / 2;
        left.rotate_left(middle);
        Ok(left)
    }
}

impl PdfPageSource for IsolatedPdfReader {
    fn render_page(
        &self,
        open_pdf: &dyn Fn() -> AppResult<OriginalPdf>,
        page_index: u32,
        max_side: u32,
        cancellation: &Cancellation,
    ) -> AppResult<EncodedImage> {
        let asked = Instant::now();
        let _turn = self.turns.wait(cancellation)?;
        let waited_ms = millis(asked.elapsed());
        let mut pdf = open_pdf()?;
        let at = Instant::now() + MAX_PAGE_DURATION.min(self.limits.max_duration);
        let expiry = Expiry { at, deadline: Deadline::never(), cancellation: cancellation.clone() };
        let mut session = self.open(&Job::RenderPage { page_index, max_side }, &mut pdf.reader, pdf.length, &expiry)?;
        let answer = match session.next_up_to(&[FrameKind::Image, FrameKind::Error], MAX_PAGE_IMAGE_BYTES) {
            Ok((FrameKind::Image, payload)) => checked_image(&payload, max_side).and_then(|(_, image)| session.next(&[FrameKind::Done]).map(|_| Ok(image))),
            Ok((_, payload)) => worker_error(&payload).map(Err),
            Err(cause) => Err(cause),
        };
        let ended = session.end();
        ended.check_cancelled(cancellation)?;
        match answer {
            Ok(Ok(image)) => {
                tracing::info!(
                    service = SERVICE,
                    page_index,
                    width = image.width,
                    height = image.height,
                    bytes = image.bytes.len(),
                    waited_ms,
                    duration_ms = ended.ms,
                    "page drawn in the worker"
                );
                Ok(image)
            }
            Ok(Err(error)) => Err(error),
            Err(cause) => Err(ended.failure(&cause)),
        }
    }
}

/// The picture of an `Image` frame and the index it came with. It is named here from its own bytes, and it must be a file of the
/// size that its head says: whoever shows it makes room for that much.
fn checked_image(payload: &[u8], max_side: u32) -> Result<(u32, EncodedImage), FrameError> {
    let (ImageHead { index, format, width, height }, bytes) = ImageHead::split(payload)?;
    let sides_fit = (1..=max_side).contains(&width) && (1..=max_side).contains(&height);
    if !sides_fit || encoded_size(format, bytes) != Some((width, height)) {
        return Err(FrameError::Undecodable("image size"));
    }
    let id = ImageId::from_digest(&Sha256::digest(bytes), format);
    Ok((index, EncodedImage { id, width, height, bytes: bytes.to_vec() }))
}

/// The pages within the limit and numbered from 1, and no text or drawing outside them: the cleaner sorts by these numbers. No
/// more texts than the worker was allowed to read, and labels and bookmarks as short as it cuts them.
fn checked_content(content: PdfContent, limits: &PdfLimits) -> Result<PdfContent, FrameError> {
    let pages = content.pages.len();
    let is_numbered = content.pages.iter().zip(1..).all(|(page, number)| page.index == number);
    let place_of = |number: u32| usize::try_from(number).ok()?.checked_sub(1).filter(|place| *place < pages);
    let is_a_page = |number: u32| place_of(number).is_some();
    let on_pages = content.runs.iter().map(|run| run.pdf_page).chain(content.graphics.iter().map(|graphic| graphic.pdf_page)).all(is_a_page);
    if pages > limits.max_pages || !is_numbered || !on_pages {
        return Err(FrameError::Undecodable("page numbers"));
    }
    let mut texts_on = vec![0_usize; pages];
    content.runs.iter().filter_map(|run| place_of(run.pdf_page)).for_each(|place| texts_on[place] += 1);
    if content.runs.len() > limits.max_texts || texts_on.iter().any(|texts| *texts > limits.max_page_texts) {
        return Err(FrameError::Undecodable("number of texts"));
    }
    let is_cut_to = |text: &str, chars: usize| text.chars().nth(chars).is_none();
    let labels_fit = content.pages.iter().filter_map(|page| page.label.as_deref()).all(|label| is_cut_to(label, PdfPage::MAX_LABEL_CHARS));
    let titles_fit = content.outline.iter().all(|item| is_cut_to(&item.title, OutlineItem::MAX_TITLE_CHARS));
    if !labels_fit || !titles_fit || content.outline.len() > MAX_OUTLINE_ITEMS {
        return Err(FrameError::Undecodable("labels or bookmarks"));
    }
    Ok(content)
}

/// The figures the workers of one job have sent so far: each at most once, and together within the limit.
struct ReceivedImages {
    seen: Vec<bool>,
    bytes: usize,
}

impl ReceivedImages {
    fn new(regions: usize) -> Self {
        Self { seen: vec![false; regions], bytes: 0 }
    }

    fn has(&self, place: usize) -> bool {
        self.seen[place]
    }

    /// The image of an `Image` frame and its place in the book. `places` are the ones the worker was asked for.
    fn checked(&mut self, payload: &[u8], places: &[usize]) -> Result<(usize, EncodedImage), FrameError> {
        let (index, image) = checked_image(payload, MAX_IMAGE_SIDE)?;
        let place = usize::try_from(index).ok().and_then(|index| places.get(index).copied());
        let place = place.filter(|&place| !self.has(place)).ok_or(FrameError::Undecodable("image index"))?;
        self.bytes = self.bytes.saturating_add(image.bytes.len());
        if self.bytes > MAX_IMAGE_BYTES_TOTAL {
            return Err(FrameError::Undecodable("image size"));
        }
        self.seen[place] = true;
        Ok((place, image))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicU32;

    use lectrice_domain::{BoundingBox, GraphicKind, ImageFormat, PageGraphic, TextRun};

    use super::super::protocol::read_frame;
    use super::*;
    use crate::sync::lock;

    fn page(index: u32) -> PdfPage {
        PdfPage { index, width: 612.0, height: 792.0, quarter_turns: 0, label: None }
    }

    fn drawing_on(pdf_page: u32) -> PageGraphic {
        PageGraphic { pdf_page, bbox: BoundingBox { left: 0.0, bottom: 0.0, right: 9.0, top: 9.0 }, kind: GraphicKind::Shape }
    }

    #[test]
    fn content_with_pages_that_cannot_be_is_refused() {
        let content = |pages: &[u32], drawn: &[u32]| PdfContent {
            pages: pages.iter().copied().map(page).collect(),
            graphics: drawn.iter().copied().map(drawing_on).collect(),
            ..PdfContent::default()
        };
        let limits = PdfLimits { max_pages: 2, ..PdfLimits::DEFAULT };
        assert!(checked_content(content(&[1, 2], &[2, 1]), &limits).is_ok());
        for wrong in [content(&[1, 3], &[]), content(&[2, 1], &[]), content(&[1, 2], &[3]), content(&[1], &[0]), content(&[1, 2, 3], &[])] {
            assert!(matches!(checked_content(wrong, &limits), Err(FrameError::Undecodable("page numbers"))));
        }
    }

    /// An `Image` payload with the start of a PNG file of that size.
    fn picture(index: u32, width: u32, height: u32) -> Vec<u8> {
        let mut payload = ImageHead { index, format: ImageFormat::Png, width, height }.to_bytes().to_vec();
        payload.extend_from_slice(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
        payload.extend_from_slice(&width.to_be_bytes());
        payload.extend_from_slice(&height.to_be_bytes());
        payload
    }

    fn text_on(pdf_page: u32) -> TextRun {
        let bbox = BoundingBox { left: 0.0, bottom: 0.0, right: 9.0, top: 9.0 };
        TextRun { pdf_page, text: "Oil".into(), font_name: "Body".into(), font_size: 9.0, bbox, baseline: 0.0, line_end_hyphen: false, slanted: false }
    }

    #[test]
    fn content_with_more_texts_than_a_worker_may_read_is_refused() {
        let content = |texts: &[u32]| PdfContent { pages: vec![page(1), page(2)], runs: texts.iter().copied().map(text_on).collect(), ..PdfContent::default() };
        let limits = PdfLimits { max_page_texts: 2, max_texts: 3, ..PdfLimits::DEFAULT };
        assert!(checked_content(content(&[1, 2, 1]), &limits).is_ok());
        for wrong in [content(&[1, 2, 1, 1]), content(&[1, 1, 2, 2]), content(&[2, 1, 2, 2])] {
            assert!(matches!(checked_content(wrong, &limits), Err(FrameError::Undecodable("number of texts"))));
        }
    }

    #[test]
    fn labels_and_bookmarks_that_a_worker_would_have_cut_are_refused() {
        let content = |label: usize, title: usize, bookmarks: usize| PdfContent {
            pages: vec![PdfPage { label: Some("é".repeat(label)), ..page(1) }],
            outline: vec![OutlineItem { title: "é".repeat(title), level: 1, pdf_page: Some(1) }; bookmarks],
            ..PdfContent::default()
        };
        assert!(checked_content(content(40, 300, 20_000), &PdfLimits::DEFAULT).is_ok());
        for wrong in [content(41, 1, 1), content(1, 301, 1), content(1, 1, 20_001)] {
            assert!(matches!(checked_content(wrong, &PdfLimits::DEFAULT), Err(FrameError::Undecodable("labels or bookmarks"))));
        }
    }

    #[test]
    fn a_figure_is_taken_once_and_only_when_it_was_asked_for() {
        let image = |index| picture(index, 4, 3);
        let mut received = ReceivedImages::new(3);
        let asked = [2, 0];
        assert_eq!(received.checked(&image(1), &asked).unwrap().0, 0);
        assert!(received.checked(&image(1), &asked).is_err());
        assert!(received.checked(&image(2), &asked).is_err());
        assert_eq!(received.checked(&image(0), &asked).unwrap().0, 2);
        assert!(!received.has(1), "no worker was asked for it");
    }

    /// Draws as a worker does, one page after the other, and dies at every page in `deadly` as long as it has `deaths` left.
    struct FragileWorkers {
        deadly: &'static [u32],
        deaths: Arc<AtomicU32>,
        /// The pages each worker was asked for.
        jobs: Arc<Mutex<Vec<Vec<u32>>>>,
    }

    impl FragileWorkers {
        fn new(deadly: &'static [u32], deaths: u32) -> Self {
            Self { deadly, deaths: Arc::new(AtomicU32::new(deaths)), jobs: Arc::default() }
        }
    }

    impl WorkerLauncher for FragileWorkers {
        fn start(&self) -> AppResult<WorkerPipes> {
            let (mut job_in, to_worker) = std::io::pipe().unwrap();
            let (from_worker, mut answers) = std::io::pipe().unwrap();
            let (deadly, deaths, jobs) = (self.deadly, self.deaths.clone(), self.jobs.clone());
            std::thread::spawn(move || {
                let (_, job) = read_frame(&mut job_in, &[FrameKind::Job]).unwrap();
                read_frame(&mut job_in, &[FrameKind::Pdf]).unwrap();
                let Job::RenderFigures { regions, .. } = decode::<Job>(&job, "job").unwrap() else { panic!("not a drawing job") };
                let pages: Vec<u32> = regions.into_iter().map(|region| FigureRegion::from(region).pdf_page).collect();
                lock(&jobs).push(pages.clone());
                for (index, page) in (0..).zip(pages) {
                    if deadly.contains(&page) && deaths.try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1)).is_ok() {
                        return;
                    }
                    write_frame(&mut answers, FrameKind::Image, &picture(index, page, 1)).unwrap();
                }
                write_frame(&mut answers, FrameKind::Done, &[]).unwrap();
            });
            Ok(WorkerPipes { to_worker: Box::new(to_worker), from_worker: Box::new(from_worker), control: Box::new(NoProcess), is_short_of_memory: false })
        }
    }

    struct NoProcess;

    impl WorkerControl for NoProcess {
        fn kill(&self) {}

        fn finish(&self) -> String {
            "no process".into()
        }
    }

    fn region_on(pdf_page: u32) -> FigureRegion {
        FigureRegion { pdf_page, bbox: BoundingBox { left: 0.0, bottom: 0.0, right: 9.0, top: 9.0 }, quarter_turns: 0, column_share: 1.0 }
    }

    /// The pages drawn (each image's width is its page), the places left, and what each worker was asked for.
    fn draw_pages(workers: FragileWorkers, pages: u32) -> (Vec<u32>, Vec<usize>, Vec<Vec<u32>>) {
        let regions: Vec<_> = (1..=pages).map(region_on).collect();
        let jobs = workers.jobs.clone();
        let mut drawn = Vec::new();
        let left = IsolatedPdfReader::new(Arc::new(workers), PdfLimits::DEFAULT)
            .render_figures(b"pdf", &regions, &mut || Ok(Deadline::never()), &Cancellation::default(), &mut |place, image| {
                assert_eq!(regions[place].pdf_page, image.width, "each picture at its own place");
                drawn.push(image.width);
                Ok(())
            })
            .unwrap();
        drawn.sort_unstable();
        let jobs = lock(&jobs).clone();
        (drawn, left, jobs)
    }

    #[test]
    fn a_worker_that_dies_once_costs_no_picture() {
        let (drawn, left, jobs) = draw_pages(FragileWorkers::new(&[3], 1), 5);
        assert_eq!((drawn, left), (vec![1, 2, 3, 4, 5], vec![]));
        assert_eq!(jobs, [vec![1, 2, 3, 4, 5], vec![5, 4, 3]], "only what wasn't drawn yet, from the other end");
    }

    #[test]
    fn a_picture_that_ends_every_worker_costs_itself_and_two_workers() {
        let (drawn, left, jobs) = draw_pages(FragileWorkers::new(&[3], u32::MAX), 5);
        assert_eq!((drawn, left), (vec![1, 2, 4, 5], vec![2]));
        assert_eq!(jobs.len(), 2);
    }

    #[test]
    fn a_pdf_that_always_ends_the_worker_gets_two_and_no_more() {
        let (drawn, left, jobs) = draw_pages(FragileWorkers::new(&[1, 2, 3], u32::MAX), 3);
        assert_eq!((drawn, left, jobs.len()), (vec![], vec![1, 2, 0], 2));
    }

    #[test]
    fn a_later_try_draws_what_two_pictures_that_end_every_worker_hide_between_them() {
        let (drawn, left, _) = draw_pages(FragileWorkers::new(&[3, 8], u32::MAX), 9);
        assert_eq!((drawn, left.as_slice()), (vec![1, 2, 9], &[5, 6, 7, 2, 3, 4][..]));
        // The book's next opening asks for those pictures, in that order.
        let regions: Vec<FigureRegion> = left.iter().map(|&place| region_on(place as u32 + 1)).collect();
        let mut drawn = Vec::new();
        let reader = IsolatedPdfReader::new(Arc::new(FragileWorkers::new(&[3, 8], u32::MAX)), PdfLimits::DEFAULT);
        let mut store = |_, image: EncodedImage| {
            drawn.push(image.width);
            Ok(())
        };
        let left = reader.render_figures(b"pdf", &regions, &mut || Ok(Deadline::never()), &Cancellation::default(), &mut store).unwrap();
        drawn.sort_unstable();
        assert_eq!((drawn, left.len()), (vec![4, 5, 6, 7], 2));
    }

    /// Other PDFs can keep the reader busy for minutes.
    #[test]
    fn the_time_to_draw_starts_when_the_reader_is_free() {
        let reader = IsolatedPdfReader::new(Arc::new(FragileWorkers::new(&[], 0)), PdfLimits::DEFAULT);
        let has_started = AtomicBool::new(false);
        let mut start = || {
            has_started.store(true, Ordering::SeqCst);
            Ok(Deadline::after(Duration::from_secs(60)))
        };
        let another_pdf = reader.turns.wait(&Cancellation::default()).unwrap();
        std::thread::scope(|scope| {
            let drawing = scope.spawn(|| reader.render_figures(b"pdf", &[region_on(1)], &mut start, &Cancellation::default(), &mut |_, _| Ok(())));
            std::thread::sleep(WATCH_TICK * 4);
            assert!(!has_started.load(Ordering::SeqCst));
            drop(another_pdf);
            assert_eq!(drawing.join().unwrap().unwrap(), Vec::<usize>::new());
        });
        assert!(has_started.load(Ordering::SeqCst));
    }

    /// Reads its job and then answers with these frames, whatever was asked.
    #[derive(Clone)]
    struct Answers(Vec<(FrameKind, Vec<u8>)>);

    impl WorkerLauncher for Answers {
        fn start(&self) -> AppResult<WorkerPipes> {
            let (mut job_in, to_worker) = std::io::pipe().unwrap();
            let (from_worker, mut answers) = std::io::pipe().unwrap();
            let frames = self.0.clone();
            std::thread::spawn(move || {
                read_frame(&mut job_in, &[FrameKind::Job]).unwrap();
                if read_frame(&mut job_in, &[FrameKind::Pdf]).is_ok() {
                    // A reader that has seen enough closes its end.
                    let _ = frames.iter().try_for_each(|(kind, payload)| write_frame(&mut answers, *kind, payload));
                }
            });
            Ok(WorkerPipes { to_worker: Box::new(to_worker), from_worker: Box::new(from_worker), control: Box::new(NoProcess), is_short_of_memory: false })
        }
    }

    fn pdf_of(length: u64) -> AppResult<OriginalPdf> {
        Ok(OriginalPdf { reader: Box::new(b"pdf".as_slice()), length })
    }

    fn page_from(frames: Vec<(FrameKind, Vec<u8>)>) -> AppResult<EncodedImage> {
        let reader = IsolatedPdfReader::new(Arc::new(Answers(frames)), PdfLimits::DEFAULT);
        reader.render_page(&|| pdf_of(3), 7, 100, &Cancellation::default())
    }

    #[test]
    fn a_page_is_one_picture_and_the_end() {
        let image = page_from(vec![(FrameKind::Image, picture(0, 80, 100)), (FrameKind::Done, Vec::new())]).unwrap();
        assert_eq!((image.width, image.height, image.id.format()), (80, 100, ImageFormat::Png));
    }

    #[test]
    fn a_page_picture_that_breaks_the_rules_is_refused() {
        let done = (FrameKind::Done, Vec::new());
        let lying = |width: u32| {
            let mut payload = picture(0, 80, 100);
            payload[ImageHead::BYTES + 16..ImageHead::BYTES + 20].copy_from_slice(&width.to_be_bytes());
            payload
        };
        let not_a_picture = [picture(0, 80, 100)[..ImageHead::BYTES].to_vec(), b"<svg onload=x>".to_vec()].concat();
        let too_many_bytes = [picture(0, 80, 100), vec![0; MAX_PAGE_IMAGE_BYTES]].concat();
        for (what, frames) in [
            ("larger than asked for", vec![(FrameKind::Image, picture(0, 80, 101)), done.clone()]),
            ("no size", vec![(FrameKind::Image, picture(0, 0, 100)), done.clone()]),
            ("a file of another size than it says", vec![(FrameKind::Image, lying(60_000)), done.clone()]),
            ("not a picture", vec![(FrameKind::Image, not_a_picture), done.clone()]),
            ("too many bytes", vec![(FrameKind::Image, too_many_bytes), done.clone()]),
            ("two pictures", vec![(FrameKind::Image, picture(0, 80, 100)), (FrameKind::Image, picture(1, 80, 100)), done.clone()]),
            ("no end", vec![(FrameKind::Image, picture(0, 80, 100))]),
            ("no picture", vec![done]),
            ("a frame of another job", vec![(FrameKind::Content, vec![0; 9])]),
            ("an error of its own making", vec![(FrameKind::Error, encode(&WorkerError { name: "StorageFull".into(), detail: String::new() }).unwrap())]),
            ("nothing", vec![]),
        ] {
            assert_eq!(page_from(frames).err().map(|error| error.primary()), Some(ErrorName::PdfReadFailed), "{what}");
        }
    }

    #[test]
    fn a_pdf_that_ends_early_on_the_disk_is_no_fault_of_the_pdf() {
        let reader = IsolatedPdfReader::new(Arc::new(Answers(Vec::new())), PdfLimits::DEFAULT);
        let error = reader.render_page(&|| pdf_of(10), 1, 100, &Cancellation::default()).err().unwrap();
        assert_eq!(error.primary(), ErrorName::StorageFailed);
    }

    /// What happens while an import holds the reader: a page waits with nothing open, can be given up, and else has its turn after.
    #[test]
    fn a_page_waits_for_the_pdf_being_read_and_opens_nothing_meanwhile() {
        let frames = vec![(FrameKind::Image, picture(0, 80, 100)), (FrameKind::Done, Vec::new())];
        let reader = IsolatedPdfReader::new(Arc::new(Answers(frames)), PdfLimits::DEFAULT);
        let opened = AtomicU32::new(0);
        let open = || {
            opened.fetch_add(1, Ordering::SeqCst);
            pdf_of(3)
        };
        let open: &(dyn Fn() -> AppResult<OriginalPdf> + Sync) = &open;
        let given_up = Cancellation::default();
        std::thread::scope(|scope| {
            let import = reader.turns.wait(&Cancellation::default()).unwrap();
            let leaves = scope.spawn(|| reader.render_page(open, 1, 100, &given_up).err().map(|error| error.primary()));
            let stays = scope.spawn(|| reader.render_page(open, 2, 100, &Cancellation::default()).is_ok());
            std::thread::sleep(WATCH_TICK * 2);
            assert!(!leaves.is_finished() && !stays.is_finished());
            given_up.cancel();
            assert_eq!(leaves.join().unwrap(), Some(ErrorName::RequestCancelled));
            assert_eq!(opened.load(Ordering::SeqCst), 0);
            drop(import);
            assert!(stays.join().unwrap());
        });
        assert_eq!(opened.load(Ordering::SeqCst), 1);
    }
}
