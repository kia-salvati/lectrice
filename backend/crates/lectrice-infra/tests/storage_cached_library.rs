use std::fs;
use std::sync::Arc;

use lectrice_domain::{Block, BlockKind, Document, DocumentId, DocumentMeta, DocumentReader, DocumentWriter, ErrorName, Sentence, SentenceId, Timestamp};
use lectrice_infra::{CachedLibrary, FsDocumentRepository};
use tempfile::TempDir;

const PDF_BYTES: &[u8] = b"%PDF-1.7 fake";

fn id_for(n: u8) -> DocumentId {
    DocumentId::parse(&format!("{n:064x}")).unwrap()
}

fn document(id: DocumentId, title: &str) -> Document {
    let sentence = Sentence { id: SentenceId(0), text: "One.".into(), page_index: 1, speech_text: None };
    let block =
        Block { id: 0, kind: BlockKind::Paragraph, level: None, page_index: 1, spoken: true, text: None, sentences: vec![sentence], cue: None, image: None };
    Document {
        id,
        title: title.into(),
        source_file_name: "a.pdf".into(),
        page_count: 1,
        cleaner_version: 1,
        pages: Vec::new(),
        toc: Vec::new(),
        blocks: vec![block],
    }
}

fn meta() -> DocumentMeta {
    DocumentMeta::added(Timestamp::from_timestamp(1, 0).unwrap())
}

fn document_json(dir: &TempDir, id: &DocumentId) -> std::path::PathBuf {
    dir.path().join("library").join(id.as_str()).join("document.json")
}

#[test]
fn a_found_document_is_served_from_memory() {
    let dir = TempDir::new().unwrap();
    let library = CachedLibrary::new(Arc::new(FsDocumentRepository::new(dir.path())), 2);
    let id = id_for(1);
    library.save(&document(id.clone(), "First"), PDF_BYTES, &meta()).unwrap();
    assert_eq!(library.find(&id).unwrap().unwrap().title, "First");

    fs::remove_file(document_json(&dir, &id)).unwrap();

    assert_eq!(library.find(&id).unwrap().unwrap().title, "First");
}

#[test]
fn saving_replaces_the_cached_copy() {
    let dir = TempDir::new().unwrap();
    let library = CachedLibrary::new(Arc::new(FsDocumentRepository::new(dir.path())), 2);
    let id = id_for(1);
    library.save(&document(id.clone(), "First"), PDF_BYTES, &meta()).unwrap();
    library.find(&id).unwrap();

    library.save(&document(id.clone(), "Re-cleaned"), PDF_BYTES, &meta()).unwrap();

    assert_eq!(library.find(&id).unwrap().unwrap().title, "Re-cleaned");
}

#[test]
fn only_the_most_recent_documents_are_kept() {
    let dir = TempDir::new().unwrap();
    let library = CachedLibrary::new(Arc::new(FsDocumentRepository::new(dir.path())), 1);
    let (first, second) = (id_for(1), id_for(2));
    library.save(&document(first.clone(), "First"), PDF_BYTES, &meta()).unwrap();
    library.save(&document(second.clone(), "Second"), PDF_BYTES, &meta()).unwrap();
    library.find(&first).unwrap();
    library.find(&second).unwrap();

    fs::remove_file(document_json(&dir, &first)).unwrap();
    fs::remove_file(document_json(&dir, &second)).unwrap();

    assert_eq!(library.find(&first).unwrap_err().primary(), ErrorName::DocumentDamaged, "it is read again, and its text is gone");
    assert_eq!(library.find(&second).unwrap().unwrap().title, "Second");
}

/// A removed or deleted document is not served from memory.
#[test]
fn removing_or_deleting_drops_the_cached_copy() {
    let dir = TempDir::new().unwrap();
    let library = CachedLibrary::new(Arc::new(FsDocumentRepository::new(dir.path())), 2);
    let id = id_for(1);
    library.save(&document(id.clone(), "First"), PDF_BYTES, &meta()).unwrap();
    assert!(library.find(&id).unwrap().is_some());

    library.set_removed(&id, Some(Timestamp::from_timestamp(2, 0).unwrap())).unwrap();
    assert!(library.find(&id).unwrap().is_none());

    library.set_removed(&id, None).unwrap();
    assert!(library.find(&id).unwrap().is_some());
    library.delete(&id).unwrap();
    assert!(library.find(&id).unwrap().is_none());
}

#[test]
fn a_shared_document_is_the_one_in_memory() {
    let dir = TempDir::new().unwrap();
    let library = CachedLibrary::new(Arc::new(FsDocumentRepository::new(dir.path())), 2);
    let id = id_for(1);
    library.save(&document(id.clone(), "First"), PDF_BYTES, &meta()).unwrap();

    let (first, second) = (library.find_shared(&id).unwrap().unwrap(), library.find_shared(&id).unwrap().unwrap());

    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(library.find(&id).unwrap().unwrap(), *first);
}

#[test]
fn a_new_name_is_seen_at_once() {
    let dir = TempDir::new().unwrap();
    let library = CachedLibrary::new(Arc::new(FsDocumentRepository::new(dir.path())), 2);
    let id = id_for(1);
    library.save(&document(id.clone(), "First"), PDF_BYTES, &meta()).unwrap();
    library.find(&id).unwrap();

    library.set_custom_title(&id, Some("Shore Birds")).unwrap();
    assert_eq!(library.find(&id).unwrap().unwrap().title, "Shore Birds");
    library
        .update_meta(&id, &mut |meta| {
            meta.custom_title = None;
            Ok(())
        })
        .unwrap();
    assert_eq!(library.find(&id).unwrap().unwrap().title, "First");
    assert_eq!(library.find_meta(&id).unwrap().unwrap().custom_title, None);
    assert!(library.open_original_pdf(&id).unwrap().is_some());
}
