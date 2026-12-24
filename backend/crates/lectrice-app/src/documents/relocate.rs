//! Keeps the reading position and the bookmarks when a document is cleaned again and its sentences get new ids.

use lectrice_domain::{PlaceFinder, SentenceId};

/// Where sentence `id` of the document of `old` is in that of `new`.
pub(crate) fn relocate(old: &PlaceFinder<'_>, new: &PlaceFinder<'_>, id: SentenceId) -> Option<SentenceId> {
    old.anchor(id).and_then(|anchor| new.locate(&anchor))
}

#[cfg(test)]
mod tests {
    use lectrice_domain::{Block, BlockKind, Document, Sentence};

    use super::*;
    use crate::documents::fakes::id_for;

    fn document(sentences: &[(&str, u32)]) -> Document {
        let blocks = sentences.iter().zip(0..).map(|((text, page_index), id)| Block {
            id,
            kind: BlockKind::Paragraph,
            level: None,
            page_index: *page_index,
            spoken: true,
            text: None,
            sentences: vec![Sentence { id: SentenceId(id), text: (*text).into(), page_index: *page_index, speech_text: None }],
            cue: None,
            image: None,
        });
        Document {
            id: id_for(1),
            title: "T".into(),
            source_file_name: "t.pdf".into(),
            page_count: 9,
            cleaner_version: 1,
            pages: Vec::new(),
            toc: Vec::new(),
            blocks: blocks.collect(),
        }
    }

    #[test]
    fn the_position_follows_its_sentence_then_its_page() {
        let old = document(&[("Label", 1), ("Refrain.", 1), ("Story.", 2), ("Refrain.", 3), ("Gone.", 3), ("Lost.", 6)]);
        let new = document(&[("Refrain.", 1), ("Story.", 2), ("Refrain.", 3), ("New.", 5)]);
        let moved = |id| relocate(&PlaceFinder::new(&old), &PlaceFinder::new(&new), SentenceId(id)).map(|id| id.0);
        assert_eq!([moved(1), moved(2), moved(3)], [Some(0), Some(1), Some(2)]);
        assert_eq!(moved(4), Some(2), "its text is gone, so the start of page 3");
        assert_eq!(moved(5), Some(3), "its page is gone, so the text before it");
        assert_eq!(moved(99), None);
    }
}
