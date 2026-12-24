//! B2: `PdfiumTextSource` (pdfium-render): PDF bytes -> `PdfContent`. `worker`: the same, in a separate process.

mod blank_text;
mod cell_borders;
mod double_letters;
mod figure_renderer;
mod graphics;
mod graphics_raster;
mod image_encoder;
mod page_frame;
mod pdfium_text_source;
mod run_builder;
mod unicode_maps;
mod unnamed_fonts;
pub mod worker;

use lectrice_domain::{PdfFigureSource, PdfTextSource};

pub use pdfium_text_source::{PdfLimits, PdfiumTextSource};
pub use worker::IsolatedPdfReader;

/// Both PDF ports in one, for the composition roots that pick a reader at start (in process or in a worker).
pub trait PdfReader: PdfTextSource + PdfFigureSource {}

impl<T: PdfTextSource + PdfFigureSource> PdfReader for T {}
