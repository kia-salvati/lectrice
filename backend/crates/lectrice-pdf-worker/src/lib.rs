//! The PDF worker (`docs/2026-12-21-pdf-process-spec.md`): caps its own memory and processor time, loads PDFium, and
//! answers the one job that comes in, on a thread that no failure of PDFium can leave waiting (`job_thread`). The desktop and the server start it as a program ([`run`]); the phone runs
//! [`serve_confined`] in a service process of its own.

mod confine;
mod job_thread;

use std::ffi::OsString;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use lectrice_domain::{AppError, ErrorName};
use lectrice_infra::PdfiumTextSource;
use lectrice_infra::pdf::worker::{WorkerBudget, flags, refuse, serve};

pub use confine::{ConfineError, confine};

const BYTES_PER_MB: u64 = 1024 * 1024;
const PIPE_BUFFER_BYTES: usize = 1024 * 1024;
const USAGE: &str = "usage: lectrice-pdf-worker --pdfium <library> --memory-mb <n> --cpu-seconds <n> --parent-pid <n> (the job comes on stdin)";

/// Exit codes the app's log shows.
mod exit {
    pub const USAGE: u8 = 2;
    pub const NOT_CONFINED: u8 = 3;
    pub const PIPE: u8 = 4;
}

#[derive(Debug, PartialEq, Eq)]
struct Args {
    pdfium: PathBuf,
    budget: WorkerBudget,
    parent: u32,
}

fn parse(args: impl IntoIterator<Item = OsString>) -> Option<Args> {
    let mut args = args.into_iter();
    let (mut pdfium, mut memory_mb, mut cpu_seconds, mut parent) = (None, None, None, None);
    while let Some(flag) = args.next() {
        let value = args.next()?;
        match flag.to_str()? {
            flags::PDFIUM => pdfium = Some(PathBuf::from(value)),
            flags::MEMORY_MB => memory_mb = value.to_str()?.parse::<u64>().ok(),
            flags::CPU_SECONDS => cpu_seconds = value.to_str()?.parse::<u64>().ok(),
            flags::PARENT => parent = value.to_str()?.parse::<u32>().ok(),
            _ => return None,
        }
    }
    let budget = WorkerBudget { memory_bytes: memory_mb?.checked_mul(BYTES_PER_MB)?, cpu: Duration::from_secs(cpu_seconds?) };
    Some(Args { pdfium: pdfium?, budget, parent: parent? })
}

/// The worker program: the arguments after the program name; the job on stdin, the answer on stdout.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    confine::close_inherited_handles();
    let Some(args) = parse(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(exit::USAGE);
    };
    // Before a byte of the job is read: nothing untrusted has run yet.
    if let Err(error) = confine(&args.budget, Some(args.parent)) {
        eprintln!("cannot set the worker's limits: {error}");
        return ExitCode::from(exit::NOT_CONFINED);
    }
    match serve_pipes(args.pdfium, std::io::stdin, std::io::stdout) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(exit::PIPE)
        }
    }
}

/// The phone's worker: the same job over two pipes, in a process the app started for it. A limit the system refuses
/// is reported and the job still runs: the process of its own already keeps the app safe.
pub fn serve_confined(
    pdfium: &Path,
    budget: &WorkerBudget,
    input: impl Read + Send + 'static,
    output: impl Write + Send + 'static,
) -> Result<Option<ConfineError>, String> {
    let unconfined = confine(budget, None).err();
    serve_pipes(pdfium.to_path_buf(), move || input, move || output)?;
    Ok(unconfined)
}

/// The job, on its own thread, which opens the pipes itself: a locked stdin can't change threads.
fn serve_pipes<I: Read, O: Write>(
    pdfium: PathBuf,
    input: impl FnOnce() -> I + Send + 'static,
    output: impl FnOnce() -> O + Send + 'static,
) -> Result<(), String> {
    let job = move || {
        let mut input = BufReader::with_capacity(PIPE_BUFFER_BYTES, input());
        let mut output = BufWriter::with_capacity(PIPE_BUFFER_BYTES, output());
        let served = match PdfiumTextSource::new(&pdfium) {
            Ok(source) => serve(&source, &mut input, &mut output),
            Err(error) => refuse(&mut output, &AppError::new(ErrorName::PdfReaderMissing).with_detail(error.to_string())),
        };
        served.map_err(|error| format!("worker pipe: {error}"))
    };
    job_thread::run(job).unwrap_or_else(|error| Err(format!("the job's thread: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_flags_the_app_passes_are_read() {
        let parsed = parse(args(&["--pdfium", "/x/libpdfium.so", "--memory-mb", "1024", "--cpu-seconds", "60", "--parent-pid", "42"])).unwrap();
        let budget = WorkerBudget { memory_bytes: 1 << 30, cpu: Duration::from_secs(60) };
        assert_eq!(parsed, Args { pdfium: PathBuf::from("/x/libpdfium.so"), budget, parent: 42 });
    }

    #[test]
    fn missing_unknown_or_broken_flags_are_refused() {
        let no_parent = ["--pdfium", "a", "--memory-mb", "1", "--cpu-seconds", "1"];
        let bad_number = ["--pdfium", "a", "--memory-mb", "x", "--cpu-seconds", "1", "--parent-pid", "1"];
        for broken in [&["--pdfium", "a"][..], &no_parent, &bad_number, &["--other", "1"], &["--pdfium"]] {
            assert_eq!(parse(args(broken)), None, "{broken:?}");
        }
    }
}
