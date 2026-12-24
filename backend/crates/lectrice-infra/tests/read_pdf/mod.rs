//! An import from the point where the PDF is read: cleaning, sentences, contents, and saving to a library on disk.

use std::sync::{Arc, Mutex};

use lectrice_app::documents::DocumentPipeline;
use lectrice_domain::cleaning::RuleBasedCleaner;
use lectrice_domain::{
    AppResult, Cancellation, ContentHasher, Deadline, DocumentMeta, DocumentWriter, EncodedImage, FigureRegion, PdfContent, PdfFigureSource, PdfTextSource,
    Timestamp,
};
use lectrice_infra::{FsDocumentRepository, SentencexSplitter, Sha256ContentHasher};
use tempfile::TempDir;

/// A PDF that was read already.
struct ReadPdf(Mutex<Option<PdfContent>>);

impl PdfTextSource for ReadPdf {
    fn read_runs(&self, _pdf: &[u8], _cancellation: &Cancellation) -> AppResult<PdfContent> {
        Ok(self.0.lock().unwrap().take().expect("it is read once"))
    }
}

impl PdfFigureSource for ReadPdf {
    fn render_figures(
        &self,
        _pdf: &[u8],
        _regions: &[FigureRegion],
        _start: &mut dyn FnMut() -> AppResult<Deadline>,
        _cancellation: &Cancellation,
        _store: &mut dyn FnMut(usize, EncodedImage) -> AppResult<()>,
    ) -> AppResult<Vec<usize>> {
        Ok(Vec::new())
    }
}

pub fn import(content: PdfContent) -> AppResult<()> {
    let pdf = b"read already";
    let id = Sha256ContentHasher.document_id(pdf)?;
    let data_dir = TempDir::new().unwrap();
    let source = Arc::new(ReadPdf(Mutex::new(Some(content))));
    let pipeline = DocumentPipeline::new(source.clone(), source, Arc::new(RuleBasedCleaner), Arc::new(SentencexSplitter));
    let processed = pipeline.process(&id, "invented.pdf", pdf, &Cancellation::default(), &mut |_| Ok(()))?;
    let meta = DocumentMeta::added(Timestamp::from_timestamp(1, 0).unwrap());
    FsDocumentRepository::new(data_dir.path()).save(&processed.document, pdf, &meta)
}
