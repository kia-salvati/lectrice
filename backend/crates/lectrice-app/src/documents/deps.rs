use std::sync::Arc;

use lectrice_domain::{AudioRetention, Clock, DocumentReader, DocumentWriter};

use super::openings::Openings;
use super::pipeline::DocumentPipeline;

/// What the use cases that may clean a PDF work with.
#[derive(Clone)]
pub struct DocumentDeps {
    pub pipeline: Arc<DocumentPipeline>,
    pub reader: Arc<dyn DocumentReader>,
    pub writer: Arc<dyn DocumentWriter>,
    pub retention: Arc<dyn AudioRetention>,
    pub clock: Arc<dyn Clock>,
    pub openings: Arc<Openings>,
}
