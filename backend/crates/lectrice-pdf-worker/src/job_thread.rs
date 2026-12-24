//! The thread the job runs on: one with nothing above it that catches an exception.
//!
//! When PDFium's `operator new` gets no memory, it throws a C++ exception. Rust's own `main` and `std::thread` catch
//! everything, so under them that exception unwinds through the Rust frames, and their clean-up calls PDFium again while
//! the call that threw still holds pdfium-render's lock: the worker would wait for itself for ever. With no handler on the
//! stack nothing unwinds, and the C++ runtime ends the process where the exception is thrown. (PDFium exports no way to
//! set a new-handler, and `panic = "abort"` is no choice for the phone, whose worker shares its library with uniffi.)
//! So nothing under [`run`] may catch either: no `catch_unwind` and no `std::thread::scope` around a call into PDFium.

use std::ffi::c_void;
use std::io;

struct Packet<F, T> {
    job: Option<F>,
    answer: Option<T>,
}

/// Runs `job` on a thread of its own and waits for its answer. A panic in it ends the process.
#[allow(unsafe_code)]
pub fn run<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(job: F) -> io::Result<T> {
    let mut packet = Packet { job: Some(job), answer: None };
    // SAFETY: `packet` outlives the thread, which `run_to_end` waits for, and nothing here touches it until then; what it
    // carries is `Send`. `start::<F, T>` takes exactly this type.
    unsafe { platform::run_to_end(platform::start::<F, T>, (&raw mut packet).cast())? };
    packet.answer.ok_or_else(|| io::Error::other("the job's thread gave no answer"))
}

/// # Safety
/// `packet` points to a `Packet<F, T>` that no one else uses while the thread runs.
#[allow(unsafe_code)]
unsafe fn run_packet<T, F: FnOnce() -> T>(packet: *mut c_void) {
    // SAFETY: as the caller promises.
    let packet = unsafe { &mut *packet.cast::<Packet<F, T>>() };
    packet.answer = packet.job.take().map(|job| job());
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[allow(unsafe_code)]
mod platform {
    use std::ffi::c_void;
    use std::{io, mem, ptr};

    /// "C-unwind", so that the compiler puts no handler of its own around the job.
    type Start = unsafe extern "C-unwind" fn(*mut c_void) -> *mut c_void;

    pub unsafe extern "C-unwind" fn start<F: FnOnce() -> T, T>(packet: *mut c_void) -> *mut c_void {
        // SAFETY: `run` starts this thread with a packet of these types.
        unsafe { super::run_packet::<T, F>(packet) };
        ptr::null_mut()
    }

    /// # Safety
    /// `packet` is what `start` takes, and stays valid until this returns.
    pub unsafe fn run_to_end(start: Start, packet: *mut c_void) -> io::Result<()> {
        // SAFETY: the two types differ only in whether the function may unwind. Nothing unwinds out of it: an exception that
        // no one catches ends the process before.
        let start = unsafe { mem::transmute::<Start, extern "C" fn(*mut c_void) -> *mut c_void>(start) };
        let mut thread = mem::MaybeUninit::<libc::pthread_t>::uninit();
        // SAFETY: `thread` is writable, null attributes mean the defaults, and `packet` is valid as the caller promises.
        let created = unsafe { libc::pthread_create(thread.as_mut_ptr(), ptr::null(), start, packet) };
        if created != 0 {
            return Err(io::Error::from_raw_os_error(created));
        }
        // SAFETY: `pthread_create` succeeded, so it has written the thread's id.
        let thread = unsafe { thread.assume_init() };
        // SAFETY: the thread was made joinable just above and is joined only here.
        let joined = unsafe { libc::pthread_join(thread, ptr::null_mut()) };
        if joined == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(joined)) }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod platform {
    use std::ffi::c_void;
    use std::{io, mem, ptr};

    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateThread, INFINITE, WaitForSingleObject};

    /// "system-unwind", so that the compiler puts no handler of its own around the job.
    type Start = unsafe extern "system-unwind" fn(*mut c_void) -> u32;

    pub unsafe extern "system-unwind" fn start<F: FnOnce() -> T, T>(packet: *mut c_void) -> u32 {
        // SAFETY: `run` starts this thread with a packet of these types.
        unsafe { super::run_packet::<T, F>(packet) };
        0
    }

    /// # Safety
    /// `packet` is what `start` takes, and stays valid until this returns.
    pub unsafe fn run_to_end(start: Start, packet: *mut c_void) -> io::Result<()> {
        // SAFETY: the two types differ only in whether the function may unwind. Nothing unwinds out of it: an exception that
        // no one catches ends the process before.
        let start = unsafe { mem::transmute::<Start, unsafe extern "system" fn(*mut c_void) -> u32>(start) };
        // SAFETY: default security, stack size and flags; `packet` is valid as the caller promises; no thread id is wanted.
        let thread = unsafe { CreateThread(ptr::null(), 0, Some(start), packet, 0, ptr::null_mut()) };
        if thread.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `thread` is the open handle of the thread just made.
        let waited = unsafe { WaitForSingleObject(thread, INFINITE) };
        if waited != WAIT_OBJECT_0 {
            // The thread may still use the packet, so there is no safe way back.
            std::process::abort();
        }
        // SAFETY: `thread` is open, and closed only here.
        unsafe { CloseHandle(thread) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_comes_back_from_the_threads_own_stack() {
        let here = std::thread::current().id();
        let text = String::from("paper boat");
        let (elsewhere, length) = run(move || (std::thread::current().id(), text.len())).unwrap();
        assert_ne!(elsewhere, here);
        assert_eq!(length, 10);
    }
}
