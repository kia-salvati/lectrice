//! Places in a document that outlive its sentence ids: those belong to one cleaning, and a place is kept when the book is cleaned
//! again. Another cleaning of the same PDF joins, cuts and leaves out sentences, but what stands on a page of the PDF stays on that page.
//! So a place never goes to a page far away, also when its words are only found there.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::ops::Bound;

use serde::{Deserialize, Serialize};

use crate::document::{Document, Sentence};
use crate::ids::SentenceId;
use crate::text_hash::{hash_of, is_text_hash, text_hash};

/// A sentence, described so that it is found again in another cleaning of the same PDF. The hash is that of the shown text, never
/// of the spoken one, which may change without the book changing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceAnchor {
    pub sentence_id: SentenceId,
    pub page_index: u32,
    pub text_hash: String,
    pub cleaner_version: u32,
    /// Older versions didn't write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub around: Option<Surroundings>,
}

/// What is around a sentence. A book can say the same hundreds of times (`Yes.`), also on one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Surroundings {
    /// Hashes of the texts right before the sentence and right after it; 0 where the book ends.
    pub before: u32,
    pub after: u32,
    /// How many sentences of its page say the same, before it and after it.
    pub same_before: u32,
    pub same_after: u32,
    /// How many letters are before it on its page. They stay when sentences are joined or cut.
    pub letters_before: u32,
}

impl PlaceAnchor {
    /// Whether [`PlaceFinder::anchor`] can have made it, for one that comes from outside.
    pub fn is_plausible(&self) -> bool {
        is_text_hash(&self.text_hash)
    }

    /// Whether both describe one sentence of one cleaning, however much each says about what is around it.
    pub fn is_same_sentence(&self, other: &Self) -> bool {
        (self.sentence_id, self.cleaner_version, self.page_index, &self.text_hash)
            == (other.sentence_id, other.cleaner_version, other.page_index, &other.text_hash)
    }
}

/// Describes the places of one document and finds those of others in it. Making it hashes the whole book, so make one for all places.
pub struct PlaceFinder<'a> {
    cleaner_version: u32,
    /// Every sentence that has an id, in reading order.
    sentences: Vec<Placed<'a>>,
    /// The sentences that start on each page, by their place in `sentences`.
    on_page: BTreeMap<u32, Vec<usize>>,
    /// How many sentences of a page have the same text, by page and hash.
    same_on_page: HashMap<(u32, u32), u32>,
}

struct Placed<'a> {
    sentence: &'a Sentence,
    hash: u32,
    same_before: u32,
    letters_before: u32,
}

impl<'a> PlaceFinder<'a> {
    pub fn new(document: &'a Document) -> Self {
        let mut finder = Self { cleaner_version: document.cleaner_version, sentences: Vec::new(), on_page: BTreeMap::new(), same_on_page: HashMap::new() };
        let mut letters_on_page: HashMap<u32, u32> = HashMap::new();
        for block in &document.blocks {
            // A cue is not in the PDF, so its letters say nothing about the page.
            let texts = block.sentences.iter().map(|sentence| (sentence, letters_of(&sentence.text)));
            for (sentence, letters) in texts.chain(block.cue.iter().map(|cue| (cue, 0))) {
                let (page, hash) = (sentence.page_index, hash_of(&sentence.text));
                let (same, letters_before) = (finder.same_on_page.entry((page, hash)).or_default(), letters_on_page.entry(page).or_default());
                finder.on_page.entry(page).or_default().push(finder.sentences.len());
                finder.sentences.push(Placed { sentence, hash, same_before: *same, letters_before: *letters_before });
                *same += 1;
                *letters_before = letters_before.saturating_add(letters);
            }
        }
        finder
    }

    pub(crate) fn sentence_count(&self) -> u32 {
        u32::try_from(self.sentences.len()).unwrap_or(u32::MAX)
    }

    /// `None` when the document has no such sentence.
    pub fn anchor(&self, id: SentenceId) -> Option<PlaceAnchor> {
        let place = self.place_of(id)?;
        let Placed { sentence, hash, same_before, letters_before } = self.sentences[place];
        let around = Surroundings {
            before: self.hash_at(place.checked_sub(1)),
            after: self.hash_at(Some(place + 1)),
            same_before,
            same_after: self.same_on_page[&(sentence.page_index, hash)] - same_before - 1,
            letters_before,
        };
        let text_hash = text_hash(&sentence.text);
        Some(PlaceAnchor { sentence_id: id, page_index: sentence.page_index, text_hash, cleaner_version: self.cleaner_version, around: Some(around) })
    }

    /// Where the anchor is: the same text on its page or right beside it, among others with these words the one with the same texts around
    /// it. When its text is gone, or only its double is left, it is what stands at its place now, or the nearest text to its page. `None`
    /// only in a document without text.
    pub fn locate(&self, anchor: &PlaceAnchor) -> Option<SentenceId> {
        let hash = u32::from_str_radix(&anchor.text_hash, 16).ok();
        let has_text = |place: &usize| Some(self.sentences[*place].hash) == hash;
        if self.cleaner_version == anchor.cleaner_version && self.place_of(anchor.sentence_id).as_ref().is_some_and(has_text) {
            return Some(anchor.sentence_id);
        }
        let near = anchor.page_index.saturating_sub(1)..=anchor.page_index.saturating_add(1);
        let same_text = self.on_page.range(near).flat_map(|(_, places)| places).copied().filter(has_text).filter(|place| self.is_in_reach(*place, anchor));
        let nearest = same_text.min_by_key(|place| self.distance(*place, anchor)).filter(|place| self.can_be(*place, anchor));
        nearest.or_else(|| self.beside_neighbour(anchor)).or_else(|| self.at_letters(anchor)).map(|place| self.sentences[place].sentence.id)
    }

    /// Whether the sentence says what the anchor's did.
    pub(crate) fn has_words_of(&self, id: SentenceId, anchor: &PlaceAnchor) -> bool {
        self.place_of(id).is_some_and(|place| text_hash(&self.sentences[place].sentence.text) == anchor.text_hash)
    }

    /// Sentence ids run from 0 without gaps.
    fn place_of(&self, id: SentenceId) -> Option<usize> {
        let place = usize::try_from(id.0).ok()?;
        self.sentences.get(place).is_some_and(|placed| placed.sentence.id == id).then_some(place)
    }

    /// On the anchor's page. Another cleaning can put the page's last sentence at the start of the next page, or its first one at the end of
    /// the page before.
    fn is_in_reach(&self, place: usize, anchor: &PlaceAnchor) -> bool {
        let (Placed { sentence, letters_before, .. }, page) = (&self.sentences[place], anchor.page_index);
        let started_its_page = anchor.around.is_none_or(|around| around.letters_before == 0);
        sentence.page_index == page || sentence.page_index > page && *letters_before == 0 || sentence.page_index < page && started_its_page
    }

    /// How far a sentence with the anchor's text is from its place, by what says the most first. Without the surroundings the page and the
    /// number have to do.
    fn distance(&self, place: usize, anchor: &PlaceAnchor) -> impl Ord + use<> {
        let Placed { sentence, same_before, letters_before, .. } = &self.sentences[place];
        let pages = sentence.page_index.abs_diff(anchor.page_index);
        let numbers = sentence.id.0.abs_diff(anchor.sentence_id.0);
        let Some(around) = &anchor.around else { return (Reverse(0), pages, 0, 0, numbers) };
        let neighbours = Reverse(self.neighbours_in_common(place, around));
        (neighbours, pages, same_before.abs_diff(around.same_before), letters_before.abs_diff(around.letters_before), numbers)
    }

    /// Whether the sentence with the anchor's text can be the anchor's: it has a neighbour of it, or its page says this as often as before.
    /// Else it may be the double of one whose words went into another sentence.
    fn can_be(&self, place: usize, anchor: &PlaceAnchor) -> bool {
        let Some(around) = &anchor.around else { return true };
        let Placed { sentence, hash, .. } = &self.sentences[place];
        let is_as_often = || self.same_on_page[&(sentence.page_index, *hash)] == around.same_before.saturating_add(around.same_after).saturating_add(1);
        self.neighbours_in_common(place, around) > 0 || sentence.page_index == anchor.page_index && is_as_often()
    }

    /// How many of the two sentences right beside it are the anchor's. One that says the same as the anchor is no proof.
    fn neighbours_in_common(&self, place: usize, around: &Surroundings) -> usize {
        let is_proof = |beside: Option<usize>, wanted: u32| self.hash_at(beside) == wanted && wanted != self.sentences[place].hash && wanted != 0;
        usize::from(is_proof(place.checked_sub(1), around.before)) + usize::from(is_proof(Some(place + 1), around.after))
    }

    /// What follows the sentence that was right before the anchor, or else what is before the one that followed it, on the same page.
    fn beside_neighbour(&self, anchor: &PlaceAnchor) -> Option<usize> {
        let (around, places) = (anchor.around.as_ref()?, self.on_page.get(&anchor.page_index)?);
        let find = |hash: u32| {
            let same = places.iter().copied().filter(|place| hash != 0 && self.sentences[*place].hash == hash);
            same.min_by_key(|place| self.sentences[*place].letters_before.abs_diff(around.letters_before))
        };
        let of_page = |place: usize| Some(place).filter(|place| places.binary_search(place).is_ok());
        find(around.before).and_then(|before| of_page(before + 1)).or_else(|| find(around.after).and_then(|after| of_page(after.checked_sub(1)?)))
    }

    /// 0 where the book ends.
    fn hash_at(&self, place: Option<usize>) -> u32 {
        place.and_then(|place| self.sentences.get(place)).map_or(0, |placed| placed.hash)
    }

    /// The sentence that has the letters which stood at the anchor's place, or the first one of the page for an anchor that doesn't say. When
    /// the page has no text now, the end of the page before it or the start of the one after it, whichever is nearer.
    fn at_letters(&self, anchor: &PlaceAnchor) -> Option<usize> {
        let page = anchor.page_index;
        let Some(places) = self.on_page.get(&page) else {
            let before = self.on_page.range(..page).next_back().and_then(|(other, places)| Some((page - other, *places.last()?)));
            let after = self.on_page.range((Bound::Excluded(page), Bound::Unbounded)).next().and_then(|(other, places)| Some((other - page, *places.first()?)));
            return before.into_iter().chain(after).min_by_key(|(pages, _)| *pages).map(|(_, place)| place);
        };
        let letters = anchor.around.map_or(0, |around| around.letters_before);
        let after = places.partition_point(|place| self.sentences[*place].letters_before <= letters);
        places.get(if letters == 0 { 0 } else { after - 1 }).copied()
    }
}

fn letters_of(text: &str) -> u32 {
    u32::try_from(text.chars().filter(|character| !character.is_whitespace()).count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Block, BlockKind};
    use crate::ids::DocumentId;

    /// One block per sentence, numbered from 0.
    fn document(cleaner_version: u32, sentences: &[(&str, u32)]) -> Document {
        let blocks = (0..).zip(sentences).map(|(id, &(text, page_index))| Block {
            id,
            kind: BlockKind::Paragraph,
            level: None,
            page_index,
            spoken: true,
            text: None,
            sentences: vec![Sentence { id: SentenceId(id), text: text.into(), page_index, speech_text: Some("said".into()) }],
            cue: None,
            image: None,
        });
        Document {
            id: DocumentId::parse(&"a".repeat(64)).unwrap(),
            title: "T".into(),
            source_file_name: "t.pdf".into(),
            page_count: 9,
            cleaner_version,
            pages: Vec::new(),
            toc: Vec::new(),
            blocks: blocks.collect(),
        }
    }

    fn locate(document: &Document, anchor: &PlaceAnchor) -> Option<SentenceId> {
        PlaceFinder::new(document).locate(anchor)
    }

    fn moved(from: &Document, to: &Document, id: u32) -> Option<u32> {
        PlaceFinder::new(from).anchor(SentenceId(id)).and_then(|anchor| locate(to, &anchor)).map(|id| id.0)
    }

    #[test]
    fn an_anchor_describes_the_shown_text() {
        let book = document(3, &[("Label", 1), ("The heron left.", 2)]);
        let places = PlaceFinder::new(&book);
        let anchor = places.anchor(SentenceId(1)).unwrap();
        assert_eq!((anchor.sentence_id, anchor.page_index, anchor.cleaner_version), (SentenceId(1), 2, 3));
        assert_eq!(anchor.text_hash, text_hash("The heron left."));
        assert_eq!(places.anchor(SentenceId(2)), None);
    }

    #[test]
    fn in_the_same_cleaning_every_id_stays() {
        let book = document(3, &[("Table.", 1), ("Table.", 1), ("End.", 2), ("Table.", 1)]);
        for id in 0..4 {
            assert_eq!(moved(&book, &book, id), Some(id));
        }
    }

    #[test]
    fn between_equal_sentences_the_page_decides_and_then_the_id() {
        let old = document(1, &[("Refrain.", 4), ("Story.", 4)]);
        let new = document(2, &[("Refrain.", 1), ("Refrain.", 4), ("Refrain.", 4), ("Refrain.", 9)]);
        assert_eq!(moved(&old, &new, 0), Some(1));
        assert_eq!(moved(&new, &document(3, &[("Refrain.", 4), ("Refrain.", 4)]), 2), Some(1));
    }

    #[test]
    fn a_text_that_is_gone_leaves_its_page_or_the_nearest_text_to_it() {
        let old = document(1, &[("Gone.", 3), ("Lost.", 6), ("Early.", 1)]);
        let new = document(2, &[("One.", 2), ("Two.", 3), ("Three.", 3), ("Four.", 5), ("Five.", 8)]);
        assert_eq!([moved(&old, &new, 0), moved(&old, &new, 1), moved(&old, &new, 2)], [Some(1), Some(3), Some(0)]);
        assert_eq!(moved(&old, &document(2, &[]), 0), None);
    }

    /// The words of the place went into a listing, and the book says them once more hundreds of pages later.
    #[test]
    fn a_place_whose_double_is_far_away_stays_on_its_page() {
        let old = document(1, &[("The keeper asks.", 349), ("ping one", 349), ("5 sent, 5 received", 349), ("It works.", 349), ("5 sent, 5 received", 897)]);
        let new = document(2, &[("The keeper asks.", 349), ("ping one 5 sent, 5 received", 349), ("It works.", 349), ("5 sent, 5 received", 897)]);
        assert_eq!([moved(&old, &new, 1), moved(&old, &new, 2), moved(&old, &new, 3), moved(&old, &new, 4)], [Some(1), Some(1), Some(2), Some(3)]);
        let bare = PlaceAnchor { around: None, ..PlaceFinder::new(&old).anchor(SentenceId(2)).unwrap() };
        assert_eq!(locate(&new, &bare), Some(SentenceId(0)), "without what is around it, at least its page");
    }

    /// Each question has its own words, each answer the same.
    #[test]
    fn hundreds_of_equal_sentences_each_keep_their_place() {
        const QUESTIONS: usize = 900;
        let questions: Vec<String> = (0..QUESTIONS).map(|index| format!("Is lamp {index} lit?")).collect();
        let sentences: Vec<(&str, u32)> =
            questions.iter().zip(0..).flat_map(|(question, index)| [(question.as_str(), index / 3), ("Yes.", index / 3)]).collect();
        // Another cleaning leaves out every tenth question with its answer, and joins every seventh answer to its question.
        let joined: Vec<String> = questions.iter().map(|question| format!("{question} Yes.")).collect();
        let kept = (0..QUESTIONS).filter(|index| index % 10 != 5);
        let newer: Vec<(&str, u32)> = kept
            .flat_map(|index| {
                let page = index as u32 / 3;
                if index % 7 == 3 { vec![(joined[index].as_str(), page)] } else { vec![(questions[index].as_str(), page), ("Yes.", page)] }
            })
            .collect();
        let (old, new) = (document(1, &sentences), document(2, &newer));
        let (from, to) = (PlaceFinder::new(&old), PlaceFinder::new(&new));
        for index in 0..QUESTIONS {
            let found = to.locate(&from.anchor(SentenceId(index as u32 * 2 + 1)).unwrap()).unwrap().0 as usize;
            let (text, page) = newer[found];
            assert_eq!(page, index as u32 / 3, "the answer to question {index}");
            if index % 10 != 5 {
                let is_its_own = if index % 7 == 3 { text == joined[index] } else { text == "Yes." && newer[found - 1].0 == questions[index] };
                assert!(is_its_own, "question {index} went to {text:?}");
            }
        }
    }

    #[test]
    fn of_equal_sentences_in_a_row_each_stays_where_it_was_counted() {
        let row = |cleaner_version, start: &'static str| {
            let sentences: Vec<(&str, u32)> = [(start, 4)].into_iter().chain([("Yes.", 4); 40]).chain([("The end.", 4)]).collect();
            document(cleaner_version, &sentences)
        };
        let (old, new) = (row(1, "He nods."), row(2, "He nods, and nods again."));
        for id in 0..42 {
            assert_eq!(moved(&old, &new, id), Some(id));
        }
    }

    /// The sentence before was joined with another, so this one starts on the next page now.
    #[test]
    fn a_sentence_at_the_end_of_a_page_is_found_on_the_next_one() {
        let old = document(1, &[("Yes.", 6), ("One lamp burns.", 7), ("Yes.", 7), ("Two lamps burn.", 8)]);
        let new = document(2, &[("Yes.", 6), ("One lamp burns.", 7), ("Yes.", 8), ("Two lamps burn.", 8)]);
        assert_eq!(moved(&old, &new, 2), Some(2));
    }

    /// Whatever another cleaning does with the sentences of a page, a place in them stays on it, and the places keep their order.
    #[test]
    fn a_place_never_leaves_its_page_while_the_page_has_text() {
        let mut seed = 7_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };
        let words = ["Yes.", "No.", "He nods.", "The lamp burns.", "Table.", "It is late, and the oil is low."];
        for _ in 0..300 {
            let sentences: Vec<(&str, u32)> = (0..120).map(|index| (words[next(6) as usize], index / 12)).collect();
            let mut newer: Vec<(String, u32)> = Vec::new();
            for (text, page) in &sentences {
                match (next(8), newer.last_mut()) {
                    (0, _) => {}
                    (1, Some((before, on))) if on == page => *before = format!("{before} {text}"),
                    _ => newer.push((text.to_string(), *page)),
                }
            }
            let newer: Vec<(&str, u32)> = newer.iter().map(|(text, page)| (text.as_str(), *page)).collect();
            let (old, new) = (document(1, &sentences), document(2, &newer));
            let (from, to) = (PlaceFinder::new(&old), PlaceFinder::new(&new));
            for (id, (text, page)) in (0..).zip(&sentences) {
                let (found, on) = newer[to.locate(&from.anchor(SentenceId(id)).unwrap()).unwrap().0 as usize];
                let has_text = newer.iter().any(|(_, other)| other == page);
                assert!(on.abs_diff(*page) <= 1 && (on == *page || found == *text || !has_text), "{text:?} on page {page} went to {found:?} on {on}");
            }
        }
    }

    /// One bookmark on each of five hundred equal sentences of a page that has nothing else.
    #[test]
    fn five_hundred_places_among_a_hundred_thousand_equal_sentences_are_found_at_once() {
        const SENTENCES: usize = 100_000;
        let (old, new) = (document(1, &vec![("a!", 1); SENTENCES]), document(2, &vec![("a!", 1); SENTENCES]));
        let started = std::time::Instant::now();
        let (from, to) = (PlaceFinder::new(&old), PlaceFinder::new(&new));
        for id in (0..SENTENCES as u32).step_by(SENTENCES / 500) {
            assert_eq!(to.locate(&from.anchor(SentenceId(id)).unwrap()), Some(SentenceId(id)));
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "took {:?}", started.elapsed());
    }

    /// An anchor from another device is only a claim.
    #[test]
    fn an_anchor_past_the_end_lands_on_the_last_text() {
        let book = document(2, &[("One.", 1), ("Two.", 2)]);
        let anchor = PlaceAnchor { sentence_id: SentenceId(u32::MAX), page_index: u32::MAX, text_hash: "no hash".into(), cleaner_version: 2, around: None };
        assert_eq!(locate(&book, &anchor), Some(SentenceId(1)));
        assert_eq!(locate(&document(2, &[]), &anchor), None);
    }
}
