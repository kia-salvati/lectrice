//! Places the person marked in a book, at most one per sentence, each with a note if they wrote one.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::clock::Timestamp;
use crate::error::{AppError, AppResult, ErrorName};
use crate::ids::SentenceId;
use crate::notes::{Choice, MAX_NOTE_CHARS, choose, clean_note, joined, says};

/// The most bookmarks one book keeps.
pub const MAX_BOOKMARKS: usize = 500;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub sentence_id: SentenceId,
    pub created_at: Timestamp,
    /// `None` shows the sentence's first words. The test builds before 0.5.0 called it `name`.
    #[serde(default, alias = "name", skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// When the note was last changed, where that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noted_at: Option<Timestamp>,
}

/// Never shows the note: it is private, and `Debug` ends up in logs.
impl fmt::Debug for Bookmark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bookmark")
            .field("sentence_id", &self.sentence_id)
            .field("created_at", &self.created_at)
            .field("note_chars", &self.note.as_ref().map(|note| note.chars().count()))
            .field("noted_at", &self.noted_at)
            .finish()
    }
}

impl Bookmark {
    /// One without a note.
    pub fn new(sentence_id: SentenceId, created_at: Timestamp) -> Self {
        Self { sentence_id, created_at, note: None, noted_at: None }
    }

    fn set_note(&mut self, note: Option<String>, now: Timestamp) {
        if self.note != note {
            self.noted_at = note.is_some().then_some(now);
            self.note = note;
        }
    }

    /// Whether its note is `note`, or was joined from it and others. None is always there.
    pub(crate) fn says(&self, note: Option<&str>) -> bool {
        note.is_none_or(|note| self.note.as_deref().is_some_and(|own| says(own, note)))
    }

    /// Takes the note of another copy of this bookmark when that was changed later.
    pub(crate) fn take_later_note(&mut self, other: Bookmark) -> Choice {
        let choice = choose((&other.note, other.noted_at), (&self.note, self.noted_at));
        if choice.takes_other {
            (self.note, self.noted_at) = (other.note, other.noted_at);
        }
        choice
    }

    /// Makes one bookmark of this one and another that came to the same sentence, with the note of the older one first. Gives the other back
    /// when both notes together are too long for one.
    pub(crate) fn join(&mut self, other: Bookmark) -> Option<Bookmark> {
        let (older, newer) = if other.created_at < self.created_at { (&other, &*self) } else { (&*self, &other) };
        let note = match (&older.note, &newer.note) {
            (Some(first), Some(second)) if says(first, second) => older.note.clone(),
            (Some(first), Some(second)) if says(second, first) => newer.note.clone(),
            (Some(first), Some(second)) => match joined(first, second) {
                Some(both) => Some(both),
                None => return Some(other),
            },
            (first, second) => first.as_ref().or(second.as_ref()).cloned(),
        };
        let created_at = older.created_at;
        (self.note, self.created_at, self.noted_at) = (note, created_at, self.noted_at.max(other.noted_at));
        None
    }
}

/// Marks the sentence and gives its bookmark the note `written`, as typed; one with nothing to see in it takes the note away. `None` only marks
/// the sentence and never touches a note: whoever does that may not know that there is one. Keeps the order of the book.
pub fn set_bookmark(bookmarks: &mut Vec<Bookmark>, sentence_id: SentenceId, written: Option<&str>, now: Timestamp) -> AppResult<Bookmark> {
    let index = match bookmarks.binary_search_by_key(&sentence_id, |bookmark| bookmark.sentence_id) {
        Ok(index) => index,
        Err(_) if bookmarks.len() >= MAX_BOOKMARKS => return Err(AppError::new(ErrorName::TooManyBookmarks)),
        Err(index) => {
            bookmarks.insert(index, Bookmark::new(sentence_id, now));
            index
        }
    };
    let bookmark = &mut bookmarks[index];
    if let Some(written) = written {
        bookmark.set_note(clean_note(written, MAX_NOTE_CHARS), now);
    }
    Ok(bookmark.clone())
}

/// The bookmarks in the order of the book, those at one sentence made into one, the older first. The second list has those whose note had
/// no room in the one of their sentence.
pub(crate) fn one_per_sentence(mut bookmarks: Vec<Bookmark>) -> (Vec<Bookmark>, Vec<Bookmark>) {
    bookmarks.sort_by_key(|bookmark| (bookmark.sentence_id, bookmark.created_at));
    let mut kept: Vec<Bookmark> = Vec::with_capacity(bookmarks.len());
    let mut crowded_out = Vec::new();
    for bookmark in bookmarks {
        match kept.last_mut().filter(|last| last.sentence_id == bookmark.sentence_id) {
            Some(last) => crowded_out.extend(last.join(bookmark)),
            None => kept.push(bookmark),
        }
    }
    (kept, crowded_out)
}

/// The sentence nearest to `wanted` without a bookmark, the later of two. `None` when every sentence of the book has one.
pub(crate) fn nearest_free(taken: &BTreeSet<SentenceId>, wanted: SentenceId, sentence_count: u32) -> Option<SentenceId> {
    let beside = (0..sentence_count).flat_map(|distance| [wanted.0.checked_add(distance), wanted.0.checked_sub(distance)]);
    beside.flatten().filter(|id| *id < sentence_count).map(SentenceId).find(|id| !taken.contains(id))
}

/// The bookmarks in a new cleaning of `sentence_count` sentences, where `moved` gives the new id of an old sentence. No place and no note is
/// ever lost: one before the first text goes to the first sentence, one past the end to the last, and one whose note has no room beside
/// another's to the nearest sentence that is free.
pub fn move_bookmarks(bookmarks: &[Bookmark], sentence_count: u32, moved: &dyn Fn(SentenceId) -> Option<SentenceId>) -> Vec<Bookmark> {
    let last = sentence_count.saturating_sub(1);
    let placed = bookmarks.iter().map(|bookmark| {
        let sentence_id = SentenceId(moved(bookmark.sentence_id).map_or(0, |id| id.0.min(last)));
        Bookmark { sentence_id, ..bookmark.clone() }
    });
    let (mut kept, crowded_out) = one_per_sentence(placed.collect());
    let mut taken: BTreeSet<SentenceId> = kept.iter().map(|bookmark| bookmark.sentence_id).collect();
    for bookmark in crowded_out {
        if let Some(sentence_id) = nearest_free(&taken, bookmark.sentence_id, sentence_count) {
            taken.insert(sentence_id);
            kept.push(Bookmark { sentence_id, ..bookmark });
        }
    }
    kept.sort_by_key(|bookmark| bookmark.sentence_id);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_timestamp(seconds, 0).unwrap()
    }

    /// Its note is as old as the bookmark.
    fn bookmark(sentence: u32, seconds: i64, note: Option<&str>) -> Bookmark {
        Bookmark { note: note.map(String::from), noted_at: note.map(|_| at(seconds)), ..Bookmark::new(SentenceId(sentence), at(seconds)) }
    }

    fn noted(at_seconds: i64, bookmark: Bookmark) -> Bookmark {
        Bookmark { noted_at: Some(at(at_seconds)), ..bookmark }
    }

    #[test]
    fn a_sentence_has_one_bookmark_that_keeps_its_age_when_its_note_changes() {
        let mut bookmarks = Vec::new();
        for sentence in [7, 2, 5] {
            set_bookmark(&mut bookmarks, SentenceId(sentence), None, at(10)).unwrap();
        }
        let mut set = |written: Option<&str>, now| set_bookmark(&mut bookmarks, SentenceId(5), written, at(now)).unwrap();
        assert_eq!(set(Some(" Tides\n"), 99), noted(99, bookmark(5, 10, Some("Tides"))));
        assert_eq!(set(Some("Tides"), 200).noted_at, Some(at(99)), "nothing changed");
        assert_eq!(set(Some("Ebb"), 300).noted_at, Some(at(300)));
        assert_eq!(set(None, 350), noted(300, bookmark(5, 10, Some("Ebb"))), "marked once more, it keeps its note");
        assert_eq!(set(Some(" \n"), 400), bookmark(5, 10, None), "its first words again");
        assert_eq!(bookmarks, [2, 5, 7].map(|sentence| bookmark(sentence, 10, None)));
    }

    #[test]
    fn a_full_book_takes_no_more_but_still_takes_notes() {
        let mut bookmarks = Vec::new();
        for sentence in 0..500 {
            set_bookmark(&mut bookmarks, SentenceId(sentence), None, at(1)).unwrap();
        }
        assert_eq!(set_bookmark(&mut bookmarks, SentenceId(500), None, at(1)).unwrap_err().primary(), ErrorName::TooManyBookmarks);
        assert!(set_bookmark(&mut bookmarks, SentenceId(499), Some("Last"), at(1)).is_ok());
        assert_eq!(bookmarks.len(), 500);
    }

    #[test]
    fn a_note_is_saved_as_note_and_the_name_of_a_test_build_becomes_one() {
        let saved = serde_json::to_value(noted(99, bookmark(5, 10, Some("a\nb")))).unwrap();
        assert_eq!(saved, serde_json::json!({ "sentenceId": 5, "createdAt": "1970-01-01T00:00:10Z", "note": "a\nb", "notedAt": "1970-01-01T00:01:39Z" }));
        assert_eq!(serde_json::to_value(bookmark(5, 10, None)).unwrap(), serde_json::json!({ "sentenceId": 5, "createdAt": "1970-01-01T00:00:10Z" }));
        let read = |fields: &str| serde_json::from_str::<Bookmark>(&format!(r#"{{ "sentenceId": 5, "createdAt": "1970-01-01T00:00:10Z"{fields} }}"#));
        assert_eq!(read(r#", "name": "Tides""#).unwrap(), Bookmark { noted_at: None, ..bookmark(5, 10, Some("Tides")) });
        for without in ["", r#", "name": null"#, r#", "note": null, "notedAt": null"#, r#", "newer": [1]"#] {
            assert_eq!(read(without).unwrap(), bookmark(5, 10, None), "{without}");
        }
        assert!(read(r#", "name": "secret", "note": "secret""#).is_err_and(|error| !error.to_string().contains("secret")));
    }

    #[test]
    fn debug_never_shows_the_note() {
        let shown = format!("{:?}", [bookmark(5, 10, Some("secret 🐦"))]);
        assert!(!shown.contains("secret") && shown.contains("note_chars: Some(8)"), "{shown}");
    }

    #[test]
    fn at_one_sentence_the_notes_are_joined_and_the_oldest_date_stays() {
        let one = |bookmarks: &[Bookmark]| {
            let (kept, crowded_out) = one_per_sentence(bookmarks.to_vec());
            assert!(kept.len() == 1 && crowded_out.is_empty());
            kept[0].clone()
        };
        let (old, new) = (bookmark(3, 1, None), bookmark(3, 2, None));
        assert_eq!(one(&[new.clone(), old.clone()]), old);
        assert_eq!(one(&[bookmark(3, 9, Some("Tides")), new, old]), noted(9, bookmark(3, 1, Some("Tides"))));
        let (tides, ebb) = (bookmark(3, 5, Some("Tides")), noted(50, bookmark(3, 2, Some("Ebb"))));
        assert_eq!(one(&[tides.clone(), ebb.clone()]), noted(50, bookmark(3, 2, Some("Ebb\n\nTides"))));
        assert_eq!(one(&[tides.clone(), ebb.clone(), noted(90, bookmark(3, 7, Some("Ebb")))]), noted(90, bookmark(3, 2, Some("Ebb\n\nTides"))));
        let of_a_test_build = Bookmark { noted_at: None, ..tides };
        assert_eq!(one(&[of_a_test_build.clone(), of_a_test_build.clone()]), of_a_test_build);
    }

    #[test]
    fn moving_never_loses_a_place() {
        let old = [bookmark(1, 1, None), bookmark(4, 2, Some("Tides")), bookmark(8, 3, None), bookmark(9, 4, None)];
        let moved = move_bookmarks(&old, 6, &|id| match id.0 {
            1 => None,
            4 => Some(SentenceId(2)),
            _ => Some(id),
        });
        assert_eq!(moved, [bookmark(0, 1, None), bookmark(2, 2, Some("Tides")), bookmark(5, 3, None)]);
    }

    /// Whatever the new cleaning joins, every letter that was written is still there.
    #[test]
    fn moving_never_loses_a_note() {
        let long = |letter: &str| letter.repeat(MAX_NOTE_CHARS - 10);
        let old = [bookmark(1, 1, Some(&long("a"))), bookmark(2, 2, Some(&long("b"))), bookmark(3, 3, Some("short")), bookmark(4, 4, None)];
        let to = |targets: [u32; 5]| move |id: SentenceId| Some(SentenceId(targets[id.0 as usize]));
        let with_short = format!("{}\n\nshort", long("a"));
        assert_eq!(
            move_bookmarks(&old, 9, &to([0, 5, 5, 5, 6])),
            [bookmark(4, 2, Some(&long("b"))), noted(3, bookmark(5, 1, Some(&with_short))), bookmark(6, 4, None)],
            "the nearest free sentence"
        );
        let at_the_end = move_bookmarks(&old, 3, &to([2; 5]));
        assert_eq!(at_the_end.iter().map(|mark| mark.sentence_id.0).collect::<Vec<_>>(), [1, 2]);
        assert_eq!((at_the_end[0].note.as_deref(), at_the_end[1].note.as_deref()), (Some(long("b").as_str()), Some(with_short.as_str())));

        let many: Vec<Bookmark> = (0..500).map(|id| bookmark(id, i64::from(id), Some(&format!("{id} {}", long("n"))))).collect();
        let started = std::time::Instant::now();
        let moved = move_bookmarks(&many, 100_000, &|_| Some(SentenceId(50_000)));
        assert!(moved.is_sorted_by(|a, b| a.sentence_id < b.sentence_id) && started.elapsed() < std::time::Duration::from_secs(5));
        let notes: BTreeSet<_> = moved.iter().map(|mark| mark.note.clone()).collect();
        assert_eq!(notes, many.iter().map(|mark| mark.note.clone()).collect());
        assert!(move_bookmarks(&many, 0, &|_| None).len() == 1, "a book without text has no room, and nothing breaks");
    }
}
