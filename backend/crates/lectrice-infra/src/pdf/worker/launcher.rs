//! Starting a worker. The adapter only needs two pipes and a way to end the process; how the process is made is the
//! platform's part: a helper program here ([`WorkerProgram`]), an Android service in the phone's composition root.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lectrice_domain::{AppError, AppResult, ErrorName, FreeMemory, MemoryProbe};

use crate::sync::lock;

/// A running worker: the pipe to it, the pipe from it, and its control.
pub struct WorkerPipes {
    pub to_worker: Box<dyn Write + Send>,
    pub from_worker: Box<dyn Read + Send>,
    pub control: Box<dyn WorkerControl>,
    /// It got less memory than a long book needs, because the computer has little left: when it fails, that is why.
    pub is_short_of_memory: bool,
}

pub trait WorkerControl: Send + Sync {
    /// Ends the worker now, wherever it is. Safe to call more than once and after it ended by itself.
    fn kill(&self);
    /// Waits a moment for the worker to end by itself, then kills it. Returns how it ended, for the log.
    fn finish(&self) -> String;
}

pub trait WorkerLauncher: Send + Sync {
    /// A fresh worker for one job. `PdfReaderMissing` when it can't be started at all, `NotEnoughMemory` when the
    /// computer has no room for one.
    fn start(&self) -> AppResult<WorkerPipes>;
    /// What the app itself may take now to clean the text a worker read; `None` when the system can't tell.
    fn room_for_cleaning(&self) -> Option<u64> {
        None
    }
}

/// What a worker may use, enforced by the system inside the worker before it reads the job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerBudget {
    /// Memory beyond what the worker had when it started.
    pub memory_bytes: u64,
    /// Processor time of the whole worker, a backstop for the app's own wall-clock kill.
    pub cpu: Duration,
}

impl WorkerBudget {
    /// The desktop and the server at most: far above what a real book needs.
    pub const DESKTOP: Self = Self { memory_bytes: 4 * 1024 * BYTES_PER_MB, cpu: Duration::from_secs(600) };
    /// A phone with 6 to 8 GB of memory shares it with the app and the voice.
    pub const PHONE: Self = Self { memory_bytes: 1536 * BYTES_PER_MB, cpu: Duration::from_secs(600) };

    /// This budget on a computer with so much `free` memory: at most half of what is left, so that the worker meets its own
    /// limit before the system has to kill something. The other half is for the app, which takes the text in, for other
    /// programs, and for a second Lectrice that starts a worker at the same moment. Swap counts only up to what a long
    /// book needs. `None` when there is no room for even a short PDF.
    fn within(self, free: FreeMemory) -> Option<Self> {
        let memory_bytes = self.share_of(free);
        (memory_bytes >= SHORT_PDF_BYTES.min(self.memory_bytes)).then_some(Self { memory_bytes, ..self })
    }

    fn share_of(self, free: FreeMemory) -> u64 {
        let with_swap = (free.with_swap_bytes / FREE_MEMORY_DIVISOR).min(LONG_BOOK_BYTES);
        (free.ram_bytes / FREE_MEMORY_DIVISOR).max(with_swap).min(self.memory_bytes)
    }
}

/// The worker program's name, without the system's `.exe`.
pub const PROGRAM_NAME: &str = "lectrice-pdf-worker";

/// The command-line flags of the worker program; `lectrice-pdf-worker` parses the same names.
pub mod flags {
    pub const PDFIUM: &str = "--pdfium";
    pub const MEMORY_MB: &str = "--memory-mb";
    pub const CPU_SECONDS: &str = "--cpu-seconds";
    /// The process that starts the worker: when it ends, the worker does too.
    pub const PARENT: &str = "--parent-pid";
}

const SERVICE: &str = "pdfWorkerProgram";
const BYTES_PER_MB: u64 = 1024 * 1024;
const FREE_MEMORY_DIVISOR: u64 = 2;
/// Twice what the largest of the real books takes (about 400 MB).
const LONG_BOOK_BYTES: u64 = 768 * BYTES_PER_MB;
/// PDFium itself and a PDF of some pages take about 50 MB.
const SHORT_PDF_BYTES: u64 = 128 * BYTES_PER_MB;
/// How long a worker that has answered gets to end by itself.
const EXIT_WAIT: Duration = Duration::from_secs(2);
const EXIT_POLL: Duration = Duration::from_millis(10);
/// Windows `CREATE_NO_WINDOW`: the worker is a console program, and the app has no console to lend it.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// What Windows' own libraries look up; nothing else of the app's environment is the worker's business.
#[cfg(windows)]
const KEPT_VARIABLES: [&str; 2] = ["SystemRoot", "windir"];
#[cfg(not(windows))]
const KEPT_VARIABLES: [&str; 0] = [];

/// The worker program of the desktop and the server, started once per job with its pipes on stdin and stdout.
pub struct WorkerProgram {
    program: PathBuf,
    pdfium_library: PathBuf,
    budget: WorkerBudget,
    memory: Arc<dyn MemoryProbe>,
}

impl WorkerProgram {
    /// `budget`: the most a worker gets; each one gets less when `memory` says that the computer has little left.
    pub fn new(program: &Path, pdfium_library: &Path, budget: WorkerBudget, memory: Arc<dyn MemoryProbe>) -> Self {
        Self { program: program.to_path_buf(), pdfium_library: pdfium_library.to_path_buf(), budget, memory }
    }

    /// The program called `name` in the folder of the running program, never one found on `PATH`.
    pub fn beside_current_exe(name: &str) -> AppResult<PathBuf> {
        let exe = std::env::current_exe().map_err(|error| missing("cannot find the running program").with_source(error))?;
        let dir = exe.parent().ok_or_else(|| missing("the running program has no folder"))?;
        Ok(dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    fn command(&self, budget: &WorkerBudget) -> Command {
        let mut command = Command::new(&self.program);
        command
            .arg(flags::PDFIUM)
            .arg(&self.pdfium_library)
            .arg(flags::MEMORY_MB)
            .arg((budget.memory_bytes / BYTES_PER_MB).to_string())
            .arg(flags::CPU_SECONDS)
            .arg(budget.cpu.as_secs().to_string())
            .arg(flags::PARENT)
            .arg(std::process::id().to_string())
            .env_clear()
            .envs(KEPT_VARIABLES.iter().filter_map(|name| Some((name, std::env::var_os(name)?))))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
        command
    }
}

impl WorkerLauncher for WorkerProgram {
    fn start(&self) -> AppResult<WorkerPipes> {
        let free = self.memory.free_memory();
        // Unknown memory counts as enough.
        let budget = free.map_or(Some(self.budget), |free| self.budget.within(free)).ok_or_else(|| {
            tracing::warn!(service = SERVICE, free = ?free, "too little free memory to read a PDF");
            AppError::new(ErrorName::NotEnoughMemory).with_detail(format!("no room for a PDF worker: {free:?}"))
        })?;
        tracing::info!(service = SERVICE, memory_mb = budget.memory_bytes / BYTES_PER_MB, free = ?free, "PDF worker budget");
        let child = self.command(&budget).spawn().map_err(|error| {
            let name = match error.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied => ErrorName::PdfReaderMissing,
                _ => ErrorName::PdfReadFailed,
            };
            AppError::new(name).with_detail(format!("cannot start {}", self.program.display())).with_source(error)
        })?;
        let is_short_of_memory = budget.memory_bytes < LONG_BOOK_BYTES.min(self.budget.memory_bytes);
        Ok(WorkerPipes { is_short_of_memory, ..WorkerPipes::from_child(child)? })
    }

    /// The same share as a worker's, which has ended by then.
    fn room_for_cleaning(&self) -> Option<u64> {
        self.memory.free_memory().map(|free| self.budget.share_of(free))
    }
}

impl WorkerPipes {
    /// A started program with piped stdin and stdout, which then ends with the job.
    pub fn from_child(mut child: Child) -> AppResult<Self> {
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AppError::new(ErrorName::PdfReadFailed).with_detail("the worker started without its pipes"));
        };
        let control = Box::new(ChildControl(Mutex::new(child)));
        Ok(Self { to_worker: Box::new(stdin), from_worker: Box::new(stdout), control, is_short_of_memory: false })
    }
}

fn missing(detail: &str) -> AppError {
    AppError::new(ErrorName::PdfReaderMissing).with_detail(detail.to_string())
}

/// A started worker program. Its pipes are taken out, so the lock is only held for a moment.
struct ChildControl(Mutex<Child>);

impl WorkerControl for ChildControl {
    fn kill(&self) {
        let _ = lock(&self.0).kill();
    }

    fn finish(&self) -> String {
        let started = Instant::now();
        let status = loop {
            match lock(&self.0).try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if started.elapsed() < EXIT_WAIT => std::thread::sleep(EXIT_POLL),
                _ => break None,
            }
        };
        match status {
            Some(status) => describe(status),
            None => {
                let mut child = lock(&self.0);
                let _ = child.kill();
                child.wait().map_or_else(|error| format!("not reaped: {error}"), |status| format!("killed after answering ({})", describe(status)))
            }
        }
    }
}

impl Drop for ChildControl {
    /// No worker outlives its job, whatever path the adapter took.
    fn drop(&mut self) {
        let child = self.0.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner);
        if matches!(child.try_wait(), Ok(None)) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(unix)]
fn describe(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("exit code {code}"),
        (None, Some(signal)) => format!("signal {signal}"),
        (None, None) => status.to_string(),
    }
}

#[cfg(not(unix))]
fn describe(status: ExitStatus) -> String {
    status.code().map_or_else(|| status.to_string(), |code| format!("exit code {code:#x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * BYTES_PER_MB;

    fn memory_mb(ram_mb: u64, swap_mb: u64) -> Option<u64> {
        let free = FreeMemory { ram_bytes: ram_mb * BYTES_PER_MB, with_swap_bytes: (ram_mb + swap_mb) * BYTES_PER_MB };
        WorkerBudget::DESKTOP.within(free).map(|budget| budget.memory_bytes / BYTES_PER_MB)
    }

    #[test]
    fn the_budget_follows_the_free_memory_up_to_the_ceiling() {
        assert_eq!(memory_mb(64 * 1024, 0), Some(4096));
        assert_eq!(memory_mb(3 * 1024, 0), Some(1536), "half of what is free");
        assert_eq!(memory_mb(1000, 0), Some(500));
    }

    #[test]
    fn swap_makes_room_for_a_long_book_and_no_more() {
        assert_eq!(memory_mb(500, 16 * 1024), Some(LONG_BOOK_BYTES / BYTES_PER_MB));
        assert_eq!(memory_mb(500, 500), Some(500));
        assert_eq!(memory_mb(3 * 1024, 16 * 1024), Some(1536));
    }

    #[test]
    fn too_little_memory_for_a_short_pdf_starts_no_worker() {
        assert_eq!(memory_mb(200, 0), None);
        assert_eq!(memory_mb(256, 0), Some(128));
    }

    struct Free(Option<FreeMemory>);

    impl MemoryProbe for Free {
        fn free_memory(&self) -> Option<FreeMemory> {
            self.0
        }
    }

    fn start_with(free: Option<FreeMemory>) -> AppResult<WorkerPipes> {
        let program = Path::new(if cfg!(windows) { "whoami" } else { "true" });
        WorkerProgram::new(program, Path::new("pdfium"), WorkerBudget::DESKTOP, Arc::new(Free(free))).start()
    }

    #[test]
    fn a_worker_knows_when_it_is_short_of_memory_and_none_starts_without_room() {
        let free = |bytes| Some(FreeMemory { ram_bytes: bytes, with_swap_bytes: bytes });
        assert!(!start_with(free(8 * GB)).unwrap().is_short_of_memory);
        assert!(!start_with(None).unwrap().is_short_of_memory, "unknown memory counts as enough");
        assert!(start_with(free(GB)).unwrap().is_short_of_memory);
        let refused = start_with(free(BYTES_PER_MB)).err().unwrap();
        assert_eq!(refused.primary(), ErrorName::NotEnoughMemory);
    }

    /// What the app has in its environment (keys, session names) is not handed to a program that reads untrusted files.
    #[cfg(unix)]
    #[test]
    fn the_worker_gets_nothing_of_the_apps_environment() {
        use std::io::Read as _;
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("worker");
        std::fs::write(&program, "#!/bin/sh\nexport -p\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(std::env::var_os("PATH").is_some());
        let launcher = WorkerProgram::new(&program, Path::new("pdfium"), WorkerBudget::DESKTOP, Arc::new(Free(None)));
        let mut printed = String::new();
        launcher.start().unwrap().from_worker.read_to_string(&mut printed).unwrap();
        // The shell itself exports these.
        let names: Vec<&str> = printed.lines().filter(|line| !["PWD", "OLDPWD", "SHLVL"].iter().any(|own| line.contains(own))).collect();
        assert!(names.is_empty(), "{names:?}");
    }
}
