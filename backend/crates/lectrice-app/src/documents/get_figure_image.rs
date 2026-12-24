use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, DocumentId, DocumentReader, ErrorName, ImageId};
use tracing::info;

use crate::{RequestContext, UseCase};

#[derive(Debug, Clone)]
pub struct GetFigureImageArgs {
    pub document_id: DocumentId,
    pub image_id: ImageId,
}

/// The file of one figure, PNG or JPEG as its id says.
pub struct GetFigureImage {
    reader: Arc<dyn DocumentReader>,
}

impl GetFigureImage {
    pub fn new(reader: Arc<dyn DocumentReader>) -> Self {
        Self { reader }
    }
}

impl UseCase for GetFigureImage {
    const NAME: &'static str = "GetFigureImage";
    type Args = GetFigureImageArgs;
    type Output = Vec<u8>;

    fn run(&self, ctx: &RequestContext, args: GetFigureImageArgs) -> AppResult<Vec<u8>> {
        let image = self.reader.find_image(&args.document_id, &args.image_id)?;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %args.document_id, found = image.is_some(), bytes = image.as_ref().map(Vec::len), "figure image loaded");
        image.ok_or_else(|| AppError::new(ErrorName::ImageNotFound))
    }
}
