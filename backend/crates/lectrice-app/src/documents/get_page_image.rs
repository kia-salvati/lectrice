use std::sync::Arc;
use std::time::Instant;

use lectrice_domain::{AppError, AppResult, DocumentId, DocumentReader, EncodedImage, ErrorName, PdfPageSource};
use tracing::info;

use crate::{RequestContext, UseCase};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageImageSize {
    /// To read in a window or on a phone.
    Fit,
    /// To look closer.
    Zoom,
}

impl PageImageSize {
    /// The page's longer side in pixels.
    const fn max_side(self) -> u32 {
        match self {
            Self::Fit => 1440,
            Self::Zoom => 2400,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GetPageImageArgs {
    pub document_id: DocumentId,
    /// The PDF page, from 1.
    pub page_index: u32,
    pub size: PageImageSize,
}

/// One page of the original PDF as a picture, drawn when it is asked for and kept nowhere. Nothing in the book moves.
pub struct GetPageImage {
    reader: Arc<dyn DocumentReader>,
    /// `None` when this shell reads PDFs in its own process, where a page is never drawn.
    pages: Option<Arc<dyn PdfPageSource>>,
}

impl GetPageImage {
    pub fn new(reader: Arc<dyn DocumentReader>, pages: Option<Arc<dyn PdfPageSource>>) -> Self {
        Self { reader, pages }
    }
}

impl UseCase for GetPageImage {
    const NAME: &'static str = "GetPageImage";
    type Args = GetPageImageArgs;
    type Output = EncodedImage;

    fn run(&self, ctx: &RequestContext, args: GetPageImageArgs) -> AppResult<EncodedImage> {
        let GetPageImageArgs { document_id: id, page_index, size } = args;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, page_index, ?size, "getting page image");
        let summary = self.reader.find_summary(&id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound))?;
        if !(1..=summary.page_count).contains(&page_index) {
            return Err(AppError::new(ErrorName::PageNotFound).with_detail(format!("page {page_index} of {}", summary.page_count)));
        }
        let Some(pages) = &self.pages else {
            return Err(AppError::new(ErrorName::PdfReaderMissing).with_detail("pages are only drawn in the PDF worker"));
        };

        let started = Instant::now();
        // The book can be removed while the page waits for its turn.
        let open_pdf = || {
            let is_listed = self.reader.find_summary(&id)?.is_some();
            let pdf = if is_listed { self.reader.open_original_pdf(&id)? } else { None };
            pdf.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound).with_detail(if is_listed { "no original.pdf" } else { "removed meanwhile" }))
        };
        let image = pages.render_page(&open_pdf, page_index, size.max_side(), &ctx.cancellation)?;
        let duration_ms = started.elapsed().as_millis();
        info!(service = Self::NAME, doc_id = %id, page_index, width = image.width, height = image.height, bytes = image.bytes.len(), duration_ms, "page image drawn");
        Ok(image)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use lectrice_domain::{Cancellation, DocumentWriter, ImageFormat, ImageId, OriginalPdf};

    use super::*;
    use crate::documents::fakes::{Library, PDF_BYTES, at, id_for};

    /// Draws a page as wide as its number, and keeps what it was asked and given.
    #[derive(Default)]
    struct FakePages {
        asked: Mutex<Vec<(u32, u32, Vec<u8>)>>,
        while_waiting: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    }

    impl PdfPageSource for FakePages {
        fn render_page(
            &self,
            open_pdf: &dyn Fn() -> AppResult<OriginalPdf>,
            page_index: u32,
            max_side: u32,
            cancellation: &Cancellation,
        ) -> AppResult<EncodedImage> {
            cancellation.check()?;
            if let Some(meanwhile) = self.while_waiting.lock().unwrap().take() {
                meanwhile();
            }
            let mut pdf = Vec::new();
            open_pdf()?.reader.read_to_end(&mut pdf).unwrap();
            self.asked.lock().unwrap().push((page_index, max_side, pdf));
            Ok(EncodedImage { id: ImageId::from_digest(&[1; 32], ImageFormat::Png), width: page_index, height: 9, bytes: vec![1] })
        }
    }

    fn page(service: &GetPageImage, id: &DocumentId, page_index: u32, size: PageImageSize) -> AppResult<EncodedImage> {
        service.run(&RequestContext::new("test"), GetPageImageArgs { document_id: id.clone(), page_index, size })
    }

    #[test]
    fn a_page_of_the_book_is_drawn_from_its_pdf() {
        let library = Library::new(1);
        let id = library.add_book();
        let pages = Arc::new(FakePages::default());
        let service = GetPageImage::new(library.reader(), Some(pages.clone()));

        assert_eq!(page(&service, &id, 1, PageImageSize::Fit).unwrap().width, 1);
        assert_eq!(page(&service, &id, 3, PageImageSize::Zoom).unwrap().width, 3);

        assert_eq!(*pages.asked.lock().unwrap(), [(1, 1440, PDF_BYTES.to_vec()), (3, 2400, PDF_BYTES.to_vec())]);
    }

    #[test]
    fn pages_outside_the_book_and_books_that_are_gone_ask_for_nothing() {
        let library = Library::new(1);
        let id = library.add_book();
        let pages = Arc::new(FakePages::default());
        let service = GetPageImage::new(library.reader(), Some(pages.clone()));
        let refused = |id: &DocumentId, page_index| page(&service, id, page_index, PageImageSize::Fit).err().unwrap().primary();

        for outside in [0, 4, u32::MAX] {
            assert_eq!(refused(&id, outside), ErrorName::PageNotFound, "the fake book has 3 pages, not {outside}");
        }
        assert_eq!(refused(&id_for(9), 1), ErrorName::DocumentNotFound);
        library.store.set_removed(&id, Some(at(200))).unwrap();
        assert_eq!(refused(&id, 1), ErrorName::DocumentNotFound);
        assert!(pages.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_page_of_a_book_removed_while_it_waited_is_not_drawn() {
        let library = Library::new(1);
        let id = library.add_book();
        let pages = Arc::new(FakePages::default());
        let (store, removed) = (library.store.clone(), id.clone());
        *pages.while_waiting.lock().unwrap() = Some(Box::new(move || store.set_removed(&removed, Some(at(200))).unwrap()));
        let service = GetPageImage::new(library.reader(), Some(pages.clone()));

        assert_eq!(page(&service, &id, 1, PageImageSize::Fit).err().unwrap().primary(), ErrorName::DocumentNotFound);
        assert!(pages.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_shell_that_reads_pdfs_itself_draws_no_pages() {
        let library = Library::new(1);
        let id = library.add_book();
        let service = GetPageImage::new(library.reader(), None);
        assert_eq!(page(&service, &id, 1, PageImageSize::Fit).err().unwrap().primary(), ErrorName::PdfReaderMissing);
    }

    #[test]
    fn a_page_nobody_waits_for_is_given_up() {
        let library = Library::new(1);
        let id = library.add_book();
        let service = GetPageImage::new(library.reader(), Some(Arc::new(FakePages::default())));
        let ctx = RequestContext::new("test");
        ctx.cancellation.cancel();
        let args = GetPageImageArgs { document_id: id, page_index: 1, size: PageImageSize::Fit };
        assert_eq!(service.run(&ctx, args).err().unwrap().primary(), ErrorName::RequestCancelled);
    }
}
