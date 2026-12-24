//! What a backup holds, what is believed of one that was read, and how it joins what is already here. A backup file can come from
//! anywhere, so everything in it is a claim until it was checked. Reading and writing the file is done elsewhere.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Error as _, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::audiobook::is_plain_id;
use crate::bookmarks::{Bookmark, MAX_BOOKMARKS, nearest_free};
use crate::clock::Timestamp;
use crate::document::{Document, DocumentMeta};
use crate::export::ExportSpeed;
use crate::ids::{DocumentId, SentenceId};
use crate::names::{MAX_BOOK_NAME_CHARS, clean_name};
use crate::notes::{Choice, checked_note, choose};
use crate::places::{PlaceAnchor, PlaceFinder, Surroundings};

pub const MAX_BACKUP_BOOKS: usize = 5_000;
/// All books that wait for their PDF together; with this many a backup of them stays under its size limit.
const MAX_WAITING_BOOKMARKS: usize = 20_000;
/// The same for the characters of their notes.
const MAX_WAITING_NOTE_CHARS: usize = 500_000;
const MAX_APP_VERSION_CHARS: usize = 40;
/// Pixels; each device rounds to a size of its own.
const TEXT_SIZES: std::ops::RangeInclusive<u32> = 8..=100;
const THEMES: [&str; 4] = ["system", "light", "dark", "black"];

#[derive(Clone, PartialEq, Eq)]
pub struct Backup {
    pub created_at: Timestamp,
    pub app: BackupApp,
    pub settings: BackupSettings,
    pub books: Vec<BackupBook>,
}

/// The app that made the backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupApp {
    pub kind: BackupDevice,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupDevice {
    Desktop,
    Android,
    #[serde(other)]
    Other,
}

/// The settings the shells keep. What a device doesn't have, or a backup doesn't say, is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_percent: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_skipped: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_footnotes: Option<bool>,
    /// In pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_size: Option<u32>,
    /// `system`, `light`, `dark` or `black`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_back: Option<bool>,
    /// Whether the computer stays awake while a book plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stay_awake: Option<bool>,
    /// Whether single letters are keys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_keys: Option<bool>,
}

impl BackupSettings {
    /// The speed is a step there is, the text size is one that can be read, and the voice and the theme are names. Whether this device has
    /// that voice is for the shell to see.
    pub fn checked(self) -> Self {
        Self {
            voice_id: self.voice_id.filter(|id| is_plain_id(id)),
            speed_percent: self.speed_percent.map(|percent| u32::from(ExportSpeed::nearest(percent).percent())),
            text_size: self.text_size.map(|size| size.clamp(*TEXT_SIZES.start(), *TEXT_SIZES.end())),
            theme: self.theme.filter(|theme| THEMES.contains(&theme.as_str())),
            ..self
        }
    }
}

/// One book: known by its PDF, never by its title.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBook {
    pub id: DocumentId,
    pub title: String,
    /// Whether the person gave it that title.
    #[serde(default)]
    pub custom_title: bool,
    pub last_opened_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<BackupPlace>,
    #[serde(default, deserialize_with = "bounded::<_, _, MAX_BOOKMARKS>")]
    pub bookmarks: Vec<BackupBookmark>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "PlaceFields", into = "PlaceFields")]
pub struct BackupPlace {
    pub anchor: PlaceAnchor,
    pub listened_at: Option<Timestamp>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BookmarkFields", into = "BookmarkFields")]
pub struct BackupBookmark {
    pub anchor: PlaceAnchor,
    pub created_at: Timestamp,
    pub note: Option<String>,
    pub noted_at: Option<Timestamp>,
}

/// A place as the file has it. The anchor's fields are written out, not flattened: to flatten, serde holds all the fields it doesn't know in
/// memory, many times as large as the file.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaceFields {
    sentence_id: SentenceId,
    page_index: u32,
    text_hash: String,
    cleaner_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    around: Option<Surroundings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    listened_at: Option<Timestamp>,
}

impl From<PlaceFields> for BackupPlace {
    fn from(fields: PlaceFields) -> Self {
        let PlaceFields { sentence_id, page_index, text_hash, cleaner_version, around, listened_at } = fields;
        Self { anchor: PlaceAnchor { sentence_id, page_index, text_hash, cleaner_version, around }, listened_at }
    }
}

impl From<BackupPlace> for PlaceFields {
    fn from(place: BackupPlace) -> Self {
        let PlaceAnchor { sentence_id, page_index, text_hash, cleaner_version, around } = place.anchor;
        Self { sentence_id, page_index, text_hash, cleaner_version, around, listened_at: place.listened_at }
    }
}

/// A bookmark as the file has it; see [`PlaceFields`].
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookmarkFields {
    sentence_id: SentenceId,
    page_index: u32,
    text_hash: String,
    cleaner_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    around: Option<Surroundings>,
    created_at: Timestamp,
    /// The test builds before 0.5.0 called it `name`.
    #[serde(default, alias = "name", skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    noted_at: Option<Timestamp>,
}

impl From<BookmarkFields> for BackupBookmark {
    fn from(fields: BookmarkFields) -> Self {
        let BookmarkFields { sentence_id, page_index, text_hash, cleaner_version, around, created_at, note, noted_at } = fields;
        Self { anchor: PlaceAnchor { sentence_id, page_index, text_hash, cleaner_version, around }, created_at, note, noted_at }
    }
}

impl From<BackupBookmark> for BookmarkFields {
    fn from(mark: BackupBookmark) -> Self {
        let BackupBookmark { anchor, created_at, note, noted_at } = mark;
        let PlaceAnchor { sentence_id, page_index, text_hash, cleaner_version, around } = anchor;
        Self { sentence_id, page_index, text_hash, cleaner_version, around, created_at, note, noted_at }
    }
}

/// What joining a book with its backup came to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Joined {
    /// The backup has a newer place, which was not taken because the book is open.
    pub kept_place: bool,
    /// Bookmarks for which the book had no room.
    pub bookmarks_left_out: usize,
    pub notes_dropped: NotesDropped,
}

/// Notes that are gone because their bookmark has a different one here and in the backup, and keeps only one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NotesDropped {
    /// They were here, and the ones of the backup were changed later.
    pub from_here: usize,
    pub from_backup: usize,
}

impl NotesDropped {
    fn count(&mut self, choice: &Choice) {
        *(if choice.takes_other { &mut self.from_here } else { &mut self.from_backup }) += usize::from(choice.drops_one);
    }
}

impl BackupBook {
    /// `document` is only needed for a book with a place or bookmarks; without it they are left out.
    pub fn new(id: DocumentId, shown_title: String, meta: &DocumentMeta, document: Option<&Document>) -> Self {
        let places = document.map(PlaceFinder::new);
        Self::with_anchors(id, shown_title, meta, |id| places.as_ref().and_then(|places| places.anchor(id)))
    }

    /// The same without the book's text, which is much to read: `known` is the book in an earlier backup, and a sentence of the same
    /// cleaning has the same anchor. `None` when the book has a place that isn't in there.
    pub fn from_known(known: &Self, shown_title: String, meta: &DocumentMeta, cleaner_version: u32) -> Option<Self> {
        let of_book = known.place.iter().map(|place| &place.anchor).chain(known.bookmarks.iter().map(|mark| &mark.anchor));
        let anchors: HashMap<SentenceId, &PlaceAnchor> =
            of_book.filter(|anchor| anchor.cleaner_version == cleaner_version && anchor.around.is_some()).map(|anchor| (anchor.sentence_id, anchor)).collect();
        let has_all = meta.last_sentence_id.iter().chain(meta.bookmarks.iter().map(|mark| &mark.sentence_id)).all(|id| anchors.contains_key(id));
        has_all.then(|| Self::with_anchors(known.id.clone(), shown_title, meta, |id| anchors.get(&id).map(|anchor| (*anchor).clone())))
    }

    fn with_anchors(id: DocumentId, shown_title: String, meta: &DocumentMeta, anchor: impl Fn(SentenceId) -> Option<PlaceAnchor>) -> Self {
        Self {
            id,
            title: shown_title,
            custom_title: meta.custom_title.is_some(),
            last_opened_at: meta.last_opened_at,
            place: meta.last_sentence_id.and_then(&anchor).map(|anchor| BackupPlace { anchor, listened_at: meta.listened_at }),
            bookmarks: meta
                .bookmarks
                .iter()
                .filter_map(|mark| {
                    let Bookmark { sentence_id, created_at, note, noted_at } = mark.clone();
                    Some(BackupBookmark { anchor: anchor(sentence_id)?, created_at, note, noted_at })
                })
                .collect(),
        }
    }

    /// The book as far as it can be believed: names and notes fit to show, and no time after `latest`. `None` when a place says something
    /// that can't be.
    pub fn checked(mut self, latest: Timestamp) -> Option<Self> {
        let anchors = self.place.iter().map(|place| &place.anchor).chain(self.bookmarks.iter().map(|mark| &mark.anchor));
        if !anchors.into_iter().all(PlaceAnchor::is_plausible) || self.bookmarks.len() > MAX_BOOKMARKS {
            return None;
        }
        self.title = clean_name(&self.title, MAX_BOOK_NAME_CHARS).unwrap_or_default();
        self.custom_title &= !self.title.is_empty();
        self.last_opened_at = self.last_opened_at.min(latest);
        if let Some(place) = &mut self.place {
            place.listened_at = place.listened_at.map(|at| at.min(latest));
        }
        for mark in &mut self.bookmarks {
            mark.created_at = mark.created_at.min(latest);
            (mark.note, mark.noted_at) = checked_note(mark.note.take(), mark.noted_at, latest);
        }
        Some(self)
    }

    /// Whether there is anything to give back.
    pub fn has_content(&self) -> bool {
        self.place.is_some() || !self.bookmarks.is_empty() || self.custom_title
    }

    /// When the person was at the place: the time it was listened to, else the last time the book was opened.
    fn place_time(&self) -> Option<Timestamp> {
        self.place.as_ref().map(|place| place.listened_at.unwrap_or(self.last_opened_at))
    }

    /// Joins the backup with the book that is here. The newer place wins, all bookmarks that are here stay, and so does the book's name that
    /// is here. Of two notes at one bookmark the one changed later wins; when the bookmarks of two sentences come to one, because the book was
    /// cleaned in another way there, both notes stay. Doing it twice is the same as once. `places` finds its way in the book as it is here,
    /// whatever cleaning it is.
    pub fn join_into(&self, meta: &mut DocumentMeta, places: &PlaceFinder<'_>, is_open: bool) -> Joined {
        let mut joined = Joined::default();

        let time_here = meta.last_sentence_id.map(|_| meta.listened_at.unwrap_or(meta.last_opened_at));
        if let Some(place) = &self.place
            && self.place_time() > time_here
        {
            joined.kept_place = is_open;
            if !is_open {
                (meta.last_sentence_id, meta.listened_at) = (Some(places.locate(&place.anchor).unwrap_or(SentenceId(0))), place.listened_at);
                meta.last_opened_at = meta.last_opened_at.max(self.last_opened_at);
            }
        }

        if self.custom_title && meta.custom_title.is_none() {
            meta.custom_title = Some(self.title.clone());
        }

        (joined.bookmarks_left_out, joined.notes_dropped) = self.join_bookmarks(&mut meta.bookmarks, places);
        joined
    }

    /// Returns how many bookmarks the book had no room for, and the notes that gave way.
    fn join_bookmarks(&self, bookmarks: &mut Vec<Bookmark>, places: &PlaceFinder<'_>) -> (usize, NotesDropped) {
        let mut brought: Vec<(Bookmark, bool)> = self
            .bookmarks
            .iter()
            .map(|mark| {
                let BackupBookmark { anchor, created_at, note, noted_at } = mark.clone();
                let sentence_id = places.locate(&anchor).unwrap_or(SentenceId(0));
                (Bookmark { sentence_id, created_at, note, noted_at }, places.has_words_of(sentence_id, &anchor))
            })
            .collect();
        brought.sort_by_key(|(mark, _)| (mark.sentence_id, mark.created_at));
        let mut taken: BTreeSet<SentenceId> = bookmarks.iter().chain(brought.iter().map(|(mark, _)| mark)).map(|mark| mark.sentence_id).collect();
        // Of several with the same words that are one sentence here, only one can be the bookmark that is here.
        let mut known = BTreeSet::new();
        let (same, others): (Vec<_>, Vec<_>) = brought.into_iter().partition(|(mark, has_its_words)| *has_its_words && known.insert(mark.sentence_id));

        let (mut new, mut notes_dropped): (Vec<Bookmark>, NotesDropped) = Default::default();
        for (mark, _) in same {
            match bookmarks.binary_search_by_key(&mark.sentence_id, |mark| mark.sentence_id) {
                Ok(index) => notes_dropped.count(&bookmarks[index].take_later_note(mark)),
                Err(_) => new.push(mark),
            }
        }
        let mut crowded_out = Vec::new();
        for (mark, _) in others {
            match bookmarks.iter_mut().chain(&mut new).find(|there| there.sentence_id == mark.sentence_id) {
                Some(there) => crowded_out.extend(there.join(mark)),
                None => new.push(mark),
            }
        }
        let mut left_out = 0;
        // Beside its sentence it would stand in the way of another bookmark's note, so it only comes in when its own is nowhere yet.
        for mark in crowded_out {
            if bookmarks.iter().chain(&new).any(|there| there.says(mark.note.as_deref())) {
                continue;
            }
            match nearest_free(&taken, mark.sentence_id, places.sentence_count()) {
                Some(sentence_id) => {
                    taken.insert(sentence_id);
                    new.push(Bookmark { sentence_id, ..mark });
                }
                None => left_out += 1,
            }
        }
        let room = MAX_BOOKMARKS.saturating_sub(bookmarks.len());
        left_out += new.len().saturating_sub(room);
        new.sort_by_key(|mark| std::cmp::Reverse(mark.created_at));
        bookmarks.extend(new.into_iter().take(room));
        bookmarks.sort_by_key(|mark| mark.sentence_id);
        (left_out, notes_dropped)
    }

    /// Joins two backups of a book whose PDF isn't here. `self` came first, so its name stays.
    fn join_waiting(&mut self, other: Self, room: &mut WaitingRoom) {
        if other.place_time() > self.place_time() {
            self.place = other.place;
        }
        if other.custom_title && !self.custom_title {
            (self.title, self.custom_title) = (other.title, true);
        }
        self.last_opened_at = self.last_opened_at.max(other.last_opened_at);
        for mark in newest_first(other.bookmarks) {
            let has_room = self.bookmarks.len() < MAX_BOOKMARKS && room.bookmarks > 0;
            match self.bookmarks.iter_mut().find(|known| known.anchor.is_same_sentence(&mark.anchor)) {
                Some(known) => {
                    known.anchor.around = known.anchor.around.or(mark.anchor.around);
                    let choice = choose((&mark.note, mark.noted_at), (&known.note, known.noted_at));
                    if choice.takes_other {
                        if !room.has_for_note(&mark.note, &known.note) {
                            continue;
                        }
                        (known.note, known.noted_at) = (mark.note, mark.noted_at);
                    }
                    room.left_out.notes_dropped.count(&choice);
                }
                None if has_room => {
                    room.bookmarks -= 1;
                    let keeps_note = room.has_for_note(&mark.note, &None);
                    self.bookmarks.push(if keeps_note { mark } else { BackupBookmark { note: None, noted_at: None, ..mark } });
                }
                None => room.left_out.bookmarks += 1,
            }
        }
    }
}

/// What the books that wait for their PDF can still take.
struct WaitingRoom {
    bookmarks: usize,
    note_chars: usize,
    left_out: WaitingLeftOut,
}

impl WaitingRoom {
    fn beside(waiting: &[BackupBook]) -> Self {
        let marks = || waiting.iter().flat_map(|book| &book.bookmarks);
        Self {
            bookmarks: MAX_WAITING_BOOKMARKS.saturating_sub(marks().count()),
            note_chars: MAX_WAITING_NOTE_CHARS.saturating_sub(marks().map(|mark| note_chars(&mark.note)).sum()),
            left_out: WaitingLeftOut::default(),
        }
    }

    /// Takes the room for `note`, which comes in place of `known`, or counts it as left out.
    fn has_for_note(&mut self, note: &Option<String>, known: &Option<String>) -> bool {
        let left = (self.note_chars + note_chars(known)).checked_sub(note_chars(note));
        self.note_chars = left.unwrap_or(self.note_chars);
        self.left_out.notes += usize::from(left.is_none());
        left.is_some()
    }
}

fn note_chars(note: &Option<String>) -> usize {
    note.as_ref().map_or(0, |note| note.chars().count())
}

fn newest_first(mut bookmarks: Vec<BackupBookmark>) -> Vec<BackupBookmark> {
    bookmarks.sort_by_key(|mark| std::cmp::Reverse(mark.created_at));
    bookmarks
}

/// What isn't among the books that wait for their PDF: there was no room, or only one note could stay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WaitingLeftOut {
    pub books: usize,
    /// Of books that did find room.
    pub bookmarks: usize,
    /// Of bookmarks that did.
    pub notes: usize,
    pub notes_dropped: NotesDropped,
}

/// Adds books to those that wait for their PDF, joined with what waits already. There is room for a number of books, bookmarks and characters
/// of notes; what waits already keeps its own, and of the others the books opened last come first, with their newest bookmarks.
pub fn add_waiting(waiting: &mut Vec<BackupBook>, books: impl IntoIterator<Item = BackupBook>) -> WaitingLeftOut {
    let mut room = WaitingRoom::beside(waiting);
    let mut places: HashMap<DocumentId, usize> = waiting.iter().enumerate().map(|(place, book)| (book.id.clone(), place)).collect();
    let mut books: Vec<BackupBook> = books.into_iter().collect();
    books.sort_by_key(|book| std::cmp::Reverse(book.last_opened_at));
    for book in books {
        let place = match places.get(&book.id) {
            Some(place) => *place,
            None if waiting.len() < MAX_BACKUP_BOOKS => {
                places.insert(book.id.clone(), waiting.len());
                waiting.push(BackupBook { bookmarks: Vec::new(), ..book.clone() });
                waiting.len() - 1
            }
            None => {
                room.left_out.books += 1;
                continue;
            }
        };
        waiting[place].join_waiting(book, &mut room);
    }
    waiting.sort_by_key(|book| std::cmp::Reverse(book.last_opened_at));
    room.left_out
}

impl BackupApp {
    pub fn checked(self) -> Self {
        Self { version: clean_name(&self.version, MAX_APP_VERSION_CHARS).unwrap_or_default(), ..self }
    }
}

/// The books that can be believed, each once, and how many were left out.
pub fn checked_books(books: impl IntoIterator<Item = Option<BackupBook>>, latest: Timestamp) -> (Vec<BackupBook>, usize) {
    let mut seen = HashSet::new();
    let mut skipped = 0;
    let mut kept = Vec::new();
    for book in books {
        match book.and_then(|book| book.checked(latest)).filter(|book| seen.insert(book.id.clone())) {
            Some(book) => kept.push(book),
            None => skipped += 1,
        }
    }
    (kept, skipped)
}

/// A list that is refused as soon as it holds more than `MAX` items, before the rest is read.
pub fn bounded<'de, D: Deserializer<'de>, T: Deserialize<'de>, const MAX: usize>(deserializer: D) -> Result<Vec<T>, D::Error> {
    struct Bounded<T, const MAX: usize>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>, const MAX: usize> Visitor<'de> for Bounded<T, MAX> {
        type Value = Vec<T>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "a list of at most {MAX}")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Vec<T>, A::Error> {
            let mut list = Vec::new();
            while let Some(item) = items.next_element()? {
                if list.len() == MAX {
                    return Err(A::Error::custom("the list is too long"));
                }
                list.push(item);
            }
            Ok(list)
        }
    }

    deserializer.deserialize_seq(Bounded::<T, MAX>(PhantomData))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Block, BlockKind, Sentence};
    use crate::text_hash::text_hash;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_timestamp(seconds, 0).unwrap()
    }

    fn id(n: u8) -> DocumentId {
        DocumentId::parse(&format!("{n:064x}")).unwrap()
    }

    /// Sentence `n` says "Line n." on page n + 1.
    fn document(sentences: u32) -> Document {
        let block = |id: u32| Block {
            id,
            kind: BlockKind::Paragraph,
            level: None,
            page_index: id + 1,
            spoken: true,
            text: None,
            sentences: vec![Sentence { id: SentenceId(id), text: format!("Line {id}."), page_index: id + 1, speech_text: None }],
            cue: None,
            image: None,
        };
        Document {
            id: id(1),
            title: "T".into(),
            source_file_name: "t.pdf".into(),
            page_count: sentences,
            cleaner_version: 2,
            pages: Vec::new(),
            toc: Vec::new(),
            blocks: (0..sentences).map(block).collect(),
        }
    }

    /// Line `line` as another cleaning numbered it.
    fn anchor(line: u32) -> PlaceAnchor {
        PlaceAnchor {
            sentence_id: SentenceId(line + 7),
            page_index: line + 1,
            text_hash: text_hash(&format!("Line {line}.")),
            cleaner_version: 1,
            around: None,
        }
    }

    /// Its note is as old as the bookmark.
    fn mark(line: u32, created: i64, note: Option<&str>) -> BackupBookmark {
        BackupBookmark { anchor: anchor(line), created_at: at(created), note: note.map(String::from), noted_at: note.map(|_| at(created)) }
    }

    fn saved(line: u32, created: i64, note: Option<&str>) -> Bookmark {
        Bookmark { note: note.map(String::from), noted_at: note.map(|_| at(created)), ..Bookmark::new(SentenceId(line), at(created)) }
    }

    fn book(place: Option<(u32, Option<i64>)>, opened: i64) -> BackupBook {
        let place = place.map(|(line, listened)| BackupPlace { anchor: anchor(line), listened_at: listened.map(at) });
        BackupBook { id: id(1), title: "Shore Birds".into(), custom_title: false, last_opened_at: at(opened), place, bookmarks: Vec::new() }
    }

    fn join(book: &BackupBook, meta: &DocumentMeta, is_open: bool) -> (DocumentMeta, Joined) {
        let document = document(600);
        let places = PlaceFinder::new(&document);
        let mut joined = meta.clone();
        let outcome = book.join_into(&mut joined, &places, is_open);
        let mut again = joined.clone();
        book.join_into(&mut again, &places, is_open);
        assert!(again == joined, "restoring twice is the same as once");
        (joined, outcome)
    }

    #[test]
    fn the_newer_place_wins() {
        let here = |place: Option<(u32, Option<i64>)>, opened| DocumentMeta {
            last_sentence_id: place.map(|(line, _)| SentenceId(line)),
            listened_at: place.and_then(|(_, listened)| listened).map(at),
            last_opened_at: at(opened),
            ..DocumentMeta::added(at(1))
        };
        for (what, backup, meta, expected) in [
            ("listened later", book(Some((5, Some(50))), 40), here(Some((2, Some(30))), 45), (Some(5), Some(50))),
            ("listened earlier", book(Some((5, Some(20))), 90), here(Some((2, Some(30))), 45), (Some(2), Some(30))),
            ("the same time", book(Some((5, Some(30))), 90), here(Some((2, Some(30))), 45), (Some(2), Some(30))),
            ("only opened later", book(Some((5, None)), 60), here(Some((2, None)), 45), (Some(5), None)),
            ("never read here", book(Some((5, Some(3))), 3), here(None, 45), (Some(5), Some(3))),
            ("never read there", book(None, 90), here(Some((2, None)), 45), (Some(2), None)),
        ] {
            let (joined, _) = join(&backup, &meta, false);
            assert_eq!((joined.last_sentence_id.map(|id| id.0), joined.listened_at), (expected.0, expected.1.map(at)), "{what}");
        }
        let open = here(Some((2, Some(30))), 45);
        assert_eq!(join(&book(Some((5, Some(50))), 40), &open, true), (open.clone(), Joined { kept_place: true, ..Joined::default() }));
        assert!(!join(&book(Some((5, Some(20))), 40), &open, true).1.kept_place, "nothing was kept back");
    }

    #[test]
    fn bookmarks_join_and_a_book_name_that_is_here_stays() {
        let meta =
            DocumentMeta { custom_title: Some("My Name".into()), bookmarks: vec![saved(1, 5, Some("Mine")), saved(3, 5, None)], ..DocumentMeta::added(at(1)) };
        let bookmarks = vec![mark(1, 1, Some("Theirs")), mark(3, 9, Some("Tides")), mark(4, 9, None)];
        let backup = BackupBook { custom_title: true, bookmarks, ..book(None, 9) };
        let (joined, _) = join(&backup, &meta, false);
        assert_eq!(joined.bookmarks, [saved(1, 5, Some("Mine")), Bookmark { created_at: at(5), ..saved(3, 9, Some("Tides")) }, saved(4, 9, None)]);
        assert_eq!(joined.custom_title.as_deref(), Some("My Name"));
        assert_eq!(join(&backup, &DocumentMeta::added(at(1)), false).0.custom_title.as_deref(), Some("Shore Birds"));
    }

    /// The bookmark is older on both sides than any of the notes.
    #[test]
    fn of_two_notes_the_one_changed_later_wins() {
        let (mine, theirs) = ("Mine", "Theirs");
        for (what, here, there, expected) in [
            ("changed later there", Some((mine, Some(5))), Some((theirs, Some(9))), Some((theirs, Some(9)))),
            ("changed later here", Some((mine, Some(9))), Some((theirs, Some(5))), Some((mine, Some(9)))),
            ("at the same time", Some((mine, Some(5))), Some((theirs, Some(5))), Some((mine, Some(5)))),
            ("nobody knows when here", Some((mine, None)), Some((theirs, Some(9))), Some((mine, None))),
            ("nobody knows when there", Some((mine, Some(5))), Some((theirs, None)), Some((mine, Some(5)))),
            ("only there", None, Some((theirs, None)), Some((theirs, None))),
            ("only here", Some((mine, Some(5))), None, Some((mine, Some(5)))),
        ] {
            let of = |note: Option<(&str, Option<i64>)>| (note.map(|(note, _)| note.to_string()), note.and_then(|(_, time)| time).map(at));
            let ((note, noted_at), (their_note, their_time)) = (of(here), of(there));
            let meta = DocumentMeta { bookmarks: vec![Bookmark { note, noted_at, ..saved(1, 1, None) }], ..DocumentMeta::added(at(1)) };
            let waits = |(note, noted_at)| BackupBook { bookmarks: vec![BackupBookmark { note, noted_at, ..mark(1, 1, None) }], ..book(None, 9) };
            let backup = waits((their_note, their_time));

            let joined = &join(&backup, &meta, false).0.bookmarks;
            assert_eq!((joined.len(), (joined[0].note.clone(), joined[0].noted_at)), (1, of(expected)), "{what}");

            let mut waiting = vec![waits(of(here))];
            for _ in 0..2 {
                let left_out = add_waiting(&mut waiting, [backup.clone()]);
                assert_eq!((left_out.books, left_out.bookmarks, left_out.notes), (0, 0, 0));
                let known = &waiting[0].bookmarks;
                assert_eq!((known.len(), (known[0].note.clone(), known[0].noted_at)), (1, of(expected)), "{what}, waiting for its PDF");
            }
        }
    }

    /// "Mine" and "Theirs" at line 1, at `here` and `there`.
    #[test]
    fn a_note_that_gives_way_to_another_is_counted() {
        for (what, here, there, expected) in [("the later one is there", 5, 9, (1, 0)), ("the later one is here", 9, 5, (0, 1))] {
            let meta = DocumentMeta { bookmarks: vec![saved(1, here, Some("Mine"))], ..DocumentMeta::added(at(1)) };
            let backup = BackupBook { bookmarks: vec![mark(1, there, Some("Theirs"))], ..book(None, 9) };
            let count = |dropped: NotesDropped| (dropped.from_here, dropped.from_backup);
            assert_eq!(count(join(&backup, &meta, false).1.notes_dropped), expected, "{what}");
            let mut waiting = vec![BackupBook { bookmarks: vec![mark(1, here, Some("Mine"))], ..book(None, 9) }];
            assert_eq!(count(add_waiting(&mut waiting, [backup]).notes_dropped), expected, "{what}, waiting for its PDF");
        }
        for (what, here, there) in [("the same", "Tides", "Tides"), ("all of it is in the other", "Ebb", "Ebb\n\nTides")] {
            let meta = DocumentMeta { bookmarks: vec![saved(1, 5, Some(here))], ..DocumentMeta::added(at(1)) };
            let backup = BackupBook { bookmarks: vec![mark(1, 9, Some(there))], ..book(None, 9) };
            assert_eq!(join(&backup, &meta, false).1, Joined::default(), "{what}: nothing is gone");
        }
    }

    /// Two devices cleaned the book in different ways: what is one sentence on one of them is two on the other.
    fn cleaning(cleaner_version: u32, joins: &[bool]) -> Document {
        let mut texts: Vec<String> = Vec::new();
        for (line, is_joined) in joins.iter().enumerate() {
            match texts.last_mut().filter(|_| *is_joined) {
                Some(text) => text.push_str(&format!(" Line {line}.")),
                None => texts.push(format!("Line {line}.")),
            }
        }
        let mut document = document(u32::try_from(texts.len()).unwrap());
        document.cleaner_version = cleaner_version;
        for (block, text) in document.blocks.iter_mut().zip(texts) {
            block.page_index = 1;
            (block.sentences[0].page_index, block.sentences[0].text) = (1, text);
        }
        document
    }

    #[test]
    fn a_note_about_another_sentence_joins_the_one_that_is_here() {
        let (here, there) = (cleaning(2, &[false, true, false]), cleaning(1, &[false; 3]));
        let meta = DocumentMeta { bookmarks: vec![saved(0, 5, Some("lamp, written here"))], ..DocumentMeta::added(at(1)) };
        let of_gull = DocumentMeta { bookmarks: vec![saved(1, 9, Some("gull"))], ..DocumentMeta::added(at(1)) };
        let backup = BackupBook::new(id(1), "T".into(), &of_gull, Some(&there));
        let mut joined = meta;
        for _ in 0..2 {
            assert_eq!(backup.join_into(&mut joined, &PlaceFinder::new(&here), false), Joined::default());
            assert_eq!(joined.bookmarks, [Bookmark { noted_at: Some(at(9)), ..saved(0, 5, Some("lamp, written here\n\ngull")) }]);
        }
    }

    /// Whatever is written on two devices that cleaned the book differently: after a restore every note is there, or was counted.
    #[test]
    fn no_note_goes_uncounted_in_a_restore_between_two_cleanings() {
        // xorshift, always the same numbers.
        let mut state = 0x2026_1224_u64;
        let mut below = move |limit: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % limit
        };
        let (mut met, mut counted) = (0, 0);
        for round in 0..3_000 {
            let mut device = |name: &str, version| {
                let joins: Vec<bool> = (0..24).map(|line| line > 0 && below(3) == 0).collect();
                let document = cleaning(version, &joins);
                let mut bookmarks = Vec::new();
                for sentence in 0..document.sentence_count() {
                    if below(4) == 0 {
                        bookmarks.push(saved(sentence, 1 + below(50) as i64, Some(&format!("{name} {sentence} {}", "x".repeat(below(700) as usize)))));
                    }
                }
                (document, DocumentMeta { bookmarks, ..DocumentMeta::added(at(1)) })
            };
            let ((here, before), (there, other)) = (device("here", 2), device("there", 1));
            let backup = BackupBook::new(id(1), "T".into(), &other, Some(&there));
            let places = PlaceFinder::new(&here);
            let mut after = before.clone();
            let outcome = backup.join_into(&mut after, &places, false);
            let gone = |notes: &DocumentMeta| notes.bookmarks.iter().filter(|mark| !after.bookmarks.iter().any(|kept| kept.says(mark.note.as_deref()))).count();
            let NotesDropped { from_here, from_backup } = outcome.notes_dropped;
            let counted_here = (from_here, from_backup + outcome.bookmarks_left_out);
            assert_eq!((gone(&before), gone(&other)), counted_here, "round {round}");
            assert!(outcome.bookmarks_left_out == 0 || after.bookmarks.len() == here.sentence_count() as usize, "only a full book has no room");
            assert!(after.bookmarks.len() <= here.sentence_count() as usize && after.bookmarks.is_sorted_by(|a, b| a.sentence_id < b.sentence_id));
            let mut again = after.clone();
            backup.join_into(&mut again, &places, false);
            assert!(again == after, "round {round}: restoring twice is the same as once");
            met += usize::from(after.bookmarks.len() < before.bookmarks.len() + other.bookmarks.len());
            counted += gone(&before) + gone(&other);
        }
        assert!(met > 1_500 && counted > 500, "the rounds have something to join: {met} {counted}");
    }

    /// Lines 598 and up of the file are one sentence in the book as it is cleaned here.
    #[test]
    fn notes_that_come_to_one_sentence_are_all_restored() {
        let book_text = document(600);
        let places = PlaceFinder::new(&book_text);
        let long = |letter: &str| letter.repeat(700);
        let gone = |line: u32, note: &str| BackupBookmark {
            anchor: PlaceAnchor { text_hash: "0000abcd".into(), page_index: 600, ..anchor(line) },
            ..mark(line, i64::from(line), Some(note))
        };
        let backup = BackupBook { bookmarks: vec![gone(601, &long("a")), gone(602, &long("b")), gone(603, "short")], ..book(None, 9) };
        let mut meta = DocumentMeta { bookmarks: vec![saved(598, 1, Some("Mine"))], ..DocumentMeta::added(at(1)) };
        for _ in 0..2 {
            backup.join_into(&mut meta, &places, false);
            let notes: Vec<(u32, &str)> = meta.bookmarks.iter().map(|mark| (mark.sentence_id.0, mark.note.as_deref().unwrap())).collect();
            assert_eq!(notes, [(597, long("b").as_str()), (598, "Mine"), (599, format!("{}\n\nshort", long("a")).as_str())]);
        }
    }

    #[test]
    fn a_full_book_keeps_its_bookmarks_and_takes_the_newest_of_the_others() {
        let meta = DocumentMeta { bookmarks: (0..498).map(|line| saved(line, 1, None)).collect(), ..DocumentMeta::added(at(1)) };
        let backup = BackupBook { bookmarks: (550..555).map(|line| mark(line, i64::from(line), None)).collect(), ..book(None, 9) };
        let (joined, outcome) = join(&backup, &meta, false);
        assert_eq!((joined.bookmarks.len(), outcome.bookmarks_left_out), (500, 3));
        assert_eq!(joined.bookmarks[498..], [saved(553, 553, None), saved(554, 554, None)]);
    }

    #[test]
    fn claims_are_checked() {
        let backup = BackupBook {
            title: " a\u{202e}b ".into(),
            custom_title: true,
            bookmarks: vec![mark(1, 900, Some("\u{200b}")), mark(2, 900, Some(" a\u{202e}b\r\n"))],
            ..book(Some((1, Some(900))), 900)
        };
        let checked = backup.clone().checked(at(100)).unwrap();
        assert_eq!((checked.title.as_str(), checked.last_opened_at, checked.place.as_ref().unwrap().listened_at), ("ab", at(100), Some(at(100))));
        assert!(checked.bookmarks == [mark(1, 100, None), mark(2, 100, Some("ab"))]);
        assert!(!BackupBook { title: "\u{2066}".into(), ..backup.clone() }.checked(at(100)).unwrap().custom_title);
        for hash in ["", "../../x", "zzzzzzzz", "0123456789"] {
            let mut lying = backup.clone();
            lying.bookmarks[0].anchor.text_hash = hash.into();
            assert!(lying.checked(at(100)).is_none(), "{hash}");
        }
        let (kept, skipped) = checked_books([Some(backup.clone()), None, Some(backup)], at(100));
        assert_eq!((kept.len(), skipped), (1, 2), "a second entry for a book isn't believed");
    }

    #[test]
    fn settings_are_brought_into_range() {
        let settings = |speed, size, voice: &str, theme: &str| BackupSettings {
            speed_percent: Some(speed),
            text_size: Some(size),
            voice_id: Some(voice.into()),
            theme: Some(theme.into()),
            ..BackupSettings::default()
        };
        assert_eq!(settings(112, 4_000, "af_heart", "black").checked(), settings(110, 100, "af_heart", "black"));
        let checked = settings(u32::MAX, 0, "a voice\n", "<b>").checked();
        assert_eq!((checked.speed_percent, checked.text_size, checked.voice_id, checked.theme), (Some(200), Some(8), None, None));
    }

    #[test]
    fn a_setting_that_a_file_or_an_app_does_not_know_changes_nothing_else() {
        let settings = BackupSettings { step_back: Some(true), stay_awake: Some(false), letter_keys: Some(false), ..BackupSettings::default() };
        let written = serde_json::to_value(&settings).unwrap();
        assert_eq!(written, serde_json::json!({ "stepBack": true, "stayAwake": false, "letterKeys": false }));
        assert_eq!(serde_json::from_value::<BackupSettings>(written).unwrap().checked(), settings);
        let read = |file: &str| serde_json::from_str::<BackupSettings>(file).unwrap();
        assert_eq!(read(r#"{ "stepBack": true }"#), BackupSettings { step_back: Some(true), ..BackupSettings::default() }, "a file of an older app");
        assert_eq!(read(r#"{ "stepBack": true, "somethingNew": [1] }"#), read(r#"{ "stepBack": true }"#), "a file of a newer one");
    }

    /// One was backed up by a version that didn't save what is around a place.
    #[test]
    fn the_same_bookmark_from_two_files_is_one() {
        let book_text = document(9);
        let known = PlaceFinder::new(&book_text).anchor(SentenceId(3)).unwrap();
        let bare = PlaceAnchor { around: None, ..known.clone() };
        let of = |anchor: &PlaceAnchor, note: Option<&str>| {
            let mark = BackupBookmark { anchor: anchor.clone(), ..mark(1, 1, note) };
            BackupBook { bookmarks: vec![mark], ..book(None, 9) }
        };
        for (first, second) in [(&known, &bare), (&bare, &known)] {
            let mut waiting = Vec::new();
            add_waiting(&mut waiting, [of(first, None)]);
            add_waiting(&mut waiting, [of(second, Some("Tides"))]);
            let marks = &waiting[0].bookmarks;
            assert_eq!((marks.len(), marks[0].note.as_deref(), &marks[0].anchor), (1, Some("Tides"), &known));
        }
        let file = serde_json::to_string(&of(&bare, None)).unwrap();
        assert!(!file.contains("around") && serde_json::from_str::<BackupBook>(&file).unwrap() == of(&bare, None), "as older apps write it");
        let file = serde_json::to_string(&of(&known, None)).unwrap();
        assert!(serde_json::from_str::<BackupBook>(&file).unwrap() == of(&known, None));
    }

    #[test]
    fn a_name_from_a_test_build_is_read_as_a_note() {
        let named = BackupBook { bookmarks: vec![mark(1, 1, Some("Tides"))], ..book(None, 9) };
        let file = serde_json::to_string(&named).unwrap();
        assert!(file.contains(r#""note":"Tides","notedAt":"1970-01-01T00:00:01Z""#), "{file}");
        let old = file.replace(r#""note":"Tides","notedAt":"1970-01-01T00:00:01Z""#, r#""name":"Tides""#);
        let read: BackupBook = serde_json::from_str(&old).unwrap();
        assert!(read.bookmarks == [BackupBookmark { noted_at: None, ..mark(1, 1, Some("Tides")) }]);
        assert!(serde_json::from_str::<BackupBook>(&file.replace(r#""note""#, r#""name":"Tides","note""#)).is_err(), "both can't be");
    }

    #[test]
    fn waiting_books_join_and_have_a_limit() {
        let mut waiting = Vec::new();
        let first = BackupBook { bookmarks: vec![mark(1, 1, Some("Mine"))], ..book(Some((1, Some(10))), 10) };
        let second = BackupBook { custom_title: true, bookmarks: vec![mark(1, 1, Some("Theirs")), mark(2, 2, None)], ..book(Some((9, Some(20))), 5) };
        for _ in 0..2 {
            add_waiting(&mut waiting, [first.clone(), second.clone()]);
            assert_eq!(waiting.len(), 1);
            let joined = &waiting[0];
            assert_eq!((joined.place.as_ref().unwrap().anchor.page_index, joined.custom_title, joined.last_opened_at), (10, true, at(10)));
            assert!(joined.bookmarks == [mark(1, 1, Some("Mine")), mark(2, 2, None)]);
        }
    }

    #[test]
    fn notes_without_room_leave_their_bookmarks() {
        let note = "n".repeat(1_000);
        let full = |n: u8| BackupBook {
            id: id(n),
            last_opened_at: at(i64::from(n)),
            bookmarks: (0..200).map(|line| mark(line, i64::from(line), Some(&note))).collect(),
            ..book(None, 1)
        };
        let mut waiting = Vec::new();
        add_waiting(&mut waiting, [BackupBook { bookmarks: vec![mark(1, 1, Some("Mine"))], ..full(1) }]);

        let left_out = add_waiting(&mut waiting, (1..=3).map(full));

        let notes_dropped = NotesDropped { from_here: 0, from_backup: 1 };
        assert_eq!(left_out, WaitingLeftOut { notes: 100, notes_dropped, ..WaitingLeftOut::default() }, "the note that waited has its room, and is as new");
        let with_note = |n: u8| waiting.iter().find(|book| book.id == id(n)).unwrap().bookmarks.iter().filter(|mark| mark.note.is_some()).count();
        assert_eq!([3, 2, 1].map(with_note), [200, 200, 100], "the books opened last come first");
        assert!(waiting.iter().all(|book| book.bookmarks.len() == 200 && book.bookmarks.iter().all(|mark| mark.note.is_some() == mark.noted_at.is_some())));
        let before = waiting.clone();
        assert_eq!(add_waiting(&mut waiting, (1..=3).map(full)), left_out);
        assert!(waiting == before, "the same file again changes nothing");
    }

    #[test]
    fn what_waits_already_stays_and_the_rest_has_what_room_is_left() {
        let full = |n: u8| BackupBook {
            id: id(n),
            last_opened_at: at(i64::from(n)),
            bookmarks: (0..500).map(|line| mark(line, i64::from(line), None)).collect(),
            ..book(Some((1, None)), 1)
        };
        let mut waiting = Vec::new();
        assert_eq!(add_waiting(&mut waiting, [BackupBook { bookmarks: vec![mark(1, 1, None)], ..full(1) }]), WaitingLeftOut::default());

        let left_out = add_waiting(&mut waiting, (2..=60).map(full));

        assert_eq!((waiting.len(), left_out), (60, WaitingLeftOut { bookmarks: 59 * 500 - 19_999, ..WaitingLeftOut::default() }), "places take little room");
        let bookmarks_of = |waiting: &[BackupBook], n: u8| waiting.iter().find(|book| book.id == id(n)).unwrap().bookmarks.clone();
        assert!(bookmarks_of(&waiting, 1) == [mark(1, 1, None)]);
        assert_eq!([60, 21, 20].map(|n| bookmarks_of(&waiting, n).len()), [500, 499, 0], "the books opened last come first");
        assert!(bookmarks_of(&waiting, 21).contains(&mark(499, 499, None)) && !bookmarks_of(&waiting, 21).contains(&mark(0, 0, None)), "and the newest");

        let before = waiting.clone();
        assert_eq!(add_waiting(&mut waiting, (2..=60).map(full)), left_out);
        assert!(waiting == before, "the same file again changes nothing");
        assert_eq!(add_waiting(&mut waiting, [full(1)]).bookmarks, 499, "no room for more bookmarks of a known book");

        let numbered = |n: u32| BackupBook { id: DocumentId::parse(&format!("{n:064x}")).unwrap(), last_opened_at: at(1_000), ..book(Some((1, None)), 1) };
        assert_eq!(add_waiting(&mut waiting, (1_000..6_000).map(numbered)), WaitingLeftOut { books: 60, ..WaitingLeftOut::default() });
        assert!(waiting.len() == MAX_BACKUP_BOOKS && (1..=60).all(|n| waiting.iter().any(|book| book.id == id(n))));
    }
}
