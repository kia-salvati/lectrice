//! Finding words in the shown text of a book and in the notes at its bookmarks. Capitals, accents, kinds of quotes and dashes, ligatures, raised digits, soft hyphens
//! and line breaks don't matter: text and query are folded to the same plain form first.

use std::str::CharIndices;

use serde::Serialize;
use unicode_normalization::char::{decompose_compatible, is_combining_mark};

use crate::bookmarks::Bookmark;
use crate::cancellation::Cancellation;
use crate::document::{Block, BlockKind, Document, Sentence};
use crate::error::AppResult;
use crate::ids::SentenceId;

/// A longer query is cut.
pub const MAX_QUERY_CHARS: usize = 200;
/// The search ends here, so this number of matches means "at least so many".
pub const MAX_MATCHES: usize = 10_000;
const BEFORE_CHARS: usize = 40;
const AFTER_CHARS: usize = 60;
/// A match can be longer than its query, by all that folding leaves out.
const MATCH_CHARS: usize = 400;
/// A few characters stand for whole phrases; so much of one is kept, enough for a fraction or three ligated letters.
const MAX_FOLDED_PER_CHAR: usize = 4;
/// How often a count that finds a match everywhere looks whether it was given up.
const MATCHES_PER_CHECK: usize = 1024;
/// The same for folding: a book without full stops is one sentence.
const BYTES_PER_CHECK: usize = 64 * 1024;
/// Never in folded text or a folded query, so nothing is found across two blocks.
const BLOCK_END: char = '\n';
const CUT: &str = "…";

/// One place where the query was found: some text around it on one line, with `…` where it was cut.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMatch {
    /// The sentence the match starts in.
    pub sentence_id: SentenceId,
    pub page_index: u32,
    pub before: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub after: String,
}

/// Some of the matches in the text, in the order of the book, and how many there are ([`MAX_MATCHES`] at most).
#[derive(Clone, Default, PartialEq, Eq, Serialize)]
pub struct SearchPage {
    pub total: usize,
    pub items: Vec<SearchMatch>,
    /// The bookmarks that have the words in their note ([`find_in_notes`]), only on the first page.
    pub notes: Vec<SearchMatch>,
}

/// A book's text in folded form, about as large as the text itself.
#[derive(Default)]
pub struct FoldedBook {
    text: String,
    /// In the order of the text.
    sentences: Vec<FoldedSentence>,
    next: Unfolded,
}

/// Where folding goes on.
#[derive(Default)]
struct Unfolded {
    block: usize,
    /// In the block.
    sentence: usize,
    /// In the sentence.
    byte: usize,
    after_space: bool,
}

struct FoldedSentence {
    starts_at: usize,
    block: usize,
    index: usize,
}

impl FoldedBook {
    /// Folds what is still missing. When it is cancelled, what it has done stays, and the next call goes on from there.
    pub fn complete(&mut self, blocks: &[Block], cancellation: &Cancellation) -> AppResult<()> {
        while let Some(block) = blocks.get(self.next.block) {
            cancellation.check()?;
            self.add_some(block);
        }
        Ok(())
    }

    /// Folds the next piece of the block, or ends it.
    fn add_some(&mut self, block: &Block) {
        let Unfolded { block: block_index, sentence: index, byte, after_space } = self.next;
        let Some(sentence) = block.sentences.get(index) else {
            self.text.push(BLOCK_END);
            self.next = Unfolded { block: block_index + 1, ..Unfolded::default() };
            return;
        };
        let mut after_space = after_space;
        if byte == 0 {
            if index > 0 && !self.text.ends_with(' ') {
                self.text.push(' ');
            }
            self.sentences.push(FoldedSentence { starts_at: self.text.len(), block: block_index, index });
            after_space = true;
        }
        let end = sentence.text.floor_char_boundary(byte + BYTES_PER_CHECK);
        for character in sentence.text[byte..end].chars() {
            fold_next(character, &mut after_space, |folded| self.text.push(folded));
        }
        self.next = if end < sentence.text.len() {
            Unfolded { byte: end, after_space, ..self.next }
        } else {
            Unfolded { block: block_index, sentence: index + 1, ..Unfolded::default() }
        };
    }

    /// `limit` matches from the `offset`th on. `blocks` are those this was made from.
    pub fn find(&self, blocks: &[Block], query: &str, offset: usize, limit: usize, cancellation: &Cancellation) -> AppResult<SearchPage> {
        let query = fold_query(query);
        let mut page = SearchPage::default();
        if query.is_empty() {
            return Ok(page);
        }
        let mut walk = None;
        for (at, _) in self.text.match_indices(&query).take(MAX_MATCHES) {
            if page.total.is_multiple_of(MATCHES_PER_CHECK) {
                cancellation.check()?;
            }
            if page.total >= offset && page.items.len() < limit {
                page.items.extend(self.shown(blocks, at, at + query.len() - 1, &mut walk, cancellation)?);
            }
            page.total += 1;
        }
        Ok(page)
    }

    /// The match whose first and last folded bytes are at `first` and `last`, in the book's own text. `walk` is where the match before it
    /// ended.
    fn shown<'a>(
        &self,
        blocks: &'a [Block],
        first: usize,
        last: usize,
        walk: &mut Option<Walk<'a>>,
        cancellation: &Cancellation,
    ) -> AppResult<Option<SearchMatch>> {
        let Some((from, to)) = self.sentence_at(first).zip(self.sentence_at(last)) else { return Ok(None) };
        let Some(block) = blocks.get(from.block) else { return Ok(None) };
        let Some((head, tail)) = block.sentences.get(from.index).zip(block.sentences.get(to.index)) else { return Ok(None) };
        let start = Walk::along(walk, &head.text, from.starts_at).original_place(first, cancellation)?;
        let end = Walk::along(walk, &tail.text, to.starts_at).original_place(last, cancellation)?.map(|place| after_letter(&tail.text, place));
        Ok(start.zip(end).and_then(|(start, end)| found_text(block, (from.index, start), (to.index, end))))
    }

    fn sentence_at(&self, at: usize) -> Option<&FoldedSentence> {
        self.sentences.get(self.sentences.partition_point(|sentence| sentence.starts_at <= at).checked_sub(1)?)
    }
}

/// The bookmarks whose note has the words, in the order of the book, each with the first place in its note. A phrase may go over a line break.
pub fn find_in_notes(document: &Document, bookmarks: &[Bookmark], query: &str, cancellation: &Cancellation) -> AppResult<Vec<SearchMatch>> {
    let mut found = Vec::new();
    for Sentence { id, page_index, .. } in document.blocks.iter().flat_map(|block| block.sentences.iter().chain(&block.cue)) {
        let bookmark = bookmarks.binary_search_by_key(id, |bookmark| bookmark.sentence_id).ok().map(|index| &bookmarks[index]);
        let Some(note) = bookmark.and_then(|bookmark| bookmark.note.as_ref()) else { continue };
        let block = [block_of_note(note, *id, *page_index)];
        let mut folded = FoldedBook::default();
        folded.complete(&block, cancellation)?;
        found.extend(folded.find(&block, query, 0, 1, cancellation)?.items);
    }
    Ok(found)
}

/// As if the note stood in the book, at the place of its bookmark.
fn block_of_note(note: &str, id: SentenceId, page_index: u32) -> Block {
    Block {
        id: 0,
        kind: BlockKind::Paragraph,
        level: None,
        page_index,
        spoken: false,
        text: None,
        sentences: vec![Sentence { id, text: note.to_string(), page_index, speech_text: None }],
        cue: None,
        image: None,
    }
}

/// The match from one place to another, each the index of a sentence and a byte of it, with the text around it.
fn found_text(block: &Block, (from, start): (usize, usize), (to, end): (usize, usize)) -> Option<SearchMatch> {
    let (head, tail) = (block.sentences.get(from)?, block.sentences.get(to)?);
    let matched = if from == to {
        head.text.get(start..end)?.chars().collect::<Snippet>()
    } else {
        let between = block.sentences.get(from + 1..to)?.iter().flat_map(spaced);
        head.text.get(start..)?.chars().chain(between).chain([' ']).chain(tail.text.get(..end)?.chars()).collect()
    };
    let before = head.text.get(..start)?.chars().rev().chain(block.sentences.get(..from)?.iter().rev().flat_map(spaced_backwards));
    let after = tail.text.get(end..)?.chars().chain(block.sentences.get(to + 1..)?.iter().flat_map(spaced));
    Some(SearchMatch {
        sentence_id: head.id,
        page_index: head.page_index,
        before: Snippet::cut_at(before, BEFORE_CHARS, true).into_text_backwards(),
        matched: matched.into_text(),
        after: Snippet::cut_at(after, AFTER_CHARS, false).into_text(),
    })
}

/// Finds the way from the folded text of a sentence back to the book's own. Asked for places in their order, it goes over the sentence once,
/// however many they are.
struct Walk<'a> {
    /// The start of the sentence in the folded text.
    starts_at: usize,
    rest: CharIndices<'a>,
    after_space: bool,
    /// From this byte of the sentence on, whether the search was given up has to be looked at again.
    next_check: usize,
    /// The folded text gone over so far ends here.
    folded_to: usize,
    /// Of the character gone over last.
    place: usize,
}

impl<'a> Walk<'a> {
    fn new(text: &'a str, starts_at: usize) -> Self {
        Self { starts_at, rest: text.char_indices(), after_space: true, next_check: 0, folded_to: starts_at, place: 0 }
    }

    /// The walk under way when it is in the sentence that starts at `starts_at`, else a new one.
    fn along<'b>(walk: &'b mut Option<Self>, text: &'a str, starts_at: usize) -> &'b mut Self {
        walk.take_if(|walk| walk.starts_at != starts_at);
        walk.get_or_insert_with(|| Self::new(text, starts_at))
    }

    /// Where the character is in the sentence that the folded byte `at` comes from.
    fn original_place(&mut self, at: usize, cancellation: &Cancellation) -> AppResult<Option<usize>> {
        while self.folded_to <= at {
            let Some((place, character)) = self.rest.next() else { return Ok(None) };
            if place >= self.next_check {
                cancellation.check()?;
                self.next_check = place + BYTES_PER_CHECK;
            }
            fold_next(character, &mut self.after_space, |folded| self.folded_to += folded.len_utf8());
            self.place = place;
        }
        Ok(Some(self.place))
    }
}

/// The end of the letter at `start`, accents that follow it included.
fn after_letter(text: &str, start: usize) -> usize {
    let rest = text.get(start..).unwrap_or_default();
    let accents = rest.chars().skip(1).take_while(|character| is_combining_mark(*character));
    start + rest.chars().take(1).chain(accents).map(char::len_utf8).sum::<usize>()
}

fn spaced(sentence: &Sentence) -> impl Iterator<Item = char> {
    std::iter::once(' ').chain(sentence.text.chars())
}

fn spaced_backwards(sentence: &Sentence) -> impl Iterator<Item = char> {
    std::iter::once(' ').chain(sentence.text.chars().rev())
}

/// Words to look for in the names of books, by the same rule as in their text.
pub struct NameQuery(String);

impl NameQuery {
    pub fn new(query: &str) -> Self {
        Self(fold_query(query))
    }

    /// Always true for a query that has nothing to look for.
    pub fn is_in(&self, name: &str) -> bool {
        fold(name).contains(&self.0)
    }
}

fn fold_query(query: &str) -> String {
    fold(&query.trim().chars().take(MAX_QUERY_CHARS).collect::<String>())
}

fn fold(text: &str) -> String {
    let mut folded = String::new();
    let mut after_space = true;
    text.chars().for_each(|character| fold_next(character, &mut after_space, |character| folded.push(character)));
    folded.truncate(folded.trim_end().len());
    folded
}

/// Folds the next character of a text. White space comes out as one space, and none at the start, where `after_space` is true.
fn fold_next(character: char, after_space: &mut bool, mut emit: impl FnMut(char)) {
    fold_char(character, |folded| {
        let is_space = folded == ' ';
        if !(is_space && *after_space) {
            emit(folded);
        }
        *after_space = is_space;
    });
}

fn fold_char(character: char, mut emit: impl FnMut(char)) {
    if character.is_ascii() {
        return emit(plain(character).to_ascii_lowercase());
    }
    if is_invisible(character) {
        return;
    }
    let first = plain(character);
    if first.is_ascii() {
        return emit(first);
    }
    let mut left = MAX_FOLDED_PER_CHAR;
    decompose_compatible(first, |part| {
        for folded in plain(part).to_lowercase().filter(|folded| !is_combining_mark(*folded)) {
            if left > 0 {
                left -= 1;
                emit(folded);
            }
        }
    });
}

fn is_invisible(character: char) -> bool {
    matches!(character, '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}')
}

/// One sign for all white space, one for each kind of quotes, and one for all dashes.
fn plain(character: char) -> char {
    match character {
        _ if character.is_whitespace() => ' ',
        '‘' | '’' | '‚' | '‛' | '′' | '‹' | '›' | '´' | '`' => '\'',
        '“' | '”' | '„' | '‟' | '″' | '«' | '»' => '"',
        '\u{2010}'..='\u{2015}' | '−' => '-',
        '⁄' => '/',
        _ => character,
    }
}

/// Text on one line: white space runs are one space, and invisible characters are left out.
#[derive(Default)]
struct Snippet {
    characters: Vec<char>,
    is_cut: bool,
}

impl FromIterator<char> for Snippet {
    fn from_iter<I: IntoIterator<Item = char>>(text: I) -> Self {
        Self::cut_at(text.into_iter(), MATCH_CHARS, false)
    }
}

impl Snippet {
    /// The first `limit` characters, ending between two words where it can and never between a letter and its accents, which come
    /// before their letter in text read `backwards`.
    fn cut_at(text: impl Iterator<Item = char>, limit: usize, backwards: bool) -> Self {
        // So much is looked at, whatever it holds: a book can have a million spaces in a row.
        let mut text = text.take(limit * MAX_FOLDED_PER_CHAR).filter(|character| !is_invisible(*character)).peekable();
        let mut characters: Vec<char> = Vec::with_capacity(limit);
        while characters.len() < limit
            && let Some(character) = text.next()
        {
            if !character.is_whitespace() {
                characters.push(character);
            } else if characters.last() != Some(&' ') {
                characters.push(' ');
            }
        }
        let Some(next) = text.peek() else { return Self { characters, is_cut: false } };
        if !next.is_whitespace() && characters.last() != Some(&' ') {
            match characters.iter().rposition(|character| *character == ' ').filter(|space| *space > 0) {
                Some(space) => characters.truncate(space),
                None => drop_half_letter(&mut characters, *next, backwards),
            }
        }
        Self { characters, is_cut: true }
    }

    fn into_text(self) -> String {
        let text: String = self.characters.iter().collect();
        if self.is_cut { text.trim_end().to_string() + CUT } else { text }
    }

    fn into_text_backwards(self) -> String {
        let text: String = self.characters.iter().rev().collect();
        if self.is_cut { CUT.to_string() + text.trim_start() } else { text }
    }
}

fn drop_half_letter(characters: &mut Vec<char>, next: char, backwards: bool) {
    let drop_accents = |characters: &mut Vec<char>| while characters.pop_if(|character| is_combining_mark(*character)).is_some() {};
    if backwards {
        drop_accents(characters);
    } else if is_combining_mark(next) {
        drop_accents(characters);
        characters.pop();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::document::BlockKind;
    use crate::error::ErrorName;
    use crate::ids::DocumentId;

    /// Each block is a list of sentences, on the page of its number from 1.
    fn book(blocks: &[&[&str]]) -> Document {
        let mut ids = 0..;
        let mut sentence =
            |text: &str, page_index| Sentence { id: SentenceId(ids.next().unwrap()), text: text.into(), page_index, speech_text: Some("x".into()) };
        let blocks = (0..).zip(blocks).map(|(id, texts)| Block {
            id,
            kind: BlockKind::Code,
            level: None,
            page_index: id + 1,
            spoken: false,
            text: None,
            sentences: texts.iter().map(|text| sentence(text, id + 1)).collect(),
            cue: Some(sentence("Code example.", id + 1)),
            image: None,
        });
        Document {
            id: DocumentId::parse(&"a".repeat(64)).unwrap(),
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
    fn a_name_is_found_as_words_in_a_book_are() {
        let is_in = |query: &str, name: &str| NameQuery::new(query).is_in(name);
        for query in ["field guide", "FIELD  Guide", " caf\u{e9} ", "cafe\u{301}", "\u{201c}quiet\u{201d}", "\"Quiet\"", "guide to", "e"] {
            assert!(is_in(query, "A Field\u{a0}Guide to the \u{201e}Quiet\u{201c} Caf\u{e9}"), "{query}");
        }
        assert!(!is_in("guide field", "A Field Guide") && !is_in("fieldguide", "A Field Guide"));
        assert!(is_in("", "A Field Guide") && is_in(" \u{ad} ", "") && !is_in("a", ""));
        assert!(is_in(&"a".repeat(300), &"a".repeat(201)), "a longer query is cut");
    }

    fn search(document: &Document, query: &str, offset: usize, limit: usize) -> SearchPage {
        let mut folded = FoldedBook::default();
        folded.complete(&document.blocks, &Cancellation::default()).unwrap();
        folded.find(&document.blocks, query, offset, limit, &Cancellation::default()).unwrap()
    }

    /// `before[match]after` of every match.
    fn found(blocks: &[&[&str]], query: &str) -> Vec<String> {
        let page = search(&book(blocks), query, 0, 100);
        page.items.iter().map(|item| format!("{}[{}]{}", item.before, item.matched, item.after)).collect()
    }

    #[test]
    fn spelling_differences_that_do_not_matter() {
        for (text, query, matched) in [
            ("The Café opens", "cafe", "Café"),
            ("The Cafe\u{301} opens", "CAFÉ", "Cafe\u{301}"),
            ("an oﬃce", "office", "oﬃce"),
            ("co\u{ad}op\u{ad}erate", "cooperate", "cooperate"),
            ("the bird’s nest", "bird's", "bird’s"),
            ("said “go” twice", "\"go\"", "“go”"),
            ("low – high", "low - high", "low – high"),
            ("minus −3", "-3", "−3"),
            ("a 10 m² field", "m2", "m²"),
            ("CO₂ rises", "co2", "CO₂"),
            ("İzmir at dawn", "izmir", "İzmir"),
            ("two\n   lines", "two lines", "two lines"),
            ("fixed\u{a0}space", "fixed space", "fixed space"),
            ("and so… on", "so...", "so…"),
            ("ＷＩＤＥ", "wide", "ＷＩＤＥ"),
        ] {
            let page = search(&book(&[&[text]]), query, 0, 9);
            assert_eq!(page.items.iter().map(|item| item.matched.as_str()).collect::<Vec<_>>(), [matched], "{query} in {text}");
        }
    }

    #[test]
    fn half_of_a_ligature_shows_all_of_it() {
        assert_eq!(found(&[&["an oﬃce"]], "fic"), ["an o[ﬃc]e"]);
    }

    #[test]
    fn a_phrase_may_cross_sentences_but_not_blocks() {
        let blocks: &[&[&str]] = &[&["Tides rise.", "They fall.", "Then night comes."], &["Quiet."]];
        assert_eq!(found(blocks, "rise. they fall. then"), ["Tides [rise. They fall. Then] night comes."]);
        assert_eq!(search(&book(blocks), "fall. then", 0, 9).items[0].sentence_id, SentenceId(1), "where it starts");
        assert!(found(blocks, "comes. quiet").is_empty());
        assert!(found(blocks, "code example").is_empty(), "a cue isn't in the book");
    }

    #[test]
    fn words_are_found_in_notes_once_for_each_bookmark() {
        let document = book(&[&["The harbour sleeps.", "Gulls."], &["The tide turns."]]);
        let mark = |sentence, note: Option<&str>| Bookmark { note: note.map(String::from), ..Bookmark::new(SentenceId(sentence), Default::default()) };
        // 2 is the cue of the first block, 9 isn't in the book.
        let bookmarks =
            [mark(0, None), mark(1, Some("Ask Ada:\nthe Café\n\nor the cafe?")), mark(2, Some("a ﬁne CAFÉ")), mark(3, Some("Harbour")), mark(9, Some("cafe"))];
        let find = |query: &str| {
            let found = find_in_notes(&document, &bookmarks, query, &Cancellation::default()).unwrap();
            found.into_iter().map(|item| (item.sentence_id.0, item.page_index, format!("{}[{}]{}", item.before, item.matched, item.after))).collect::<Vec<_>>()
        };
        assert_eq!(find("cafe"), [(1, 1, "Ask Ada: the [Café] or the cafe?".to_string()), (2, 1, "a ﬁne [CAFÉ]".to_string())]);
        assert_eq!(find("ada: the"), [(1, 1, "Ask [Ada: the] Café or the cafe?".to_string())], "over a line break");
        assert_eq!(find("harbour"), [(3, 2, "[Harbour]".to_string())], "the text of the book isn't a note");
        assert!(find("gulls").is_empty() && find(" ").is_empty());
        let given_up = Cancellation::default();
        given_up.cancel();
        assert!(find_in_notes(&document, &bookmarks, "cafe", &given_up).is_err());
    }

    /// The most notes there can be, each of them all matches.
    #[test]
    fn a_book_full_of_notes_is_searched_in_time() {
        let sentences = vec!["The tide turns."; 500];
        let document = book(&[&sentences]);
        let bookmarks: Vec<Bookmark> =
            (0..500).map(|id| Bookmark { note: Some("a".repeat(1_000)), ..Bookmark::new(SentenceId(id), Default::default()) }).collect();
        let started = Instant::now();
        let found = find_in_notes(&document, &bookmarks, "a", &Cancellation::default()).unwrap();
        assert!(found.len() == 500 && found.iter().all(|item| item.after.chars().count() <= AFTER_CHARS + 1));
        assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
    }

    #[test]
    fn matches_come_in_the_order_of_the_book_page_by_page() {
        let document = book(&[&["Gull, gull.", "No bird."], &["A gull again."], &["Gullible."]]);
        let all = search(&document, "gull", 0, 100);
        assert_eq!(all.total, 4);
        assert_eq!(all.items.iter().map(|item| (item.sentence_id.0, item.page_index)).collect::<Vec<_>>(), [(0, 1), (0, 1), (3, 2), (5, 3)]);
        let second = search(&document, "gull", 2, 1);
        assert!(second.total == 4 && second.items == all.items[2..3]);
        assert_eq!((search(&document, "gull", 99, 9).total, search(&document, "gull", 99, 9).items.len()), (4, 0));
    }

    #[test]
    fn nothing_and_too_much_to_look_for() {
        let document = book(&[&["a ".repeat(300).as_str()]]);
        for nothing in ["", "  \n", "\u{ad}\u{200b}", "\u{301}"] {
            assert_eq!(search(&document, nothing, 0, 9).total, 0);
        }
        let cut = search(&document, &format!("{}zzz", "a ".repeat(100)), 0, 9);
        assert_eq!(cut.total, 3, "the first 200 characters count");
    }

    #[test]
    fn text_around_a_match_is_cut_between_words() {
        let words = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen";
        let line = format!("{words} HERE {words}");
        let shown = found(&[&["Short.", &line, "End."]], "here");
        assert_eq!(shown, ["…eleven twelve thirteen fourteen fifteen [HERE] one two three four five six seven eight nine ten eleven…"]);
        assert_eq!(found(&[&["Short.", "It is here.", "End."]], "here"), ["Short. It is [here]. End."]);
    }

    #[test]
    fn a_letter_is_never_cut_from_its_accents() {
        let text = "e\u{301}".repeat(200);
        let page = search(&book(&[&[&format!("{text}X{text}")]]), "x", 0, 9);
        let (before, after) = (&page.items[0].before, &page.items[0].after);
        assert!(before.starts_with("…e\u{301}") && before.ends_with("e\u{301}"), "{before}");
        assert!(after.starts_with("e\u{301}") && after.ends_with("e\u{301}…"), "{after}");
    }

    #[test]
    fn odd_text_makes_no_long_results() {
        let spaces = " ".repeat(100_000);
        let page = search(&book(&[&[&format!("a{spaces}b{}c", "\u{ad}".repeat(100_000))]]), "a bc", 0, 9);
        let item = &page.items[0];
        assert!(page.total == 1 && item.before.is_empty() && item.matched.chars().count() <= MATCH_CHARS + 1);
        let phrases = book(&[&["\u{fdfa}".repeat(1000).as_str()]]);
        let mut folded = FoldedBook::default();
        folded.complete(&phrases.blocks, &Cancellation::default()).unwrap();
        assert!(folded.text.len() <= 1000 * MAX_FOLDED_PER_CHAR * 2 + 1);
    }

    #[test]
    fn counting_ends_at_the_limit() {
        let document = book(&[&["a".repeat(50_000).as_str()]]);
        let last = search(&document, "a", MAX_MATCHES - 1, 100);
        assert_eq!((last.total, last.items.len()), (MAX_MATCHES, 1));
    }

    #[test]
    fn a_cancelled_search_goes_on_where_it_stopped() {
        let document = book(&[&["One gull."], &["Two gulls."]]);
        let given_up = Cancellation::default();
        given_up.cancel();
        let mut folded = FoldedBook::default();
        folded.add_some(&document.blocks[0]);
        assert_eq!(folded.complete(&document.blocks, &given_up).unwrap_err().primary(), ErrorName::RequestCancelled);
        folded.complete(&document.blocks, &Cancellation::default()).unwrap();
        assert_eq!(folded.find(&document.blocks, "gull", 0, 9, &Cancellation::default()).unwrap().total, 2);
        assert_eq!(folded.find(&document.blocks, "gull", 0, 9, &given_up).err().map(|error| error.primary()), Some(ErrorName::RequestCancelled));
    }

    /// 1,000 pages of 40 lines, on a busy machine without optimisation; a release build takes a small part of it.
    #[test]
    fn a_book_of_a_thousand_pages_is_searched_in_time() {
        let sentence = "The lantern’s light fell on the quiet harbour – naïve gulls circled above it all evening.";
        let page = vec![sentence; 40];
        let document = book(&vec![page.as_slice(); 1000]);
        let mut folded = FoldedBook::default();
        let started = Instant::now();
        folded.complete(&document.blocks, &Cancellation::default()).unwrap();
        assert!(started.elapsed() < Duration::from_secs(20), "folding took {:?}", started.elapsed());
        let started = Instant::now();
        assert_eq!(folded.find(&document.blocks, "naive gulls", 9_900, 100, &Cancellation::default()).unwrap().items.len(), 100);
        assert_eq!(folded.find(&document.blocks, "nowhere", 0, 100, &Cancellation::default()).unwrap().total, 0);
        assert!(started.elapsed() < Duration::from_secs(5), "searching took {:?}", started.elapsed());
    }

    /// Cancelled anywhere, folding goes on in the middle of the sentence and comes to the same.
    #[test]
    fn a_long_sentence_is_folded_piece_by_piece() {
        let document = book(&[&["Short.", &"x é\u{301}  ﬁ".repeat(20_000), " End "], &[]]);
        let mut at_once = FoldedBook::default();
        at_once.complete(&document.blocks, &Cancellation::default()).unwrap();
        let mut in_pieces = FoldedBook::default();
        let mut pieces = 0;
        while let Some(block) = document.blocks.get(in_pieces.next.block) {
            let before = in_pieces.text.len();
            in_pieces.add_some(block);
            assert!(in_pieces.text.len() - before <= BYTES_PER_CHECK + 1);
            pieces += 1;
        }
        assert!(pieces > 6 && in_pieces.text == at_once.text);
        assert!(at_once.text.starts_with("short. x e fix e fi"), "{}", &at_once.text[..30]);
        assert_eq!(at_once.sentences.iter().map(|sentence| (sentence.block, sentence.index)).collect::<Vec<_>>(), [(0, 0), (0, 1), (0, 2)]);
    }

    #[test]
    fn the_way_back_into_a_long_sentence_can_be_given_up() {
        let given_up = Cancellation::default();
        let text = format!("a{}", "é".repeat(100_000));
        let mut walk = Walk::new(&text, 0);
        assert_eq!(walk.original_place(1, &given_up).unwrap(), Some(1));
        given_up.cancel();
        assert_eq!(walk.original_place(90_000, &given_up).unwrap_err().primary(), ErrorName::RequestCancelled);
    }

    /// Made-up books of signs that fold to nothing, to one or to several letters: going on from the match before gives what a search for that
    /// match alone gives.
    #[test]
    fn all_matches_in_one_walk_are_the_same_as_each_by_itself() {
        const PIECES: [&str; 12] = ["a", "é", "e\u{301}", "ﬁ", "ﬃ", "㍿", " ", "  ", "\u{ad}", "İ", "x", "’"];
        let mut dice = 20_261_223_u64;
        let mut piece = || {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            PIECES[(dice >> 33) as usize % PIECES.len()]
        };
        let mut matches = 0;
        for _ in 0..300 {
            let sentences: Vec<String> = (0..4).map(|_| (0..12).map(|_| piece()).collect()).collect();
            let sentences: Vec<&str> = sentences.iter().map(String::as_str).collect();
            let document = book(&[&sentences, &sentences[..2]]);
            for query in ["a", "e", "f", "i", "x", "e e", "\u{682a}", "'"] {
                let all = search(&document, query, 0, 100);
                let alone: Vec<_> = (0..all.total).flat_map(|offset| search(&document, query, offset, 1).items).collect();
                assert!(all.items == alone && all.items.len() == all.total, "{query} in {sentences:?}");
                matches += all.total;
            }
        }
        assert!(matches > 5_000, "{matches}");
    }

    /// A PDF without a full stop is one sentence over all its pages.
    #[test]
    fn a_book_that_is_one_long_sentence_is_searched_in_one_walk() {
        let text = format!("{} {}", "é".repeat(200_000), "gull é ".repeat(300));
        let document = book(&[&[&text]]);
        let mut folded = FoldedBook::default();
        folded.complete(&document.blocks, &Cancellation::default()).unwrap();
        let started = Instant::now();
        let page = folded.find(&document.blocks, "gull", 100, 100, &Cancellation::default()).unwrap();
        assert_eq!((page.total, page.items.len()), (300, 100));
        assert!(page.items.iter().all(|item| item.matched == "gull" && item.after.starts_with(" é gull")));
        assert!(started.elapsed() < Duration::from_secs(1), "searching took {:?}", started.elapsed());
    }
}
