use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use tempfile::{Builder, NamedTempFile};

/// What a write starts with; the name of the file it is for follows.
const TEMP_PREFIX: &str = ".tmp";

/// Writes to a temp file in the same directory, then renames it over `path`,
/// so readers see either the old file or the whole new one, never a partial write.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_temp(path, bytes)?.persist(path).map_err(|error| error.error)?;
    Ok(())
}

/// Like [`write_atomically`], but never replaces an existing file: returns `false` (and writes nothing) when `path`
/// already exists. The check and the rename are one step, so of two writers racing for the same path exactly one wins.
pub(crate) fn write_new_atomically(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    match write_temp(path, bytes)?.persist_noclobber(path) {
        Ok(_) => Ok(true),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error.error),
    }
}

/// In the directory of `path`, whole and on the disk.
fn write_temp(path: &Path, bytes: &[u8]) -> io::Result<NamedTempFile> {
    let directory = path.parent().ok_or_else(|| io::Error::other("target path has no parent directory"))?;
    let mut temp = Builder::new().prefix(&temp_prefix(path)).tempfile_in(directory)?;
    #[cfg(test)]
    stops::before(&mut temp, &bytes[..bytes.len() / 2])?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    #[cfg(test)]
    stops::before(&mut temp, b"")?;
    Ok(temp)
}

fn temp_prefix(path: &Path) -> String {
    format!("{TEMP_PREFIX}-{}-", path.file_name().unwrap_or_default().display())
}

pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(test)]
    stops::stop_here()?;
    fs::rename(from, to)
}

pub(super) fn remove_file(path: &Path) -> io::Result<()> {
    #[cfg(test)]
    stops::stop_here()?;
    fs::remove_file(path)
}

/// What was renamed in it stays so, also when the power fails before a later change. A system that can't do that keeps its own order.
pub(super) fn sync_directory(directory: &Path) {
    if cfg!(unix) {
        let _ = fs::File::open(directory).and_then(|directory| directory.sync_all());
    }
}

/// Deletes what writes to `target`, or to any file of the directory, left behind when the app ended in the middle of them: such a file can
/// hold private notes. Only those that nobody has touched for `unchanged_for`. One that can't be deleted stays.
pub(super) fn remove_left_over(directory: &Path, target: Option<&Path>, unchanged_for: Duration) {
    let prefix = target.map_or_else(|| TEMP_PREFIX.to_string(), temp_prefix);
    for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) && is_unchanged_for(&entry.path(), unchanged_for) {
            let _ = remove_file(&entry.path());
        }
    }
}

/// A file that is gone, or whose time can't be told, is not.
pub(super) fn is_unchanged_for(path: &Path, duration: Duration) -> bool {
    let changed = fs::metadata(path).and_then(|found| found.modified());
    changed.is_ok_and(|at| at.elapsed().unwrap_or_default() >= duration)
}

/// For the tests that end the app, or refuse a change, at any change of the disk.
#[cfg(test)]
pub(super) mod stops {
    use std::cell::Cell;
    use std::io::{self, Write};

    use tempfile::NamedTempFile;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Stop {
        /// Nothing changes on the disk any more, and what was half written stays.
        Killed,
        /// Only this change is refused.
        Refused,
    }

    #[derive(Clone, Copy)]
    enum State {
        Running,
        /// After so many changes.
        StopsAfter(usize, Stop),
        Stopped(Stop),
    }

    thread_local! {
        static STATE: Cell<State> = const { Cell::new(State::Running) };
    }

    /// Runs `change` until its `at`th change of the disk, counted from 0. `None` when it doesn't come to that many.
    pub fn stop_at<T>(at: usize, stop: Stop, change: impl FnOnce() -> T) -> Option<T> {
        STATE.set(State::StopsAfter(at, stop));
        let changed = change();
        matches!(STATE.replace(State::Running), State::Stopped(_)).then_some(changed)
    }

    pub fn stop_here() -> io::Result<()> {
        match STATE.get() {
            State::StopsAfter(0, stop) => STATE.set(State::Stopped(stop)),
            State::StopsAfter(left, stop) => {
                STATE.set(State::StopsAfter(left - 1, stop));
                return Ok(());
            }
            State::Stopped(Stop::Killed) => {}
            State::Running | State::Stopped(Stop::Refused) => return Ok(()),
        }
        Err(io::Error::other("stopped by the test"))
    }

    /// The same for a file that is being written: `written` is in it by then.
    pub fn before(temp: &mut NamedTempFile, written: &[u8]) -> io::Result<()> {
        let stopped = stop_here();
        if stopped.is_err() {
            temp.write_all(written)?;
            temp.disable_cleanup(matches!(STATE.get(), State::Stopped(Stop::Killed)));
        }
        stopped
    }
}
