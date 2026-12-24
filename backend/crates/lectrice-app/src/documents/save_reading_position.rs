use std::sync::Arc;

use lectrice_domain::{AppResult, Clock, DocumentId, DocumentReader, DocumentWriter, SentenceId};
use tracing::info;

use super::at_sentence::change_at_sentence;
use crate::{RequestContext, UseCase};

#[derive(Debug, Clone)]
pub struct SaveReadingPositionArgs {
    pub id: DocumentId,
    pub sentence_id: SentenceId,
    /// Whether the sentence was being read aloud. `false`: the person moved there.
    pub listened: bool,
}

/// Remembers the last sentence heard, for "continue" and the progress in recent documents, and when it was heard.
pub struct SaveReadingPosition {
    reader: Arc<dyn DocumentReader>,
    writer: Arc<dyn DocumentWriter>,
    clock: Arc<dyn Clock>,
}

impl SaveReadingPosition {
    pub fn new(reader: Arc<dyn DocumentReader>, writer: Arc<dyn DocumentWriter>, clock: Arc<dyn Clock>) -> Self {
        Self { reader, writer, clock }
    }
}

impl UseCase for SaveReadingPosition {
    const NAME: &'static str = "SaveReadingPosition";
    type Args = SaveReadingPositionArgs;
    type Output = ();

    fn run(&self, ctx: &RequestContext, args: SaveReadingPositionArgs) -> AppResult<()> {
        let SaveReadingPositionArgs { id, sentence_id, listened } = args;
        info!(service = Self::NAME, request_id = %ctx.request_id, doc_id = %id, sentence_id = sentence_id.0, listened, "saving reading position");

        let listened_at = listened.then(|| self.clock.now());
        change_at_sentence(self.reader.as_ref(), self.writer.as_ref(), &id, sentence_id, &mut |meta, sentence_id| {
            (meta.last_sentence_id, meta.listened_at) = (Some(sentence_id), listened_at);
            Ok(())
        })?;
        info!(service = Self::NAME, doc_id = %id, sentence_id = sentence_id.0, "reading position saved");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lectrice_domain::ErrorName;

    use super::*;
    use crate::documents::fakes::{Library, at, id_for};

    fn save(library: &Library, id: DocumentId, sentence_id: u32) -> AppResult<()> {
        save_place(library, id, sentence_id, false)
    }

    fn save_place(library: &Library, id: DocumentId, sentence_id: u32, listened: bool) -> AppResult<()> {
        let service = SaveReadingPosition::new(library.reader(), library.writer(), library.clock());
        service.run(&RequestContext::new("test"), SaveReadingPositionArgs { id, sentence_id: SentenceId(sentence_id), listened })
    }

    #[test]
    fn a_place_says_when_it_was_listened_to_until_the_person_moves() {
        let library = Library::new(1);
        let id = library.add_book();
        let place = || library.store.summary(&id).map(|summary| (summary.last_sentence_id, summary.listened_at)).unwrap();
        library.clock.set(at(700));

        save_place(&library, id.clone(), 2, true).unwrap();
        assert_eq!(place(), (Some(SentenceId(2)), Some(at(700))));
        library.clock.set(at(800));
        save_place(&library, id.clone(), 4, false).unwrap();
        assert_eq!(place(), (Some(SentenceId(4)), None));
        save_place(&library, id.clone(), 4, true).unwrap();
        assert_eq!(place(), (Some(SentenceId(4)), Some(at(800))), "the same sentence, now heard");
    }

    #[test]
    fn saves_an_existing_sentence() {
        let library = Library::new(1);
        let id = library.add_book();

        save(&library, id.clone(), 4).unwrap();

        assert_eq!(library.store.summary(&id).unwrap().last_sentence_id, Some(SentenceId(4)));
    }

    #[test]
    fn unknown_sentence_is_sentence_not_found() {
        let library = Library::new(1);
        let id = library.add_book();

        let error = save(&library, id.clone(), 5).unwrap_err();

        assert_eq!(error.primary(), ErrorName::SentenceNotFound);
        assert_eq!(library.store.summary(&id).unwrap().last_sentence_id, None);
    }

    #[test]
    fn unknown_document_is_document_not_found() {
        let library = Library::new(1);

        assert_eq!(save(&library, id_for(9), 0).unwrap_err().primary(), ErrorName::DocumentNotFound);
    }
}
