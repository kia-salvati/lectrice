//! Where a footnote is shown: right after the block that carries its mark. A note whose mark isn't found stays at the foot of its
//! page's text. Notes that the book prints in a section of their own at the end of a chapter stay in that section.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::cleaned::{CleanedBlock, TextSpan};
use crate::document::BlockKind;

const RAISED: [(char, char); 35] = [
    ('⁰', '0'),
    ('¹', '1'),
    ('²', '2'),
    ('³', '3'),
    ('⁴', '4'),
    ('⁵', '5'),
    ('⁶', '6'),
    ('⁷', '7'),
    ('⁸', '8'),
    ('⁹', '9'),
    ('ᵃ', 'a'),
    ('ᵇ', 'b'),
    ('ᶜ', 'c'),
    ('ᵈ', 'd'),
    ('ᵉ', 'e'),
    ('ᶠ', 'f'),
    ('ᵍ', 'g'),
    ('ʰ', 'h'),
    ('ⁱ', 'i'),
    ('ʲ', 'j'),
    ('ᵏ', 'k'),
    ('ˡ', 'l'),
    ('ᵐ', 'm'),
    ('ⁿ', 'n'),
    ('ᵒ', 'o'),
    ('ᵖ', 'p'),
    ('ʳ', 'r'),
    ('ˢ', 's'),
    ('ᵗ', 't'),
    ('ᵘ', 'u'),
    ('ᵛ', 'v'),
    ('ʷ', 'w'),
    ('ˣ', 'x'),
    ('ʸ', 'y'),
    ('ᶻ', 'z'),
];

/// Shows a mark small: digits and letters as raised characters. Signs like `*` are small as they are.
pub fn raised(mark: &str) -> String {
    mark.chars().map(|character| RAISED.iter().find(|(_, plain)| *plain == character).map_or(character, |(raised, _)| *raised)).collect()
}

/// Letters shown small (`ᵃ`, `ᵃ,ᵇ`).
pub fn is_raised_mark(text: &str) -> bool {
    let is_raised_letter = |character: char| RAISED.iter().any(|(raised, plain)| *raised == character && plain.is_alphabetic());
    text.starts_with(is_raised_letter) && text.chars().all(|character| character == ',' || is_raised_letter(character))
}

/// The marks in a stretch of unspoken text (`¹`, `²,³`, `*`), lowered again.
pub fn marks_in(text: &str) -> impl Iterator<Item = String> {
    let lowered: String = text.chars().map(|character| RAISED.iter().find(|(raised, _)| *raised == character).map_or(character, |(_, plain)| *plain)).collect();
    lowered.split([',', ' ']).map(|mark| mark.trim_matches(['.', '(', ')']).to_string()).filter(|mark| !mark.is_empty()).collect::<Vec<_>>().into_iter()
}

/// The mark a note starts with.
pub fn mark_of(note: &CleanedBlock) -> Option<String> {
    let first = note.spans.first().filter(|span| note.kind == BlockKind::Footnote && !span.spoken)?;
    marks_in(&first.text).next()
}

/// Moves each block of `notes` (indexes into `blocks`) after the nearest block before it with its mark. The search ends at an
/// earlier note with the same mark: numbers start again in every chapter.
pub fn place_footnotes(blocks: Vec<CleanedBlock>, notes: &[usize], is_mark: impl Fn(&[TextSpan], usize) -> bool) -> Vec<CleanedBlock> {
    let is_note: HashSet<usize> = notes.iter().copied().collect();
    // Both by mark and in the order of the book, so each note looks its place up instead of reading the book backwards.
    let mut carriers: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, block) in blocks.iter().enumerate().filter(|(_, block)| !matches!(block.kind, BlockKind::Footnote | BlockKind::Code | BlockKind::Table)) {
        let raised = (0..block.spans.len()).filter(|span| is_mark(&block.spans, *span));
        for mark in raised.flat_map(|span| marks_in(&block.spans[span].text)) {
            carriers.entry(mark).or_default().push(index);
        }
    }
    let mut in_order = notes.to_vec();
    in_order.sort_unstable();
    let mut notes_with: HashMap<String, Vec<usize>> = HashMap::new();
    for note in in_order {
        if let Some(mark) = mark_of(&blocks[note]) {
            notes_with.entry(mark).or_default().push(note);
        }
    }
    let last_before = |indexes: Option<&Vec<usize>>, note: usize| {
        let indexes = indexes?;
        indexes.partition_point(|index| *index < note).checked_sub(1).map(|last| indexes[last])
    };
    let mut notes_after: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &note in notes {
        let carrier = mark_of(&blocks[note]).and_then(|mark| {
            let carrier = last_before(carriers.get(&mark), note)?;
            let same_mark = last_before(notes_with.get(&mark), note);
            same_mark.is_none_or(|earlier| earlier < carrier).then_some(carrier)
        });
        notes_after.entry(carrier.unwrap_or(note)).or_default().push(note);
    }
    let mut blocks: Vec<Option<CleanedBlock>> = blocks.into_iter().map(Some).collect();
    let mut placed = Vec::with_capacity(blocks.len());
    for index in 0..blocks.len() {
        if !is_note.contains(&index) {
            placed.extend(blocks[index].take());
        }
        for note in notes_after.get(&index).into_iter().flatten() {
            placed.extend(blocks[*note].take());
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: BlockKind, parts: &[(&str, bool)]) -> CleanedBlock {
        let spans = parts.iter().map(|(text, spoken)| TextSpan { text: (*text).into(), page_index: 1, spoken: *spoken }).collect();
        CleanedBlock { kind, level: None, page_index: 1, spans, figure: None }
    }

    fn text(words: &str, mark: &str) -> CleanedBlock {
        block(BlockKind::Paragraph, &[(words, true), (mark, false)])
    }

    fn note(mark: &str, words: &str) -> CleanedBlock {
        block(BlockKind::Footnote, &[(mark, false), (words, true)])
    }

    fn order(blocks: Vec<CleanedBlock>) -> Vec<String> {
        let notes: Vec<usize> = (0..blocks.len()).filter(|index| blocks[*index].kind == BlockKind::Footnote).collect();
        let placed = place_footnotes(blocks, &notes, |spans, index| !spans[index].spoken);
        placed.iter().map(|block| block.spans.iter().find(|span| span.spoken).map(|span| span.text.clone()).unwrap_or_default()).collect()
    }

    #[test]
    fn a_note_follows_the_paragraph_with_its_mark() {
        let blocks =
            vec![text("one", "¹"), text("two", "²,³"), text("three", "*"), note("¹ ", "first"), note("² ", "second"), note("³ ", "third"), note("*", "sign")];
        assert_eq!(order(blocks), ["one", "first", "two", "second", "third", "three", "sign"]);
    }

    #[test]
    fn a_note_without_a_mark_stays_and_numbers_start_again() {
        let blocks =
            vec![text("one", "¹"), note("¹ ", "first"), text("two", ""), note("¹ ", "lost"), text("three", "¹"), text("four", ""), note("¹ ", "again")];
        assert_eq!(order(blocks), ["one", "first", "two", "lost", "three", "again", "four"]);
    }

    #[test]
    fn tens_of_thousands_of_notes_with_marks_of_their_own_are_placed_at_once() {
        let count = 60_000;
        let blocks: Vec<CleanedBlock> =
            (0..count).map(|index| text("words", &index.to_string())).chain((0..count).rev().map(|index| note(&format!("{index} "), "note"))).collect();
        let notes: Vec<usize> = (count..2 * count).collect();
        let started = std::time::Instant::now();
        let placed = place_footnotes(blocks, &notes, |spans, index| !spans[index].spoken);
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "took {:?}", started.elapsed());
        assert_eq!(placed.len(), 2 * count);
        assert!(placed.chunks(2).all(|pair| pair[0].kind == BlockKind::Paragraph && mark_of(&pair[1]) == marks_in(&pair[0].spans[1].text).next()));
    }

    #[test]
    fn a_note_is_placed_as_reading_the_book_backwards_would_place_it() {
        // A small alphabet of marks, so marks repeat, miss their text and meet earlier notes with the same mark.
        let mut seed = 7_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };
        for _ in 0..200 {
            let blocks: Vec<CleanedBlock> = (0..40)
                .map(|_| {
                    let mark = ["1", "2", "3", "*", ""][next(5) as usize];
                    if next(3) == 0 { note(&format!("{mark} "), "note") } else { text("words", mark) }
                })
                .collect();
            let notes: Vec<usize> = (0..blocks.len()).filter(|index| blocks[*index].kind == BlockKind::Footnote).collect();
            let is_mark = |spans: &[TextSpan], index: usize| !spans[index].spoken;
            let carrier_of = |note: usize| {
                let mark = mark_of(&blocks[note])?;
                let same_mark = |index: &usize| blocks[*index].kind == BlockKind::Footnote && mark_of(&blocks[*index]).as_ref() == Some(&mark);
                let carries = |index: &usize| blocks[*index].kind != BlockKind::Footnote && marks_in(&blocks[*index].spans[1].text).any(|other| other == mark);
                (0..note).rev().take_while(|index| !same_mark(index)).find(carries)
            };
            let mut expected: Vec<usize> = Vec::new();
            for index in 0..blocks.len() {
                expected.extend((!notes.contains(&index)).then_some(index));
                expected.extend(notes.iter().filter(|note| carrier_of(**note).unwrap_or(**note) == index));
            }
            let expected: Vec<CleanedBlock> = expected.into_iter().map(|index| blocks[index].clone()).collect();
            assert_eq!(place_footnotes(blocks.clone(), &notes, is_mark), expected);
        }
    }

    #[test]
    fn marks_are_raised_and_found_again() {
        assert_eq!([raised("12"), raised("iv"), raised("*")], ["¹²", "ⁱᵛ", "*"]);
        assert_eq!(marks_in("¹²,³ ").collect::<Vec<_>>(), ["12", "3"]);
        assert_eq!(marks_in("ⁱᵛ. ").collect::<Vec<_>>(), ["iv"]);
    }
}
