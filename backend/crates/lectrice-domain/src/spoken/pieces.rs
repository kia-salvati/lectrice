//! Which part of the shown sentence each spoken word comes from.

use std::ops::Range;

use super::Edit;

/// Each word of one text is compared with each of the other. Where that would be more (a page of code), the whole stretch is one piece.
const MAX_COMPARISONS: usize = 1_000_000;

/// A part of the spoken text and the part of the shown one that it stands for, in bytes. The pieces of a sentence follow one another
/// without a gap in both texts. One of the two parts can be empty: a mark that isn't read has no spoken part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenPiece {
    pub spoken: Range<usize>,
    pub shown: Range<usize>,
    /// Letter for letter the same in both, so what is inside it stands at the same distance from its start. The parts of the others belong
    /// together only as a whole.
    pub is_as_shown: bool,
}

/// `plain` is what is said without corrections, `edits` are parts of it, in order.
pub(super) fn pieces_of(shown: &str, plain: &str, edits: &[Edit]) -> Vec<SpokenPiece> {
    let plain_pieces = aligned(shown, plain);
    let mut pieces = Pieces::default();
    let mut done = 0;
    for group in groups(&plain_pieces, edits) {
        pieces.extend_with(&plain_pieces, done..group.plain.start);
        pieces.push(group.spoken_bytes, shown_before(&plain_pieces, group.plain.end, shown), false);
        done = group.plain.end;
    }
    pieces.extend_with(&plain_pieces, done..plain.len());
    pieces.done
}

#[derive(Default)]
struct Pieces {
    done: Vec<SpokenPiece>,
}

impl Pieces {
    /// Goes on where the last piece ended, in both texts.
    fn push(&mut self, spoken_bytes: usize, shown_end: usize, is_as_shown: bool) {
        let (spoken, shown) = self.done.last().map_or((0, 0), |last| (last.spoken.end, last.shown.end));
        if spoken_bytes > 0 || shown_end > shown {
            self.done.push(SpokenPiece { spoken: spoken..spoken + spoken_bytes, shown: shown..shown_end, is_as_shown });
        }
    }

    /// The pieces in `part` of the text without corrections. Only those as shown can begin before it or end after it.
    fn extend_with(&mut self, plain_pieces: &[SpokenPiece], part: Range<usize>) {
        for piece in plain_pieces.iter().filter(|piece| piece.spoken.end >= part.start && piece.spoken.start <= part.end) {
            let spoken = piece.spoken.start.max(part.start)..piece.spoken.end.min(part.end);
            if piece.is_as_shown {
                self.push(spoken.len(), piece.shown.start + (spoken.end - piece.spoken.start), true);
            } else if spoken == piece.spoken {
                self.push(spoken.len(), piece.shown.end, false);
            }
        }
    }
}

/// Corrections that have to stay together, and the part of the text without corrections that they stand for.
struct Group {
    plain: Range<usize>,
    spoken_bytes: usize,
}

/// A piece that isn't as shown can't be cut, so all of it goes with a correction that has a part of it.
fn groups(plain_pieces: &[SpokenPiece], edits: &[Edit]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for edit in edits {
        let whole = plain_pieces.iter().filter(|piece| !piece.is_as_shown && piece.spoken.start < edit.range.end && edit.range.start < piece.spoken.end);
        let plain = whole.fold(edit.range.clone(), |plain, piece| plain.start.min(piece.spoken.start)..plain.end.max(piece.spoken.end));
        match groups.last_mut().filter(|before| plain.start < before.plain.end) {
            Some(before) => {
                before.spoken_bytes = before.spoken_bytes + (plain.end.max(before.plain.end) - before.plain.end) + edit.spoken.len() - edit.range.len();
                before.plain.end = plain.end.max(before.plain.end);
            }
            None => groups.push(Group { spoken_bytes: plain.len() + edit.spoken.len() - edit.range.len(), plain }),
        }
    }
    groups
}

/// Where the shown text goes on after the first `end` bytes of the one without corrections.
fn shown_before(plain_pieces: &[SpokenPiece], end: usize, shown: &str) -> usize {
    let piece = plain_pieces.iter().find(|piece| piece.spoken.start >= end || piece.spoken.end > end);
    piece.map_or(shown.len(), |piece| piece.shown.start + end.saturating_sub(piece.spoken.start))
}

/// The cleaner leaves words out of what is said and writes others in full, and says nothing about where. So the words that are the same
/// in both, in the same order, are looked for; what stands between them belongs together.
fn aligned(shown: &str, plain: &str) -> Vec<SpokenPiece> {
    let mut pieces = Pieces::default();
    if shown == plain {
        pieces.push(plain.len(), shown.len(), true);
        return pieces.done;
    }
    let (shown_words, plain_words) = (words(shown), words(plain));
    let mut left = (0, 0);
    for (shown_word, plain_word) in common_words(shown, &shown_words, plain, &plain_words) {
        pieces.push_between(shown, left.0..shown_word.start, plain, left.1..plain_word.start);
        pieces.push(plain_word.len(), shown_word.end, true);
        left = (shown_word.end, plain_word.end);
    }
    pieces.push_between(shown, left.0..shown.len(), plain, left.1..plain.len());
    pieces.joined()
}

impl Pieces {
    /// What stands between two common words. Its own ends can be the same, too: `m²` and `m squared` have the `m`.
    fn push_between(&mut self, shown: &str, shown_part: Range<usize>, plain: &str, plain_part: Range<usize>) {
        let (shown_text, plain_text) = (&shown[shown_part.clone()], &plain[plain_part]);
        let start = same_bytes(shown_text.chars(), plain_text.chars());
        let end = same_bytes(shown_text[start..].chars().rev(), plain_text[start..].chars().rev());
        self.push(start, shown_part.start + start, true);
        self.push(plain_text.len() - start - end, shown_part.end - end, false);
        self.push(end, shown_part.end, true);
    }

    /// Neighbours that are both as shown are one piece.
    fn joined(self) -> Vec<SpokenPiece> {
        let mut joined: Vec<SpokenPiece> = Vec::with_capacity(self.done.len());
        for piece in self.done {
            match joined.last_mut().filter(|last| last.is_as_shown && piece.is_as_shown) {
                Some(last) => (last.spoken.end, last.shown.end) = (piece.spoken.end, piece.shown.end),
                None => joined.push(piece),
            }
        }
        joined
    }
}

fn same_bytes(one: impl Iterator<Item = char>, other: impl Iterator<Item = char>) -> usize {
    one.zip(other).take_while(|(one, other)| one == other).map(|(character, _)| character.len_utf8()).sum()
}

fn words(text: &str) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, character) in text.char_indices() {
        match (start, character.is_whitespace()) {
            (None, false) => start = Some(at),
            (Some(from), true) => {
                words.push(from..at);
                start = None;
            }
            _ => {}
        }
    }
    words.extend(start.map(|from| from..text.len()));
    words
}

/// The longest row of words that both texts have in the same order.
fn common_words(shown: &str, shown_words: &[Range<usize>], plain: &str, plain_words: &[Range<usize>]) -> Vec<(Range<usize>, Range<usize>)> {
    let same = |(one, other): &(&Range<usize>, &Range<usize>)| shown[(*one).clone()] == plain[(*other).clone()];
    let first = shown_words.iter().zip(plain_words).take_while(same).count();
    let last = shown_words[first..].iter().rev().zip(plain_words[first..].iter().rev()).take_while(same).count();
    let (shown_middle, plain_middle) = (&shown_words[first..shown_words.len() - last], &plain_words[first..plain_words.len() - last]);

    let mut common: Vec<_> = shown_words[..first].iter().cloned().zip(plain_words[..first].iter().cloned()).collect();
    if shown_middle.len() * plain_middle.len() <= MAX_COMPARISONS {
        // longest[one][other]: of the words from there on.
        let width = plain_middle.len() + 1;
        let mut longest = vec![0_u32; (shown_middle.len() + 1) * width];
        for one in (0..shown_middle.len()).rev() {
            for other in (0..plain_middle.len()).rev() {
                longest[one * width + other] = if same(&(&shown_middle[one], &plain_middle[other])) {
                    longest[(one + 1) * width + other + 1] + 1
                } else {
                    longest[(one + 1) * width + other].max(longest[one * width + other + 1])
                };
            }
        }
        let (mut one, mut other) = (0, 0);
        while one < shown_middle.len() && other < plain_middle.len() {
            if same(&(&shown_middle[one], &plain_middle[other])) {
                common.push((shown_middle[one].clone(), plain_middle[other].clone()));
                (one, other) = (one + 1, other + 1);
            } else if longest[(one + 1) * width + other] >= longest[one * width + other + 1] {
                one += 1;
            } else {
                other += 1;
            }
        }
    }
    common.extend(shown_words[shown_words.len() - last..].iter().cloned().zip(plain_words[plain_words.len() - last..].iter().cloned()));
    common
}
