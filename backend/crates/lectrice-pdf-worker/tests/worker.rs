//! The worker program through the app's adapter: the same answers as reading in process, and every way a worker can
//! fail ends as a named error while the test process (the app) goes on.

#[path = "../../lectrice-infra/tests/pdf_writer/mod.rs"]
mod pdf_writer;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use lectrice_domain::{
    AppResult, BoundingBox, Cancellation, Deadline, EncodedImage, ErrorName, FigureRegion, FreeMemory, MemoryProbe, OriginalPdf, PdfFigureSource,
    PdfPageSource, PdfTextSource,
};
use lectrice_infra::pdf::worker::{WorkerBudget, WorkerLauncher, WorkerPipes, WorkerProgram};
use lectrice_infra::{IsolatedPdfReader, PdfLimits, PdfiumTextSource};
use pdf_writer::{PdfWriter, assemble, prose};

const WORKER: &str = env!("CARGO_BIN_EXE_lectrice-pdf-worker");
const BYTES_PER_MB: u64 = 1024 * 1024;
/// Long enough for a busy machine, far under the time limit of the tests' jobs.
const SOON: Duration = Duration::from_secs(10);
const TEST_LIMITS: PdfLimits = PdfLimits { max_duration: Duration::from_secs(20), ..PdfLimits::DEFAULT };

fn pdfium_library() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/lib/libpdfium.so")
}

/// PDFium binds once per process; the tests share this one.
fn in_process() -> &'static PdfiumTextSource {
    static SOURCE: OnceLock<PdfiumTextSource> = OnceLock::new();
    SOURCE.get_or_init(|| PdfiumTextSource::new(&pdfium_library()).expect("libpdfium loads"))
}

/// Says how much memory is free; `None`: unknown, so every worker gets its whole budget.
struct Free(Option<FreeMemory>);

impl MemoryProbe for Free {
    fn free_memory(&self) -> Option<FreeMemory> {
        self.0
    }
}

fn worker_program(budget: WorkerBudget, free: Option<FreeMemory>) -> WorkerProgram {
    WorkerProgram::new(Path::new(WORKER), &pdfium_library(), budget, Arc::new(Free(free)))
}

fn worker_reader(budget: WorkerBudget) -> IsolatedPdfReader {
    IsolatedPdfReader::new(Arc::new(worker_program(budget, None)), TEST_LIMITS)
}

/// A stand-in worker: a shell line with the job's pipes on stdin and stdout.
struct Script(&'static str);

impl WorkerLauncher for Script {
    fn start(&self) -> AppResult<WorkerPipes> {
        let child = Command::new("sh").arg("-c").arg(self.0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        WorkerPipes::from_child(child)
    }
}

fn script_reader(script: &'static str, limits: PdfLimits) -> IsolatedPdfReader {
    IsolatedPdfReader::new(Arc::new(Script(script)), limits)
}

/// Two pages of invented text, the second with a picture.
fn book() -> Vec<u8> {
    let mut pdf = PdfWriter::default();
    let image = pdf.image(40, 30, 90);
    pdf.page(|page| {
        page.lines(72.0, 720.0, 11.0, &prose(1, 30, 80));
    });
    pdf.page(|page| {
        page.lines(72.0, 720.0, 11.0, &prose(2, 10, 80)).image(image, 150.0, 300.0, 300.0, 200.0);
    });
    pdf.finish()
}

fn picture_region() -> FigureRegion {
    FigureRegion { pdf_page: 2, bbox: BoundingBox { left: 150.0, bottom: 300.0, right: 450.0, top: 500.0 }, quarter_turns: 0, column_share: 1.0 }
}

/// One page and very many small objects: PDFium takes the memory for each of them on its own.
fn many_small_objects() -> Vec<u8> {
    const TAGS: usize = 60_000;
    const FIRST_TAG: usize = 8;
    let kids: String = (0..TAGS).map(|tag| format!("{} 0 R ", FIRST_TAG + tag)).collect();
    let content = "BT /F1 12 Tf 72 720 Td (Folding a paper boat takes one sheet and two minutes of patience.) Tj ET";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 6 0 R >>".to_string(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 5 0 R /Resources << /Font << /F1 3 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /StructTreeRoot /K 7 0 R >>".to_string(),
        format!("<< /Type /StructElem /S /Document /P 6 0 R /K [{kids}] >>"),
    ];
    objects.extend((0..TAGS).map(|tag| format!("<< /Type /StructElem /S /Span /P 7 0 R /Pg 4 0 R /K {tag} /T (s{tag}) >>")));
    assemble(&objects)
}

fn budget_of(memory_mb: u64) -> WorkerBudget {
    WorkerBudget { memory_bytes: memory_mb * BYTES_PER_MB, ..WorkerBudget::DESKTOP }
}

fn draw(reader: &dyn PdfFigureSource, pdf: &[u8], regions: &[FigureRegion], deadline: &Deadline) -> AppResult<Vec<(usize, EncodedImage)>> {
    let mut images = Vec::new();
    reader.render_figures(pdf, regions, &mut || Ok(*deadline), &Cancellation::default(), &mut |index, image| {
        images.push((index, image));
        Ok(())
    })?;
    images.sort_by_key(|(index, _)| *index);
    Ok(images)
}

const FIT: u32 = 1440;

fn draw_page(reader: &IsolatedPdfReader, pdf: &[u8], page_index: u32, max_side: u32) -> AppResult<EncodedImage> {
    draw_page_until(reader, pdf, page_index, max_side, &Cancellation::default())
}

fn draw_page_until(reader: &IsolatedPdfReader, pdf: &[u8], page_index: u32, max_side: u32, cancellation: &Cancellation) -> AppResult<EncodedImage> {
    let open = || Ok(OriginalPdf { reader: Box::new(std::io::Cursor::new(pdf.to_vec())), length: pdf.len() as u64 });
    reader.render_page(&open, page_index, max_side, cancellation)
}

/// The middle of what is drawn on a page, as shares of its width and height from the top left.
fn middle_of_the_ink(image: &EncodedImage) -> (f32, f32) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(&image.bytes)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    let ink: Vec<(usize, usize)> = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel[0] < 128)
        .map(|(index, _)| (index % image.width as usize, index / image.width as usize))
        .collect();
    let mean = |sum: usize, side: u32| sum as f32 / ink.len() as f32 / side as f32;
    (mean(ink.iter().map(|(x, _)| x).sum(), image.width), mean(ink.iter().map(|(_, y)| y).sum(), image.height))
}

#[test]
fn a_page_is_drawn_whole_and_right_side_up_however_it_is_stored() {
    let reader = worker_reader(WorkerBudget::DESKTOP);
    let mut pdf = PdfWriter::default();
    for rotate in [0, 90, 180, 270] {
        pdf.page(|page| {
            page.lines(72.0, 720.0, 11.0, &prose(1, 4, 30)).stored_turned(rotate);
        });
    }
    let pdf = pdf.finish();
    for page_index in 1..=4 {
        let image = draw_page(&reader, &pdf, page_index, FIT).unwrap();
        assert_eq!((image.width, image.height), (1113, 1440), "page {page_index}");
        let (x, y) = middle_of_the_ink(&image);
        assert!((0.1..0.4).contains(&x) && (0.05..0.2).contains(&y), "page {page_index}: the text is at the top left, not at {x}, {y}");
    }
    let zoomed = draw_page(&reader, &pdf, 1, 2400).unwrap();
    assert_eq!((zoomed.width, zoomed.height), (1855, 2400));
}

#[test]
fn a_page_outside_the_pdf_has_a_name() {
    let reader = worker_reader(WorkerBudget::DESKTOP);
    for page_index in [0, 3, i32::MAX as u32 + 1, u32::MAX] {
        assert_eq!(draw_page(&reader, &book(), page_index, FIT).err().unwrap().primary(), ErrorName::PageNotFound, "page {page_index}");
    }
    assert!(draw_page(&reader, &book(), 2, FIT).is_ok());
}

/// One page with these entries in its dictionary and trailer.
fn page_with(page_entries: &str, trailer_entries: &str) -> Vec<u8> {
    let content = "BT /F1 12 Tf 72 720 Td (Folding a paper boat takes two minutes.) Tj ET";
    let pdf = assemble(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R {page_entries} /Contents 5 0 R /Resources << /Font << /F1 3 0 R >> >> >>"),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ]);
    String::from_utf8(pdf).unwrap().replace("/Root 1 0 R", &format!("/Root 1 0 R {trailer_entries}")).into_bytes()
}

#[test]
fn a_page_box_can_ask_for_no_more_than_the_limits() {
    let reader = worker_reader(WorkerBudget::DESKTOP);
    for size in ["14400 14400", "1000000000 1000000000", "1000000 1", "0.01 0.01", "0 0", "-5 -5"] {
        let started = Instant::now();
        let drawn = draw_page(&reader, &page_with(&format!("/MediaBox [0 0 {size}]"), ""), 1, 2400);
        let sides = drawn.map(|image| (image.width, image.height)).map_err(|error| error.primary());
        let is_within = sides.map_or_else(|name| name == ErrorName::PdfReadFailed, |(width, height)| width.max(height) <= 2400 && width * height <= 5_010_000);
        assert!(is_within && started.elapsed() < SOON, "{size}: {sides:?} after {:?}", started.elapsed());
    }
}

#[test]
fn a_page_of_a_locked_or_damaged_pdf_ends_as_a_named_error() {
    let reader = worker_reader(WorkerBudget::DESKTOP);
    let key = "5a".repeat(32);
    let locked = format!("/Encrypt << /Filter /Standard /V 1 /R 2 /P -4 /O <{key}> /U <{key}> >> /ID [<00> <00>]");
    let error_of = |pdf: &[u8]| draw_page(&reader, pdf, 1, FIT).err().map(|error| error.primary());
    assert_eq!(error_of(&page_with("/MediaBox [0 0 612 792]", &locked)), Some(ErrorName::PdfEncrypted));
    assert_eq!(error_of(b"not a pdf"), Some(ErrorName::PdfInvalid));
    assert_eq!(error_of(&book()[..200]), Some(ErrorName::PdfInvalid));
    assert_eq!(error_of(b""), Some(ErrorName::PdfInvalid));
}

#[test]
fn a_page_whose_worker_dies_or_never_answers_ends_as_a_clean_error() {
    let short = PdfLimits { max_duration: Duration::from_secs(1), ..PdfLimits::DEFAULT };
    for script in ["kill -9 $$", "cat > /dev/null; kill -9 $$", "cat > /dev/null; sleep 600"] {
        let started = Instant::now();
        let error = draw_page(&script_reader(script, short), &book(), 1, FIT).err().unwrap();
        assert_eq!(error.primary(), ErrorName::PdfReadFailed, "{script}: {error}");
        assert!(started.elapsed() < SOON, "{script}: {:?}", started.elapsed());
    }
}

/// As for figures: whatever call of PDFium gets no memory, the worker ends at once, and the next page is drawn.
#[test]
fn a_page_that_takes_too_much_memory_ends_its_worker_at_once() {
    let pdf = many_small_objects();
    let mut failed = 0;
    for memory_mb in (8..100).step_by(8) {
        let started = Instant::now();
        let drawn = draw_page(&worker_reader(budget_of(memory_mb)), &pdf, 1, FIT);
        assert!(started.elapsed() < SOON, "at {memory_mb} MB: {:?}", started.elapsed());
        failed += usize::from(drawn.is_err());
    }
    assert!(failed >= 2, "only {failed} limits were met");
    assert!(draw_page(&worker_reader(WorkerBudget::DESKTOP), &pdf, 1, FIT).is_ok());
}

#[test]
fn the_worker_reads_and_draws_exactly_what_the_app_would() {
    let pdf = book();
    let reader = worker_reader(WorkerBudget::DESKTOP);
    assert_eq!(reader.read_runs(&pdf, &Cancellation::default()).unwrap(), in_process().read_runs(&pdf, &Cancellation::default()).unwrap());
    let regions = [picture_region(), picture_region()];
    let drawn = draw(&reader, &pdf, &regions, &Deadline::never()).unwrap();
    assert_eq!(drawn.len(), 2);
    assert!(drawn == draw(in_process(), &pdf, &regions, &Deadline::never()).unwrap(), "the pictures differ");
}

#[test]
fn the_errors_of_a_pdf_come_back_by_name() {
    let reader = worker_reader(WorkerBudget::DESKTOP);
    assert_eq!(reader.read_runs(b"not a pdf", &Cancellation::default()).unwrap_err().primary(), ErrorName::PdfInvalid);
    let mut blank = PdfWriter::default();
    blank.page(|_| {});
    assert_eq!(reader.read_runs(&blank.finish(), &Cancellation::default()).unwrap_err().primary(), ErrorName::PdfNoText);
}

#[test]
fn a_worker_over_its_memory_ends_as_a_clean_error_and_the_next_one_works() {
    let pdf = book();
    let starved = worker_reader(WorkerBudget { memory_bytes: 1024 * 1024, cpu: Duration::from_secs(60) });
    let error = starved.read_runs(&pdf, &Cancellation::default()).unwrap_err();
    assert!(matches!(error.primary(), ErrorName::PdfReadFailed | ErrorName::PdfReaderMissing), "{error}");
    assert!(worker_reader(WorkerBudget::DESKTOP).read_runs(&pdf, &Cancellation::default()).is_ok());
}

/// Where the memory ends decides which call of PDFium fails, so the limits go through the whole way it takes. Each worker
/// ends at once: one that waits for itself would only end at the time limit.
#[test]
fn a_worker_that_runs_out_of_memory_anywhere_ends_at_once() {
    let pdf = many_small_objects();
    assert!(worker_reader(WorkerBudget::DESKTOP).read_runs(&pdf, &Cancellation::default()).is_ok());
    let mut failed = 0;
    for memory_mb in (24..160).step_by(4) {
        let started = Instant::now();
        let outcome = worker_reader(budget_of(memory_mb)).read_runs(&pdf, &Cancellation::default());
        assert!(started.elapsed() < SOON, "at {memory_mb} MB: {:?}, {:?}", started.elapsed(), outcome.map(|content| content.pages.len()));
        failed += usize::from(outcome.is_err_and(|error| error.primary() == ErrorName::PdfReadFailed));
    }
    assert!(failed >= 10, "only {failed} limits were met");
}

#[test]
fn a_worker_that_runs_out_of_memory_while_drawing_ends_at_once() {
    let pdf = many_small_objects();
    let mut cut_short = 0;
    for memory_mb in (24..160).step_by(4) {
        let started = Instant::now();
        let region = FigureRegion { pdf_page: 1, ..picture_region() };
        let drawn = draw(&worker_reader(budget_of(memory_mb)), &pdf, &[region], &Deadline::never()).unwrap();
        assert!(started.elapsed() < SOON, "at {memory_mb} MB: {:?}", started.elapsed());
        cut_short += usize::from(drawn.is_empty());
    }
    assert!(cut_short >= 10, "only {cut_short} limits were met");
}

/// The same failure is the computer's when it had little memory to give.
#[test]
fn a_worker_that_dies_with_little_free_memory_says_so() {
    let free = |mb: u64| Some(FreeMemory { ram_bytes: mb * BYTES_PER_MB, with_swap_bytes: mb * BYTES_PER_MB });
    let reader = |free| IsolatedPdfReader::new(Arc::new(worker_program(WorkerBudget::DESKTOP, free)), TEST_LIMITS);
    assert!(reader(free(256)).read_runs(&book(), &Cancellation::default()).is_ok(), "a short PDF needs little");
    assert_eq!(reader(free(100)).read_runs(&book(), &Cancellation::default()).unwrap_err().primary(), ErrorName::NotEnoughMemory);

    struct DiesShort;
    impl WorkerLauncher for DiesShort {
        fn start(&self) -> AppResult<WorkerPipes> {
            Ok(WorkerPipes { is_short_of_memory: true, ..Script("cat > /dev/null; kill -9 $$").start()? })
        }
    }
    let dies = IsolatedPdfReader::new(Arc::new(DiesShort), TEST_LIMITS);
    assert_eq!(dies.read_runs(&book(), &Cancellation::default()).unwrap_err().primary(), ErrorName::NotEnoughMemory);
    let not_drawn = draw(&dies, &book(), &[picture_region()], &Deadline::never()).err().unwrap();
    assert_eq!(not_drawn.primary(), ErrorName::NotEnoughMemory, "a book doesn't lose its pictures to a busy computer");
}

/// The worker reads within its own limit, but the app has to clean what it read: other programs can have taken the memory meanwhile.
#[test]
fn text_that_the_app_has_no_room_to_clean_is_refused_before_the_system_ends_the_app() {
    /// Plenty when the worker starts, and `then` after it.
    struct Shrinking {
        then: u64,
        is_later: AtomicBool,
    }
    impl MemoryProbe for Shrinking {
        fn free_memory(&self) -> Option<FreeMemory> {
            let bytes = if self.is_later.swap(true, Ordering::SeqCst) { self.then } else { 8192 * BYTES_PER_MB };
            Some(FreeMemory { ram_bytes: bytes, with_swap_bytes: bytes })
        }
    }
    let read = |then: u64| {
        let memory = Arc::new(Shrinking { then, is_later: AtomicBool::new(false) });
        let launcher = WorkerProgram::new(Path::new(WORKER), &pdfium_library(), WorkerBudget::DESKTOP, memory);
        IsolatedPdfReader::new(Arc::new(launcher), TEST_LIMITS).read_runs(&book(), &Cancellation::default())
    };
    let needed = read(BYTES_PER_MB).unwrap().cleaning_bytes();
    assert_eq!(read(needed).unwrap_err().primary(), ErrorName::NotEnoughMemory, "half of what is free is for others");
    assert!(read(needed * 2).is_ok());
}

/// The worker's own arguments, for a worker started by hand from `parent`.
fn worker_arguments(parent: u32) -> Vec<String> {
    let library = pdfium_library().display().to_string();
    let parent = parent.to_string();
    ["--pdfium", &library, "--memory-mb", "256", "--cpu-seconds", "60", "--parent-pid", &parent].map(String::from).to_vec()
}

#[cfg(target_os = "linux")]
#[test]
fn a_worker_leaves_no_core_file() {
    use std::os::unix::fs::MetadataExt;

    let mut worker = Command::new(WORKER).args(worker_arguments(std::process::id())).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
    let folder = PathBuf::from(format!("/proc/{}", worker.id()));
    // The system owns the files of a process that can't be dumped; before that they are the user's.
    let started = Instant::now();
    while std::fs::metadata(folder.join("status")).unwrap().uid() != 0 && started.elapsed() < SOON {
        std::thread::sleep(Duration::from_millis(10));
    }
    let owner = std::fs::metadata(folder.join("status")).unwrap().uid();
    let limits = std::fs::read_to_string(folder.join("limits"));
    worker.kill().unwrap();
    worker.wait().unwrap();
    assert_eq!(owner, 0, "the worker can be dumped");
    // The limits of such a process may be the system's to read, too.
    if let Ok(limits) = limits {
        let core = limits.lines().find(|line| line.starts_with("Max core file size")).unwrap();
        assert_eq!(core.split_whitespace().collect::<Vec<_>>()[4..6], ["0", "0"], "{core}");
    }
}

/// A pipe the app had open and passed on by accident would stay open as long as the worker does.
#[test]
fn a_worker_closes_what_it_inherited() {
    let mut worker = Command::new("sh")
        .args(["-c", r#"exec 7>&2 2>/dev/null; exec "$0" "$@""#, WORKER])
        .args(worker_arguments(std::process::id()))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut passed_on = worker.stderr.take().unwrap();
    let (closed, is_closed) = mpsc::channel();
    std::thread::spawn(move || closed.send(passed_on.read_to_end(&mut Vec::new()).is_ok()));
    let outcome = is_closed.recv_timeout(SOON);
    // It still waits for its job: only its own act can have closed the pipe.
    let is_waiting = worker.try_wait().unwrap().is_none();
    worker.kill().unwrap();
    worker.wait().unwrap();
    assert!(is_waiting && outcome == Ok(true), "{outcome:?}, waiting: {is_waiting}");
}

#[test]
fn a_worker_whose_app_is_gone_doesnt_start() {
    const NOT_CONFINED: i32 = 3;
    let someone_else = 1;
    let status = Command::new(WORKER).args(worker_arguments(someone_else)).stdin(Stdio::piped()).stderr(Stdio::null()).status().unwrap();
    assert_eq!(status.code(), Some(NOT_CONFINED));
}

#[test]
fn a_worker_that_never_answers_is_killed_at_the_time_limit() {
    let limits = PdfLimits { max_duration: Duration::from_secs(1), ..PdfLimits::DEFAULT };
    let reader = script_reader("cat > /dev/null; sleep 600", limits);
    let started = Instant::now();
    let error = reader.read_runs(&book(), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfReadFailed);
    assert!(error.detail().unwrap().contains("ran out of time"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
}

#[test]
fn drawing_stops_at_the_deadline_without_an_error() {
    let reader = script_reader("cat > /dev/null; sleep 600", TEST_LIMITS);
    let started = Instant::now();
    let deadline = Deadline::after(Duration::from_millis(500));
    let left =
        reader.render_figures(&book(), &[picture_region()], &mut || Ok(deadline), &Cancellation::default(), &mut |_, _| panic!("nothing is drawn")).unwrap();
    assert_eq!(left, [0], "left to a later try");
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
}

/// A stand-in worker that never answers, and the ids of the processes it started.
#[derive(Default)]
struct Silent(Mutex<Vec<u32>>);

impl WorkerLauncher for Silent {
    fn start(&self) -> AppResult<WorkerPipes> {
        let child = Command::new("sleep").arg("600").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        self.0.lock().unwrap().push(child.id());
        WorkerPipes::from_child(child)
    }
}

impl Silent {
    fn wait_for_a_worker(&self) {
        let started = Instant::now();
        while self.0.lock().unwrap().is_empty() && started.elapsed() < SOON {
            std::thread::yield_now();
        }
    }
}

/// The worker is ended at once, also one that hasn't taken the PDF yet, and a caller that waits for its turn never starts one.
#[test]
fn a_cancelled_job_ends_its_worker_and_one_that_waits_starts_none() {
    let more_than_a_pipe_holds = vec![0; 1024 * 1024];
    type Work = fn(&IsolatedPdfReader, &[u8], &Cancellation) -> AppResult<()>;
    let read: Work = |reader, pdf, cancellation| reader.read_runs(pdf, cancellation).map(drop);
    let draw: Work = |reader, pdf, cancellation| {
        reader.render_figures(pdf, &[picture_region()], &mut || Ok(Deadline::never()), cancellation, &mut |_, _| panic!("nothing is drawn")).map(drop)
    };
    let page: Work = |reader, pdf, cancellation| draw_page_until(reader, pdf, 1, FIT, cancellation).map(drop);
    for (work, pdf) in [read, draw, page].into_iter().flat_map(|work| [(work, &b"short"[..]), (work, &more_than_a_pipe_holds)]) {
        let workers = Arc::new(Silent::default());
        let reader = IsolatedPdfReader::new(workers.clone(), TEST_LIMITS);
        let (first, second) = (Cancellation::default(), Cancellation::default());
        std::thread::scope(|scope| {
            let running = scope.spawn(|| work(&reader, pdf, &first));
            workers.wait_for_a_worker();
            let waiting = scope.spawn(|| work(&reader, pdf, &second));
            let started = Instant::now();
            second.cancel();
            assert_eq!(waiting.join().unwrap().unwrap_err().primary(), ErrorName::RequestCancelled);
            assert!(!running.is_finished());
            first.cancel();
            assert_eq!(running.join().unwrap().unwrap_err().primary(), ErrorName::RequestCancelled);
            assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        });
        let started = workers.0.lock().unwrap().clone();
        assert_eq!(started.len(), 1);
        assert!(!Path::new("/proc").join(started[0].to_string()).exists(), "the process is gone");
    }
}

#[test]
fn a_worker_killed_or_cut_off_mid_answer_ends_as_a_clean_error() {
    for script in [
        "kill -9 $$",
        "cat > /dev/null; kill -9 $$",
        // Half a frame header.
        r"cat > /dev/null; printf '\002\003\000'",
        // A content frame that claims more than the cap.
        r"cat > /dev/null; printf '\002\003\377\377\377\377'",
        // A frame of a kind that never comes from a worker.
        r"cat > /dev/null; printf '\002\001\000\000\000\000'",
    ] {
        let error = script_reader(script, TEST_LIMITS).read_runs(&book(), &Cancellation::default()).unwrap_err();
        assert_eq!(error.primary(), ErrorName::PdfReadFailed, "{script}: {error}");
    }
}

#[test]
fn workers_that_all_die_while_drawing_leave_the_figures_to_a_later_try() {
    let reader = script_reader("cat > /dev/null; kill -9 $$", TEST_LIMITS);
    let left = reader
        .render_figures(&book(), &[picture_region()], &mut || Ok(Deadline::never()), &Cancellation::default(), &mut |_, _| panic!("nothing is drawn"))
        .unwrap();
    assert_eq!(left, [0]);
}

/// Killed from outside while it drew, as a tester did: the next worker draws the picture.
#[test]
fn a_figure_whose_worker_was_killed_is_drawn_by_the_next() {
    struct FirstOneDies(AtomicBool);
    impl WorkerLauncher for FirstOneDies {
        fn start(&self) -> AppResult<WorkerPipes> {
            if self.0.swap(false, Ordering::SeqCst) {
                Script("cat > /dev/null; kill -9 $$").start()
            } else {
                worker_program(WorkerBudget::DESKTOP, None).start()
            }
        }
    }
    let reader = IsolatedPdfReader::new(Arc::new(FirstOneDies(AtomicBool::new(true))), TEST_LIMITS);
    assert_eq!(draw(&reader, &book(), &[picture_region()], &Deadline::never()).unwrap().len(), 1);
}

#[test]
fn a_missing_worker_program_or_pdfium_is_named() {
    let unknown = || Arc::new(Free(None));
    let missing = WorkerProgram::new(Path::new("/nonexistent/lectrice-pdf-worker"), &pdfium_library(), WorkerBudget::DESKTOP, unknown());
    let error = IsolatedPdfReader::new(Arc::new(missing), TEST_LIMITS).read_runs(&book(), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfReaderMissing);
    let no_pdfium = WorkerProgram::new(Path::new(WORKER), Path::new("/nonexistent/libpdfium.so"), WorkerBudget::DESKTOP, unknown());
    let error = IsolatedPdfReader::new(Arc::new(no_pdfium), TEST_LIMITS).read_runs(&book(), &Cancellation::default()).unwrap_err();
    assert_eq!(error.primary(), ErrorName::PdfReaderMissing);
}

/// Files built to exhaust PDFium (kept out of git) through the worker only: each ends as an answer or a named error
/// within the time limit, and this process, standing in for the app, stays small.
/// `LECTRICE_HOSTILE_PDFS=<a.pdf>:<b.pdf> cargo test --release -p lectrice-pdf-worker -- --ignored --nocapture`.
#[test]
#[ignore = "reads local files named in LECTRICE_HOSTILE_PDFS"]
fn hostile_files_end_cleanly_and_the_app_stays_small() {
    const APP_PEAK_LIMIT_KB: u64 = 1024 * 1024;
    let reader = IsolatedPdfReader::new(Arc::new(worker_program(WorkerBudget::DESKTOP, None)), PdfLimits::DEFAULT);
    let list = std::env::var_os("LECTRICE_HOSTILE_PDFS").unwrap_or_default();
    for path in std::env::split_paths(&list).filter(|path| !path.as_os_str().is_empty()) {
        let pdf = std::fs::read(&path).unwrap();
        let started = Instant::now();
        let outcome = reader.read_runs(&pdf, &Cancellation::default()).map(|content| format!("read, {} runs", content.runs.len()));
        let outcome = outcome.unwrap_or_else(|error| format!("{} ({})", error.primary(), error.detail().unwrap_or_default()));
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        println!("{name}: {} kB, {:.1} s, {outcome}; app peak {} MB", pdf.len() / 1024, started.elapsed().as_secs_f32(), peak_kb() / 1024);
        assert!(started.elapsed() < PdfLimits::DEFAULT.max_duration * 2, "{name}");
        let started = Instant::now();
        let page = draw_page(&reader, &pdf, 1, FIT).map(|image| format!("{} x {}", image.width, image.height));
        println!("{name}: page 1 after {:.1} s: {}", started.elapsed().as_secs_f32(), page.unwrap_or_else(|error| error.to_string()));
        assert!(started.elapsed() < SOON * 3, "{name}");
    }
    assert!(peak_kb() < APP_PEAK_LIMIT_KB, "the app grew to {} MB", peak_kb() / 1024);
}

fn peak_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status.lines().find_map(|line| line.strip_prefix("VmHWM:")).and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok()).unwrap()
}

/// The real books through the worker and in process: the same content and the same pictures, byte for byte.
/// `LECTRICE_WORKER_PDFS=<a.pdf>:<b.pdf> cargo test --release -p lectrice-pdf-worker -- --ignored --nocapture`.
#[test]
#[ignore = "reads local books named in LECTRICE_WORKER_PDFS"]
fn real_books_read_the_same_through_the_worker() {
    let reader = worker_reader(WorkerBudget::DESKTOP);
    let list = std::env::var_os("LECTRICE_WORKER_PDFS").unwrap_or_default();
    for path in std::env::split_paths(&list).filter(|path| !path.as_os_str().is_empty()) {
        let pdf = std::fs::read(&path).unwrap();
        let started = Instant::now();
        let content = reader.read_runs(&pdf, &Cancellation::default()).unwrap();
        let worker_ms = started.elapsed().as_millis();
        let started = Instant::now();
        let expected = in_process().read_runs(&pdf, &Cancellation::default()).unwrap();
        let in_process_ms = started.elapsed().as_millis();
        assert!(content == expected, "{}: the content differs", path.display());
        let regions = lectrice_domain::cleaning::clean_content(&content).blocks.iter().filter_map(|block| block.figure).collect::<Vec<_>>();
        let drawn = draw(&reader, &pdf, &regions, &Deadline::never()).unwrap();
        let expected = draw(in_process(), &pdf, &regions, &Deadline::never()).unwrap();
        assert!(drawn == expected, "{}: the pictures differ", path.display());
        println!("{}: {} runs, {} pictures; read {worker_ms} ms in the worker, {in_process_ms} ms in process", path.display(), content.runs.len(), drawn.len());
    }
}
