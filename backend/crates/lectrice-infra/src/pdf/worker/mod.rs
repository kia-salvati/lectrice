//! PDF reading in a separate process (`docs/2026-12-21-pdf-process-spec.md`): the app's adapter, how a worker is
//! started, the messages between them, and the worker's own side.

mod client;
mod launcher;
mod protocol;
mod server;

pub use client::IsolatedPdfReader;
pub use launcher::{PROGRAM_NAME, WorkerBudget, WorkerControl, WorkerLauncher, WorkerPipes, WorkerProgram, flags};
pub use server::{refuse, serve};
