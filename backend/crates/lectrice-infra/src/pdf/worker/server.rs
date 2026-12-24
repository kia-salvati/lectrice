//! The worker's side: reads one job and its PDF, runs it with the in-process reader, and answers.

use std::io::{Read, Write};
use std::time::Duration;

use lectrice_domain::{AppError, Cancellation, Deadline, EncodedImage, ErrorName, FigureRegion, PdfFigureSource};

use super::protocol::{FrameError, FrameKind, ImageHead, Job, WorkerError, decode, encode, read_frame, write_frame};
use crate::pdf::{PdfLimits, PdfiumTextSource};

/// Runs the one job that `input` brings. An error of the job itself goes back as an `Error` frame; the result is
/// `Err` only when the pipes or the format fail.
pub fn serve(source: &PdfiumTextSource, input: &mut dyn Read, output: &mut dyn Write) -> Result<(), FrameError> {
    let (_, job) = read_frame(input, &[FrameKind::Job])?;
    let job: Job = decode(&job, "job")?;
    let (_, pdf) = read_frame(input, &[FrameKind::Pdf])?;
    // The app ends this process instead.
    let nobody_cancels = Cancellation::default();
    match job {
        Job::ReadText { max_pages, max_chars, max_page_texts, max_texts, max_duration_ms } => {
            let count = |limit: u64| usize::try_from(limit).unwrap_or(usize::MAX);
            let limits = PdfLimits {
                max_pages: count(max_pages),
                max_chars: count(max_chars),
                max_page_texts: count(max_page_texts),
                max_texts: count(max_texts),
                max_duration: Duration::from_millis(max_duration_ms),
            };
            match source.read_runs_within(&pdf, &limits, &nobody_cancels) {
                Ok(content) => write_frame(output, FrameKind::Content, &encode(&content)?)?,
                Err(error) => write_error(output, &error)?,
            }
        }
        Job::RenderFigures { regions, budget_ms } => {
            let regions: Vec<FigureRegion> = regions.into_iter().map(FigureRegion::from).collect();
            let deadline = Deadline::after(Duration::from_millis(budget_ms));
            let rendered = source.render_figures(&pdf, &regions, &mut || Ok(deadline), &nobody_cancels, &mut |index, image| {
                let index = u32::try_from(index).map_err(|_| AppError::new(ErrorName::Internal).with_detail("figure index past u32"))?;
                write_image(output, index, &image).map_err(|error| AppError::new(ErrorName::Internal).with_detail(error.to_string()))
            });
            match rendered {
                // The app sees itself which figures are left, and whether the time was used up.
                Ok(_) => write_frame(output, FrameKind::Done, &[])?,
                Err(error) => write_error(output, &error)?,
            }
        }
        Job::RenderPage { page_index, max_side } => match source.render_page(&pdf, page_index, max_side) {
            Ok(image) => {
                write_image(output, 0, &image)?;
                write_frame(output, FrameKind::Done, &[])?;
            }
            Err(error) => write_error(output, &error)?,
        },
    }
    output.flush()?;
    Ok(())
}

/// Answers with `error` alone: for a worker that can't take any job (no PDFium), before it reads one.
pub fn refuse(output: &mut dyn Write, error: &AppError) -> Result<(), FrameError> {
    write_error(output, error)?;
    output.flush()?;
    Ok(())
}

fn write_image(output: &mut dyn Write, index: u32, image: &EncodedImage) -> Result<(), FrameError> {
    let mut payload = ImageHead { index, format: image.id.format(), width: image.width, height: image.height }.to_bytes().to_vec();
    payload.extend_from_slice(&image.bytes);
    write_frame(output, FrameKind::Image, &payload)
}

fn write_error(output: &mut dyn Write, error: &AppError) -> Result<(), FrameError> {
    let message = WorkerError { name: error.primary().as_str().to_string(), detail: error.detail().unwrap_or_default().to_string() };
    write_frame(output, FrameKind::Error, &encode(&message)?)
}
