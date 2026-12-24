use std::sync::Arc;

use lectrice_domain::{AppResult, DamagedBook, DocumentReader};
use tracing::info;

use crate::{RequestContext, UseCase};

/// The books that [`super::ListRecentDocuments`] leaves out because their bookkeeping can't be read. Adding the PDF of one again repairs it.
pub struct ListDamagedBooks {
    reader: Arc<dyn DocumentReader>,
}

impl ListDamagedBooks {
    pub fn new(reader: Arc<dyn DocumentReader>) -> Self {
        Self { reader }
    }
}

impl UseCase for ListDamagedBooks {
    const NAME: &'static str = "ListDamagedBooks";
    type Args = ();
    type Output = Vec<DamagedBook>;

    fn run(&self, ctx: &RequestContext, (): ()) -> AppResult<Vec<DamagedBook>> {
        let books = self.reader.list_damaged()?;
        info!(service = Self::NAME, request_id = %ctx.request_id, books = books.len(), "damaged books listed");
        Ok(books)
    }
}
