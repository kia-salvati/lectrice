use lectrice_domain::{AppError, AppResult, DocumentId, DocumentMeta, DocumentReader, DocumentWriter, ErrorName, PlaceFinder, SentenceId};

use super::relocate::relocate;

/// Changes the bookkeeping at a sentence of the document as it is now. When the document is cleaned again just then, `change` gets the
/// number that the sentence has by the time it is written.
pub(crate) fn change_at_sentence(
    reader: &dyn DocumentReader,
    writer: &dyn DocumentWriter,
    id: &DocumentId,
    sentence_id: SentenceId,
    change: &mut dyn FnMut(&mut DocumentMeta, SentenceId) -> AppResult<()>,
) -> AppResult<()> {
    let find = || reader.find_shared(id)?.ok_or_else(|| AppError::new(ErrorName::DocumentNotFound));
    let document = find()?;
    // Sentence ids run from 0 without gaps, so the count is enough to check one exists.
    let sentence_count = document.sentence_count();
    if sentence_id.0 >= sentence_count {
        return Err(AppError::new(ErrorName::SentenceNotFound).with_detail(format!("sentence {sentence_id} of {sentence_count}")));
    }
    if writer.update_meta_of(id, document.cleaner_version, &mut |meta| change(meta, sentence_id))? {
        return Ok(());
    }
    let cleaned = find()?;
    let moved = relocate(&PlaceFinder::new(&document), &PlaceFinder::new(&cleaned), sentence_id).unwrap_or(SentenceId(0));
    // It takes minutes until a book can be cleaned once more.
    writer.update_meta(id, &mut |meta| change(meta, moved))
}
