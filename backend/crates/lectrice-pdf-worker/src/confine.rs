//! The limits the system holds the worker to: memory, processor time and, on the desktop, the app's own life. Set by
//! the worker on itself before it reads the job, together with what keeps the PDF out of crash reports.

use std::fmt;

use lectrice_infra::pdf::worker::WorkerBudget;

#[derive(Debug)]
pub struct ConfineError(String);

impl fmt::Display for ConfineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfineError {}

/// `parent`: the process that started the worker, which it must not outlive (the desktop program; on the phone the
/// parent is the system's, so there is none).
pub fn confine(budget: &WorkerBudget, parent: Option<u32>) -> Result<(), ConfineError> {
    platform::confine(budget, parent)
}

/// Closes what the app had open and didn't mark as its own. To be called first of all, before the worker opens anything.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn close_inherited_handles() {
    platform::close_inherited_handles();
}

/// Windows hands over only the handles marked for it, and none can be told from the worker's own.
#[cfg(windows)]
pub fn close_inherited_handles() {}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod platform {
    use std::os::fd::RawFd;

    use rustix::process::{
        DumpableBehavior, Pid, Resource, Rlimit, Signal, getppid, getrlimit, set_dumpable_behavior, set_parent_process_death_signal, setrlimit,
    };

    use super::{ConfineError, WorkerBudget};

    const STATUS_FILE: &str = "/proc/self/status";
    const OPEN_HANDLES: &str = "/proc/self/fd";
    const LAST_STANDARD_HANDLE: RawFd = 2;
    const ADDRESS_SPACE_FIELD: &str = "VmSize:";
    const DATA_FIELD: &str = "VmData:";
    const BYTES_PER_KB: u64 = 1024;
    /// Address space that is reserved and never used: thread stacks and the allocator's arenas (about 400 MB on real books).
    const RESERVED_ADDRESS_SPACE_BYTES: u64 = 1024 * 1024 * 1024;
    /// The soft CPU limit sends SIGXCPU (which ends the worker); the hard one a moment later is SIGKILL.
    const CPU_HARD_EXTRA_SECONDS: u64 = 5;

    /// Both memory limits are counted from what the process already has: on the phone that is the runtime's own large
    /// reservation, on the desktop a few megabytes.
    pub fn confine(budget: &WorkerBudget, parent: Option<u32>) -> Result<(), ConfineError> {
        stay_out_of_crash_reports()?;
        // The memory that can be written is what counts. An allocator may take it from address space it reserved at the
        // start (Android's does), which a limit on the address space alone doesn't see.
        lower(Resource::Data, status_bytes(DATA_FIELD)?.saturating_add(budget.memory_bytes), 0)?;
        let address_space = budget.memory_bytes.saturating_add(RESERVED_ADDRESS_SPACE_BYTES);
        lower(Resource::As, status_bytes(ADDRESS_SPACE_FIELD)?.saturating_add(address_space), 0)?;
        lower(Resource::Cpu, budget.cpu.as_secs().max(1), CPU_HARD_EXTRA_SECONDS)?;
        if let Some(parent) = parent {
            set_parent_process_death_signal(Some(Signal::KILL)).map_err(|error| ConfineError(format!("parent death signal: {error}")))?;
            // An app that ended before that line sends no signal any more.
            if getppid().map(Pid::as_raw_pid) != i32::try_from(parent).ok() {
                return Err(ConfineError("the app that started the worker is gone".to_string()));
            }
        }
        Ok(())
    }

    /// A worker over its limits aborts, and what it had in memory is the user's PDF: no core file and no crash handler gets it.
    #[allow(unsafe_code)]
    fn stay_out_of_crash_reports() -> Result<(), ConfineError> {
        lower(Resource::Core, 0, 0)?;
        set_dumpable_behavior(DumpableBehavior::NotDumpable).map_err(|error| ConfineError(format!("no core file: {error}")))?;
        // Android's handler writes a report with pieces of the memory, and the system counts it as a crash of the app.
        // SAFETY: the default action is valid for this signal, and nothing in the worker handles it.
        let before = unsafe { libc::signal(libc::SIGABRT, libc::SIG_DFL) };
        if before == libc::SIG_ERR { Err(ConfineError(format!("abort signal: {}", std::io::Error::last_os_error()))) } else { Ok(()) }
    }

    #[allow(unsafe_code)]
    pub fn close_inherited_handles() {
        let Ok(entries) = std::fs::read_dir(OPEN_HANDLES) else { return };
        let open: Vec<RawFd> = entries.filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok()).filter(|fd| *fd > LAST_STANDARD_HANDLE).collect();
        for fd in open {
            // SAFETY: the worker has opened nothing of its own yet that is still open (the folder's handle above is closed,
            // which makes this call fail for it), so nothing in it owns this handle.
            unsafe { libc::close(fd) };
        }
    }

    /// Soft limit `soft`, hard limit `extra` above it, never above a hard limit already in place.
    fn lower(resource: Resource, soft: u64, extra: u64) -> Result<(), ConfineError> {
        let ceiling = getrlimit(resource).maximum.unwrap_or(u64::MAX);
        let limit = Rlimit { current: Some(soft.min(ceiling)), maximum: Some(soft.saturating_add(extra).min(ceiling)) };
        setrlimit(resource, limit).map_err(|error| ConfineError(format!("{resource:?} limit: {error}")))
    }

    fn status_bytes(field: &str) -> Result<u64, ConfineError> {
        let status = std::fs::read_to_string(STATUS_FILE).map_err(|error| ConfineError(format!("{STATUS_FILE}: {error}")))?;
        status
            .lines()
            .find_map(|line| line.strip_prefix(field))
            .and_then(|value| value.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
            .map(|kb| kb * BYTES_PER_KB)
            .ok_or_else(|| ConfineError(format!("no {field} in {STATUS_FILE}")))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_memory_in_use_is_read_from_the_system() {
            let (address_space, data) = (status_bytes(ADDRESS_SPACE_FIELD).unwrap(), status_bytes(DATA_FIELD).unwrap());
            assert!(address_space > data && data > 0, "{address_space} {data}");
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod platform {
    use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
        JOB_OBJECT_LIMIT_PROCESS_TIME, JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, TerminateProcess, WaitForSingleObject};

    use super::{ConfineError, WorkerBudget};

    /// Job Object times are in units of 100 ns.
    const TICKS_PER_SECOND: i64 = 10_000_000;
    /// The exit code of a worker whose app is gone; no one is left to read it.
    const APP_GONE: u32 = 5;

    /// A Job Object of its own: Windows counts the memory the worker commits (not its reserved address space) and its
    /// processor time, and ends it past either. The job's handle is kept open for the worker's whole life on purpose.
    pub fn confine(budget: &WorkerBudget, parent: Option<u32>) -> Result<(), ConfineError> {
        if let Some(parent) = parent {
            end_with(parent)?;
        }
        // SAFETY: both arguments may be null (default security, no name); the result is checked before use.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(last_error("CreateJobObjectW"));
        }
        let seconds = i64::try_from(budget.cpu.as_secs().max(1)).unwrap_or(i64::MAX / TICKS_PER_SECOND);
        let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
            BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                PerProcessUserTimeLimit: seconds.saturating_mul(TICKS_PER_SECOND),
                LimitFlags: JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_PROCESS_TIME | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
                ..Default::default()
            },
            ProcessMemoryLimit: usize::try_from(budget.memory_bytes).unwrap_or(usize::MAX),
            ..Default::default()
        };
        let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>()).unwrap_or(u32::MAX);
        // SAFETY: `job` is a valid job handle; `limits` is a JOBOBJECT_EXTENDED_LIMIT_INFORMATION of exactly `size`
        // bytes, as the information class asks, and lives across the call.
        let set = unsafe { SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size) };
        if set == 0 {
            return Err(last_error("SetInformationJobObject"));
        }
        // SAFETY: the pseudo handle of the current process needs no closing and is always valid.
        let process = unsafe { GetCurrentProcess() };
        // SAFETY: `job` is a valid job handle and `process` the current process's pseudo handle.
        let assigned = unsafe { AssignProcessToJobObject(job, process) };
        if assigned == 0 {
            return Err(last_error("AssignProcessToJobObject"));
        }
        Ok(())
    }

    /// Windows ends no process with its parent, and a worker inside PDFium looks at nothing: a thread of its own waits for the
    /// app's end. Its handle stays open for the worker's whole life.
    fn end_with(parent: u32) -> Result<(), ConfineError> {
        // SAFETY: plain values; the result is checked before use.
        let app = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, parent) };
        if app.is_null() {
            return Err(last_error("OpenProcess"));
        }
        // A handle is a number the whole process shares; only its pointer type keeps it from crossing threads.
        let app = app as usize;
        let wait = move || {
            // SAFETY: the handle is open and allows waiting.
            let waited = unsafe { WaitForSingleObject(app as HANDLE, INFINITE) };
            if waited == WAIT_OBJECT_0 {
                // SAFETY: the pseudo handle of the current process is always valid.
                let worker = unsafe { GetCurrentProcess() };
                // SAFETY: a process may end itself at any time; the pipes and memory go with it.
                unsafe { TerminateProcess(worker, APP_GONE) };
            }
        };
        std::thread::Builder::new().spawn(wait).map(drop).map_err(|error| ConfineError(format!("the wait for the app: {error}")))
    }

    fn last_error(call: &str) -> ConfineError {
        ConfineError(format!("{call}: {}", std::io::Error::last_os_error()))
    }
}
