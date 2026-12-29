use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, DocumentReader, DocumentSummary, ErrorName, ListOptions, NameQuery, Page};
use tracing::info;

use crate::{RequestContext, UseCase};

#[derive(Clone)]
pub struct FindDocumentsArgs {
    /// As typed; more than 200 characters are cut. One that has nothing to look for finds every book.
    pub query: String,
    pub options: ListOptions,
}

/// The books of the library that have the words in their name or their file name, in the order of the list. The words are never logged.
pub struct FindDocuments {
    reader: Arc<dyn DocumentReader>,
}

impl FindDocuments {
    pub fn new(reader: Arc<dyn DocumentReader>) -> Self {
        Self { reader }
    }
}

impl UseCase for FindDocuments {
    const NAME: &'static str = "FindDocuments";
    type Args = FindDocumentsArgs;
    type Output = Page<DocumentSummary>;

    fn run(&self, ctx: &RequestContext, args: FindDocumentsArgs) -> AppResult<Page<DocumentSummary>> {
        let FindDocumentsArgs { query, options } = args;
        ctx.cancellation.check()?;
        if !options.has_valid_limit() {
            return Err(AppError::new(ErrorName::RequestInvalid).with_detail(format!("limit {:?} is out of range", options.limit)));
        }
        let words = NameQuery::new(&query);
        let page = self.reader.list_named(options, &|title, file_name| words.is_in(title) || words.is_in(file_name))?;
        info!(service = Self::NAME, request_id = %ctx.request_id, query_chars = query.chars().count(), items = page.items.len(), total = page.total, limit = page.limit, offset = page.offset, "documents found");
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use lectrice_domain::Clock;

    use super::*;
    use crate::documents::fakes::Library;

    fn found(library: &Library, query: &str) -> Vec<String> {
        let args = FindDocumentsArgs { query: query.into(), options: ListOptions::default() };
        let page = FindDocuments::new(library.reader()).run(&RequestContext::new("test"), args).unwrap();
        assert_eq!(page.total, page.items.len());
        page.items.into_iter().map(|item| item.title).collect()
    }

    /// The fake book is called "Fake Book" and its file "book.pdf".
    #[test]
    fn a_book_is_found_by_its_shown_name_and_its_file() {
        let library = Library::new(1);
        let id = library.add_book();
        for query in ["fake", "BOOK.pdf", "", "  "] {
            assert_eq!(found(&library, query), ["Fake Book"], "{query:?}");
        }
        assert!(found(&library, "tides").is_empty());

        library.writer().set_custom_title(&id, Some("Ebb and \u{201e}Tides\u{201c}")).unwrap();
        assert_eq!(found(&library, "\"tides\"").len(), 1);
        assert!(found(&library, "fake").is_empty(), "the name that is not shown any more");
        library.writer().set_removed(&id, Some(library.clock.now())).unwrap();
        assert!(found(&library, "").is_empty());
    }

    #[test]
    fn a_limit_out_of_range_and_a_search_given_up_are_refused() {
        let library = Library::new(1);
        let service = FindDocuments::new(library.reader());
        let ctx = RequestContext::new("test");
        let args = FindDocumentsArgs { query: "a".into(), options: ListOptions { limit: Some(ListOptions::MAX_LIMIT + 1), offset: None } };
        assert_eq!(service.run(&ctx, args.clone()).unwrap_err().primary(), ErrorName::RequestInvalid);
        ctx.cancellation.cancel();
        assert_eq!(service.run(&ctx, args).unwrap_err().primary(), ErrorName::RequestCancelled);
    }
}
