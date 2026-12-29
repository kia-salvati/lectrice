//! The library use cases: `ImportPdf`, `GetDocument`, `ListRecentDocuments`, `FindDocuments`, `SaveReadingPosition`.

mod at_sentence;
mod bookmarks;
mod build;
mod deps;
#[cfg(test)]
pub(crate) mod fakes;
mod figure_redraw;
mod find_documents;
mod get_document;
mod get_document_summary;
mod get_figure_image;
mod get_page_image;
mod import_pdf;
mod list_damaged_books;
mod list_recent_documents;
mod openings;
mod pipeline;
mod relocate;
mod save_reading_position;
mod search_document;
mod sentences;
mod waiting;

pub use bookmarks::{DeleteBookmark, DeleteBookmarkArgs, ListBookmarks, SetBookmark, SetBookmarkArgs};
pub use deps::DocumentDeps;
pub use find_documents::{FindDocuments, FindDocumentsArgs};
pub use get_document::{GetDocument, GetDocumentArgs, OpenedDocument};
pub use get_document_summary::{DocumentOverview, GetDocumentSummary};
pub use get_figure_image::{GetFigureImage, GetFigureImageArgs};
pub use get_page_image::{GetPageImage, GetPageImageArgs, PageImageSize};
pub use import_pdf::{ImportPdf, ImportPdfArgs, ImportedPdf};
pub use list_damaged_books::ListDamagedBooks;
pub use list_recent_documents::ListRecentDocuments;
pub use openings::Openings;
pub use pipeline::{DocumentPipeline, ProcessedPdf};
pub use save_reading_position::{SaveReadingPosition, SaveReadingPositionArgs};
pub use search_document::{SearchDocument, SearchDocumentArgs, SearchMemory};
pub use waiting::RestoredPlaces;
