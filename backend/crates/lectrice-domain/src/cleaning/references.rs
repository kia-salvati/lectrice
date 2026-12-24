//! Reference lists: a `References` / `Bibliography` / `Works cited` heading and the entries under it (`[1] …`, `1. …`,
//! `[ABC+77] …`) are taken out. Only the stretch from the first to the last entry goes, so text after a list that has no
//! heading of its own stays.

use std::sync::LazyLock;

use regex::Regex;

use super::line_kinds::starts_lowercase;
use super::page::PageRole;
use super::page_roles::role_for_title;
use crate::cleaned::{CleanedBlock, RemovalRule, RemovedLine};
use crate::deadline::WorkLimits;
use crate::document::BlockKind;
use crate::error::AppResult;

static ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\[(\d{1,4}|[A-Z][A-Za-z+]*\d{2}[a-z]?)\]|\d{1,4}\.(\s|$))").expect("valid regex"));

pub fn take_reference_lists(blocks: &mut Vec<CleanedBlock>, limits: &WorkLimits<'_>) -> AppResult<Vec<RemovedLine>> {
    let entries = blocks.iter().map(|block| limits.check().map(|()| Entry::of(block))).collect::<AppResult<Vec<_>>>()?;
    let ends = list_ends(&entries);
    let mut removed = Vec::new();
    let mut kept = Vec::with_capacity(blocks.len());
    let mut list_until = 0;
    for (index, block) in std::mem::take(blocks).into_iter().enumerate() {
        list_until = list_until.max(ends[index].unwrap_or(0));
        // A figure is never part of a list of references.
        if index < list_until && block.figure.is_none() { removed.extend(removed_lines(block)) } else { kept.push(block) }
    }
    *blocks = kept;
    Ok(removed)
}

/// What a block can be in a list of references.
#[derive(Debug, Clone, Copy)]
struct Entry {
    /// It starts like an entry, also when it is printed as a heading.
    is_entry: bool,
    goes_on: bool,
    is_heading: bool,
    level: Option<u8>,
    names_list: bool,
}

impl Entry {
    fn of(block: &CleanedBlock) -> Self {
        let (text, is_heading) = (shown_text(block), block.kind == BlockKind::Heading);
        Self {
            is_entry: ENTRY.is_match(text.trim_start()),
            goes_on: starts_lowercase(&text),
            is_heading,
            level: block.level,
            names_list: is_heading && role_for_title(&text) == Some(PageRole::Bibliography),
        }
    }
}

/// For each block that is the heading of a list, one past the list's last block. An entry can be named like the heading of a list, and
/// each of them asks about all blocks after it, so they are gone through once, from the end.
fn list_ends(blocks: &[Entry]) -> Vec<Option<usize>> {
    // For each block, the last entry up to it.
    let last_entries: Vec<Option<usize>> = blocks
        .iter()
        .enumerate()
        .scan(None, |last, (index, block)| {
            *last = if block.is_entry { Some(index) } else { *last };
            Some(*last)
        })
        .collect();
    // For each block, one past the last of those from it on that go on with the text above.
    let mut goes_on_until: Vec<usize> = (0..=blocks.len()).collect();
    // The headings after the block that can end a section, each of a higher level than the ones before it: the nearest is the last.
    let mut section_ends: Vec<(u8, usize)> = Vec::new();
    // The first block after this one that is no title over the list.
    let mut opening: Option<usize> = None;
    let mut ends = vec![None; blocks.len()];
    for (index, block) in blocks.iter().enumerate().rev() {
        let list_end = |level: u8| {
            let section_end = section_ends.iter().rev().find(|(next, _)| *next <= level).map_or(blocks.len(), |(_, end)| *end);
            opening.filter(|opening| *opening < section_end && blocks[*opening].is_entry)?;
            let last_entry = last_entries[section_end - 1]?;
            // The last entry's own lines: what goes on in lowercase.
            Some(goes_on_until[last_entry + 1].min(section_end))
        };
        ends[index] = block.level.filter(|_| block.names_list).and_then(list_end);
        if block.goes_on {
            goes_on_until[index] = goes_on_until[index + 1];
        }
        if !block.is_heading || block.is_entry {
            opening = Some(index);
        } else if let Some(level) = block.level {
            section_ends.retain(|(next, _)| *next < level);
            section_ends.push((level, index));
        }
    }
    ends
}

fn removed_lines(block: CleanedBlock) -> impl Iterator<Item = RemovedLine> {
    block.spans.into_iter().map(|span| RemovedLine { page_index: span.page_index, rule: RemovalRule::ReferenceList, text: span.text })
}

fn shown_text(block: &CleanedBlock) -> String {
    block.spans.iter().map(|span| span.text.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaned::TextSpan;
    use crate::cleaning::unlimited;

    fn take(blocks: &mut Vec<CleanedBlock>) -> Vec<RemovedLine> {
        unlimited(|limits| take_reference_lists(blocks, limits))
    }

    fn block(kind: BlockKind, level: Option<u8>, text: &str) -> CleanedBlock {
        CleanedBlock { kind, level, page_index: 1, spans: vec![TextSpan { text: text.into(), page_index: 1, spoken: true }], figure: None }
    }

    fn texts(blocks: &[CleanedBlock]) -> Vec<String> {
        blocks.iter().map(shown_text).collect()
    }

    #[test]
    fn a_reference_list_goes_and_what_follows_it_stays() {
        let mut blocks = vec![
            block(BlockKind::Paragraph, None, "The last words."),
            block(BlockKind::Heading, Some(1), "References"),
            block(BlockKind::Paragraph, None, "[1] Ada Inventa. A Made-Up Book. Nowhere Press, 1950."),
            block(BlockKind::Heading, Some(2), "Further reading"),
            block(BlockKind::ListItem, None, "2. Bo Fictio. Another Title. 1951."),
            block(BlockKind::Paragraph, None, "reprinted in 1960."),
            block(BlockKind::Paragraph, None, "The story goes on without a heading."),
            block(BlockKind::Heading, Some(1), "Appendix A"),
        ];
        let removed = take(&mut blocks);
        assert_eq!(texts(&blocks), ["The last words.", "The story goes on without a heading.", "Appendix A"]);
        assert_eq!(removed.len(), 5);
        assert!(removed.iter().all(|line| line.rule == RemovalRule::ReferenceList));
    }

    #[test]
    fn keyed_entries_printed_as_headings_are_entries_too() {
        let mut blocks = vec![
            block(BlockKind::Heading, Some(1), "Bibliography"),
            block(BlockKind::Heading, Some(1), "[ABC+77]"),
            block(BlockKind::Paragraph, None, "Ada Inventa and others. A Made-Up Book."),
            block(BlockKind::Heading, Some(1), "[DEF80]"),
        ];
        assert_eq!(take(&mut blocks).len(), 4);
        assert!(blocks.is_empty());
    }

    #[test]
    fn a_references_heading_over_prose_stays() {
        let mut blocks = vec![block(BlockKind::Heading, Some(2), "7 Bibliography"), block(BlockKind::Paragraph, None, "This chapter lists the sources.")];
        assert!(take(&mut blocks).is_empty());
        let mut other = vec![block(BlockKind::Heading, Some(1), "Results"), block(BlockKind::Paragraph, None, "[1] is spoken here.")];
        assert!(take(&mut other).is_empty());
        assert_eq!((blocks.len(), other.len()), (2, 2));
    }

    /// The rule as it reads: for each heading of a list, a look through all blocks after it.
    fn list_end(blocks: &[Entry], heading: usize) -> Option<usize> {
        let level = blocks[heading].level.filter(|_| blocks[heading].names_list)?;
        let ends_section = |block: &Entry| block.is_heading && !block.is_entry && block.level.is_some_and(|next| next <= level);
        let section_end = blocks[heading + 1..].iter().position(ends_section).map_or(blocks.len(), |offset| heading + 1 + offset);
        let section = &blocks[heading + 1..section_end];
        section.iter().find(|block| !block.is_heading || block.is_entry).filter(|first| first.is_entry)?;
        let last_entry = section.iter().rposition(|block| block.is_entry)?;
        let tail = section[last_entry + 1..].iter().take_while(|block| block.goes_on).count();
        Some(heading + 1 + last_entry + 1 + tail)
    }

    #[test]
    fn one_walk_finds_the_ends_that_a_look_from_each_heading_finds() {
        let mut seed = 7_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };
        let mut lists = 0;
        for _ in 0..2_000 {
            let blocks: Vec<CleanedBlock> = (0..30)
                .map(|_| {
                    let text = ["References", "1. References", "[1] An entry.", "2. Another.", "goes on here", "Something else", "Results"][next(7) as usize];
                    let is_heading = text.ends_with("References") || next(4) == 0;
                    let kind = if is_heading { BlockKind::Heading } else { BlockKind::Paragraph };
                    block(kind, (is_heading && next(9) > 0).then(|| 1 + next(3) as u8), text)
                })
                .collect();
            let blocks: Vec<Entry> = blocks.iter().map(Entry::of).collect();
            let expected: Vec<Option<usize>> = (0..blocks.len()).map(|index| list_end(&blocks, index)).collect();
            lists += expected.iter().flatten().count();
            assert_eq!(list_ends(&blocks), expected, "{blocks:?}");
        }
        assert!(lists > 5_000, "{lists}");
    }
}
