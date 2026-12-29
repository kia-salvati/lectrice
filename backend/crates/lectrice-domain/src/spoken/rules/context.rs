//! What stands beside a match.

/// Words that have a capital only because a sentence or a title begins with them, so they are no part of a name.
const NO_NAMES: &[&str] = &[
    "A", "About", "After", "All", "Although", "An", "And", "Are", "As", "Ask", "At", "Because", "Before", "Behind", "Both", "But", "By", "Did", "Do", "Does",
    "During", "Even", "For", "From", "Has", "He", "Her", "Here", "His", "How", "However", "I", "If", "In", "Inside", "Is", "It", "Its", "Later", "Like",
    "Many", "Meet", "My", "Near", "Next", "No", "Not", "Now", "Of", "On", "One", "Only", "Or", "Our", "Outside", "Over", "She", "Since", "So", "Some", "Soon",
    "Still", "That", "The", "Their", "Then", "There", "These", "They", "This", "Those", "Through", "To", "Today", "Under", "Until", "Was", "We", "Were",
    "What", "When", "Where", "While", "Who", "Why", "Will", "With", "Without", "Yes", "Yet", "You", "Your",
];

/// They show that the `I` before them is the one who speaks: a ruler or a war has other forms of them.
pub(super) const AFTER_THE_SPEAKER: &[&str] =
    &["am", "believe", "do", "don't", "don’t", "guess", "have", "hope", "know", "mean", "need", "remember", "suppose", "think", "want", "wonder"];

pub(super) fn char_before(text: &str, at: usize) -> Option<char> {
    text[..at].chars().next_back()
}

pub(super) fn char_after(text: &str, at: usize) -> Option<char> {
    text[at..].chars().next()
}

/// The word before `at`, without the space between. Empty when there is none, or no space.
pub(super) fn word_before(text: &str, at: usize) -> &str {
    let before = &text[..at];
    if before.ends_with(char::is_whitespace) { before.split_whitespace().next_back().unwrap_or_default() } else { "" }
}

/// The word after `at`, without the space between and with the signs at its end. Empty when there is none, or no space.
pub(super) fn word_after(text: &str, at: usize) -> &str {
    let after = &text[at..];
    if after.starts_with(char::is_whitespace) { after.split_whitespace().next().unwrap_or_default() } else { "" }
}

pub(super) fn starts_with_capital(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

/// Whether a word of a sentence can be (a part of) a name: `Baker`, but not `Where`.
pub(super) fn can_be_name(word: &str) -> bool {
    starts_with_capital(word) && !NO_NAMES.contains(&word.trim_end_matches(|character: char| !character.is_alphanumeric()))
}
