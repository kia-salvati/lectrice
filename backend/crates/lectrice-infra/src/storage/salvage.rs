//! What can still be read of a damaged `meta.json`: every field on its own, up to the place where the file is no JSON any more.

use std::fmt;

use lectrice_domain::{Bookmark, DocumentMeta, MAX_BOOK_NAME_CHARS, MAX_BOOKMARKS, SentenceId, Timestamp, checked_note, clean_name};
use serde::Deserializer;
use serde::de::{DeserializeOwned, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::value::RawValue;

pub(super) struct Salvaged {
    pub meta: DocumentMeta,
    /// The PDF's own title.
    pub title: Option<String>,
    pub source_file_name: Option<String>,
    /// The text that the bookkeeping belongs to, if that was still waiting for its place.
    pub next_text: Option<String>,
}

/// Nothing in it is later than `now`, which also stands for times that are lost.
pub(super) fn salvage(bytes: &[u8], now: Timestamp) -> Salvaged {
    let mut salvaged = Salvaged { meta: DocumentMeta::added(now), title: None, source_file_name: None, next_text: None };
    // An error only says where the reading ended.
    let _ = Fields(&mut salvaged).deserialize(&mut serde_json::Deserializer::from_slice(bytes));
    let found = &mut salvaged.meta;
    if found.last_sentence_id.is_none() {
        found.listened_at = None;
    }
    for time in [&mut found.added_at, &mut found.last_opened_at].into_iter().chain(&mut found.listened_at) {
        *time = (*time).min(now);
    }
    for name in [&mut found.custom_title, &mut salvaged.title, &mut salvaged.source_file_name] {
        *name = name.take().and_then(|name| clean_name(&name, MAX_BOOK_NAME_CHARS));
    }
    for mark in &mut found.bookmarks {
        mark.created_at = mark.created_at.min(now);
        (mark.note, mark.noted_at) = checked_note(mark.note.take(), mark.noted_at, now);
    }
    salvaged
}

struct Fields<'a>(&'a mut Salvaged);

impl<'de> DeserializeSeed<'de> for Fields<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Fields<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the bookkeeping of a document")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<(), A::Error> {
        let Salvaged { meta, title: pdf_title, source_file_name, next_text } = self.0;
        while let Some(name) = fields.next_key::<String>()? {
            match name.as_str() {
                "addedAt" => keep(&mut fields, |time| meta.added_at = time)?,
                "lastOpenedAt" => keep(&mut fields, |time| meta.last_opened_at = time)?,
                "lastSentenceId" => keep(&mut fields, |sentence: SentenceId| meta.last_sentence_id = Some(sentence))?,
                "listenedAt" => keep(&mut fields, |time| meta.listened_at = Some(time))?,
                "title" => keep(&mut fields, |title| *pdf_title = Some(title))?,
                "customTitle" => keep(&mut fields, |title| meta.custom_title = Some(title))?,
                "sourceFileName" => keep(&mut fields, |name| *source_file_name = Some(name))?,
                "nextText" => keep(&mut fields, |hash| *next_text = Some(hash))?,
                "bookmarks" => fields.next_value_seed(Bookmarks(&mut meta.bookmarks))?,
                _ => drop(fields.next_value::<IgnoredAny>()?),
            }
        }
        Ok(())
    }
}

/// A value of another type than it should have costs only itself.
fn keep<'de, A: MapAccess<'de>, T: DeserializeOwned>(fields: &mut A, set: impl FnOnce(T)) -> Result<(), A::Error> {
    let value = fields.next_value::<Box<RawValue>>()?;
    if let Ok(value) = serde_json::from_str(value.get()) {
        set(value);
    }
    Ok(())
}

/// Keeps those before the place where the file breaks off.
struct Bookmarks<'a>(&'a mut Vec<Bookmark>);

impl<'de> DeserializeSeed<'de> for Bookmarks<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Bookmarks<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list of bookmarks")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        while let Some(item) = items.next_element::<Box<RawValue>>()? {
            if self.0.len() < MAX_BOOKMARKS {
                self.0.extend(serde_json::from_str::<Bookmark>(item.get()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &str = r#"{"addedAt":"1970-01-01T00:00:10Z","lastOpenedAt":"1970-01-01T00:00:20Z","lastSentenceId":7,"listenedAt":"1970-01-01T00:00:15Z","title":"T","customTitle":"Shore Birds","bookmarks":[{"sentenceId":2,"createdAt":"1970-01-01T00:00:12Z","note":"Ebb\nTides","notedAt":"1970-01-01T00:00:14Z"},{"sentenceId":4,"createdAt":"1970-01-01T00:00:13Z","name":null}],"sourceFileName":"t.pdf"}"#;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_timestamp(seconds, 0).unwrap()
    }

    fn salvage(bytes: &[u8], now: Timestamp) -> DocumentMeta {
        super::salvage(bytes, now).meta
    }

    #[test]
    fn what_the_book_was_called_is_found_up_to_the_break() {
        let names = |file: &str| {
            let found = super::salvage(file.as_bytes(), at(100));
            (found.title, found.source_file_name)
        };
        assert_eq!(names(WHOLE), (Some("T".into()), Some("t.pdf".into())));
        assert_eq!(names(&WHOLE[..WHOLE.find("customTitle").unwrap()]), (Some("T".into()), None));
        assert_eq!(names(r#"{"title":3,"sourceFileName":" a\u202eb.pdf "}"#), (None, Some("ab.pdf".into())));
    }

    #[test]
    fn a_file_that_breaks_off_gives_what_is_before_that() {
        let whole = salvage(WHOLE.as_bytes(), at(100));
        assert_eq!((whole.added_at, whole.last_opened_at, whole.last_sentence_id, whole.listened_at), (at(10), at(20), Some(SentenceId(7)), Some(at(15))));
        assert_eq!((whole.custom_title.as_deref(), whole.bookmarks.len()), (Some("Shore Birds"), 2));

        let until = |mark: &str| salvage(&WHOLE.as_bytes()[..WHOLE.find(mark).unwrap()], at(100));
        assert_eq!(whole.bookmarks[0].note.as_deref(), Some("Ebb\nTides"));
        let of_a_test_build = WHOLE.replace(r#""note":"Ebb\nTides","notedAt":"1970-01-01T00:00:14Z""#, r#""name":"Tides""#);
        assert_eq!(salvage(of_a_test_build.as_bytes(), at(100)).bookmarks[0].note.as_deref(), Some("Tides"));

        assert_eq!(until("Tides").bookmarks.len(), 0);
        assert_eq!((until("null").bookmarks.as_slice(), until("null").custom_title.as_deref()), (&whole.bookmarks[..1], Some("Shore Birds")));
        assert_eq!((until("customTitle").last_sentence_id, until("customTitle").custom_title), (Some(SentenceId(7)), None));
        for length in 0..WHOLE.len() {
            let mut torn = WHOLE.as_bytes()[..length].to_vec();
            torn.resize(WHOLE.len(), 0);
            let found = salvage(&torn, at(100));
            assert!(found.bookmarks.iter().all(|mark| whole.bookmarks.contains(mark)) && found.last_sentence_id.is_none_or(|id| id.0 == 7));
        }
    }

    #[test]
    fn a_wrong_value_costs_only_itself() {
        let odd = r#"{"addedAt":"9999-01-01T00:00:00Z","lastOpenedAt":5,"lastSentenceId":-1,"listenedAt":"1970-01-01T00:00:15Z","customTitle":"a\u202eb","bookmarks":[7,{"sentenceId":2,"createdAt":"9999-01-01T00:00:00Z","note":"\u200b","notedAt":"9999-01-01T00:00:00Z"},{"sentenceId":3,"createdAt":"1970-01-01T00:00:09Z","name":"Tides","note":"both"},{"sentenceId":4,"createdAt":"1970-01-01T00:00:09Z","note":" a\u202eb\r\n","notedAt":"9999-01-01T00:00:00Z"},{"sentenceId":5,"createdAt":"1970-01-01T00:00:09Z","note":7}]}"#;
        let found = salvage(odd.as_bytes(), at(100));
        assert_eq!((found.added_at, found.last_opened_at, found.last_sentence_id, found.listened_at), (at(100), at(100), None, None));
        assert_eq!(
            (found.custom_title.as_deref(), &found.bookmarks),
            (
                Some("ab"),
                &vec![
                    Bookmark::new(SentenceId(2), at(100)),
                    Bookmark { note: Some("ab".into()), noted_at: Some(at(100)), ..Bookmark::new(SentenceId(4), at(9)) }
                ]
            )
        );
        for nothing in [&b""[..], b"\0\0\0\0", b"[1]", b"{\"title\"", b"\xff\xfe"] {
            assert!(salvage(nothing, at(100)) == DocumentMeta::added(at(100)));
        }
    }
}
