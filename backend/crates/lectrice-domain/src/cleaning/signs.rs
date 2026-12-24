//! The sign beside a note (`i` in a circle, `!` in a triangle) can be drawn as a small shape with a letter of the page's text on
//! it. The letter belongs to the drawing: read as text it would run into the first word of the note.

use crate::pdf::{BoundingBox, GraphicKind, PageGraphic, TextRun};

/// Other letters and numbers in circles name steps and answers, and ticks mark the items of a list.
const SIGN_LETTERS: [char; 5] = ['i', '!', '?', 'ℹ', '⚠'];
/// A sign's shape is about as wide as high, and at most this many times the size of its letter.
const MAX_SIDE_RATIO: f32 = 4.0;
const MIN_SIDE_RATIO: f32 = 0.9;
const MAX_SIDES_RATIO: f32 = 1.5;
/// The note starts at most this many sizes of the letter right of the shape.
const MAX_NOTE_GAP_RATIO: f32 = 3.0;
const MIN_NOTE_LETTERS: usize = 3;
/// More text or shapes than this on a page are no page of notes.
const MAX_RUNS: usize = 3_000;
const MAX_SHAPES: usize = 500;
const MAX_SIGNS: usize = 50;
const SLACK: f32 = 1.0;

/// The letters of signs, and all other runs in their order.
pub fn take_signs<'a>(runs: Vec<&'a TextRun>, graphics: &[&PageGraphic]) -> (Vec<&'a TextRun>, Vec<&'a TextRun>) {
    let letters = runs.iter().filter(|run| is_sign_letter(run)).count();
    if !(1..=MAX_SIGNS).contains(&letters) || runs.len() > MAX_RUNS {
        return (Vec::new(), runs);
    }
    let shapes = graphics.iter().filter(|graphic| !matches!(graphic.kind, GraphicKind::Image { .. })).map(|graphic| graphic.bbox);
    // A page can have a text of many thousand digits, and hundreds of shapes: each is looked through once.
    let notes: Vec<&TextRun> = runs.iter().copied().filter(|run| has_words(run)).collect();
    let shapes: Vec<(BoundingBox, f32)> = shapes.filter(is_square).take(MAX_SHAPES).filter_map(|shape| Some((shape, gap_to_note(&shape, &notes)?))).collect();
    let is_sign = |letter: &TextRun| {
        let size = letter.font_size;
        shapes.iter().any(|(shape, gap)| {
            let is_small = shape.height() <= size * MAX_SIDE_RATIO && shape.height() >= size * MIN_SIDE_RATIO;
            is_small && holds(shape, letter) && *gap <= size * MAX_NOTE_GAP_RATIO
        })
    };
    runs.iter().copied().partition(|run| is_sign_letter(run) && is_sign(run))
}

fn is_sign_letter(run: &TextRun) -> bool {
    let mut characters = run.text.trim().chars();
    matches!((characters.next(), characters.next()), (Some(letter), None) if SIGN_LETTERS.contains(&letter))
}

fn is_square(bbox: &BoundingBox) -> bool {
    let (width, height) = (bbox.width(), bbox.height());
    width > 0.0 && height > 0.0 && width.max(height) <= width.min(height) * MAX_SIDES_RATIO
}

fn holds(shape: &BoundingBox, letter: &TextRun) -> bool {
    let middle = (letter.bbox.left + letter.bbox.right) / 2.0;
    (shape.left..=shape.right).contains(&middle) && letter.baseline >= shape.bottom - SLACK && letter.baseline <= shape.top
}

fn has_words(run: &TextRun) -> bool {
    run.text.chars().filter(|character| character.is_alphabetic()).take(MIN_NOTE_LETTERS).count() == MIN_NOTE_LETTERS
}

/// How far right of the shape the nearest text beside it starts.
fn gap_to_note(shape: &BoundingBox, notes: &[&TextRun]) -> Option<f32> {
    let beside = notes.iter().filter(|note| note.bbox.bottom < shape.top && note.bbox.top > shape.bottom);
    beside.map(|note| note.bbox.left - shape.right).filter(|gap| *gap >= -SLACK).reduce(f32::min)
}
