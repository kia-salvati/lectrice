//! Rule 11: heading titles and levels. A heading that matches an outline item near its page takes
//! the outline's casing and level (book A prints `WHAT IS LIGHT AND SHADOW?`). Other headings get
//! the level that outline-matched headings of the same size have, or one below the nearest larger
//! matched size, or else their size rank.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::pdf::OutlineItem;

/// Outline items may point one page before or after the printed heading.
pub(super) const PAGE_SLACK: u32 = 1;
const MAX_LEVEL: u8 = 4;
const SIZE_BUCKET: f32 = 2.0;

/// Words that number a heading rather than name it: `Chapter 1`, `PART I`, `3:`.
static NUMBERING_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(chapter|part|appendix|\d+|[a-z]|x{0,3}(ix|iv|v?i{1,3}|v))$").expect("valid regex"));

/// A heading as printed: its joined lines, the page it starts on and its largest font size.
#[derive(Debug, Clone, PartialEq)]
pub struct RawHeading {
    pub text: String,
    pub page: u32,
    pub size: f32,
}

/// The shown title and level of each heading, in the same order.
pub fn name_headings(outline: &[OutlineItem], headings: &[RawHeading]) -> Vec<(String, u8)> {
    let by_words = OutlineByWords::of(outline);
    let matches: Vec<Option<&OutlineItem>> = headings.iter().map(|heading| by_words.first_near(heading)).collect();
    let levels = LevelsBySize::of(headings, &matches);
    headings
        .iter()
        .zip(matches)
        .map(|(heading, matched)| match matched {
            Some(item) => (item.title.clone(), item.level.min(MAX_LEVEL)),
            None => (heading.text.clone(), levels.of_unmatched(size_bucket(heading.size))),
        })
        .collect()
}

/// A book can have as many bookmarks as headings, so each heading looks its bookmark up.
struct OutlineByWords<'a> {
    outline: &'a [OutlineItem],
    /// For the words of a title and the page it points to, the index of the first such item.
    first: HashMap<String, HashMap<Option<u32>, usize>>,
}

impl<'a> OutlineByWords<'a> {
    fn of(outline: &'a [OutlineItem]) -> Self {
        let mut first: HashMap<String, HashMap<Option<u32>, usize>> = HashMap::new();
        for (index, item) in outline.iter().enumerate() {
            first.entry(core_words(&item.title)).or_default().entry(item.pdf_page).or_insert(index);
        }
        first.remove("");
        Self { outline, first }
    }

    /// The first item with the heading's words that points near its page, or to no page.
    fn first_near(&self, heading: &RawHeading) -> Option<&'a OutlineItem> {
        let pages = self.first.get(&core_words(&heading.text))?;
        let near = heading.page.saturating_sub(PAGE_SLACK)..=heading.page.saturating_add(PAGE_SLACK);
        near.map(Some).chain([None]).filter_map(|page| pages.get(&page)).min().map(|index| &self.outline[*index])
    }
}

/// The most common outline level of the matched headings, per size bucket.
fn matched_level_by_size(headings: &[RawHeading], matches: &[Option<&OutlineItem>]) -> HashMap<i32, u8> {
    let mut counts: HashMap<(i32, u8), usize> = HashMap::new();
    for (heading, matched) in headings.iter().zip(matches) {
        if let Some(item) = matched {
            *counts.entry((size_bucket(heading.size), item.level.min(MAX_LEVEL))).or_default() += 1;
        }
    }
    let mut best: HashMap<i32, (u8, usize)> = HashMap::new();
    for ((bucket, level), count) in counts {
        let entry = best.entry(bucket).or_insert((level, count));
        if count > entry.1 || (count == entry.1 && level < entry.0) {
            *entry = (level, count);
        }
    }
    best.into_iter().map(|(bucket, (level, _))| (bucket, level)).collect()
}

/// What the sizes of the headings say about their levels.
struct LevelsBySize {
    matched: HashMap<i32, u8>,
    /// The sizes in `matched`, the largest first, each with the deepest level that it or a larger one has.
    deepest: Vec<(i32, u8)>,
    /// The sizes of all headings, the largest first.
    ranks: Vec<i32>,
}

impl LevelsBySize {
    fn of(headings: &[RawHeading], matches: &[Option<&OutlineItem>]) -> Self {
        let largest_first = |mut sizes: Vec<i32>| {
            sizes.sort_unstable_by(|left, right| right.cmp(left));
            sizes.dedup();
            sizes
        };
        let matched = matched_level_by_size(headings, matches);
        let mut deepest_yet = 0;
        let deepest = largest_first(matched.keys().copied().collect()).into_iter().map(|size| {
            deepest_yet = matched[&size].max(deepest_yet);
            (size, deepest_yet)
        });
        Self { deepest: deepest.collect(), ranks: largest_first(headings.iter().map(|heading| size_bucket(heading.size)).collect()), matched }
    }

    /// The level that matched headings of this size have, else one below that of the larger ones, else by the rank of the size.
    fn of_unmatched(&self, bucket: i32) -> u8 {
        if let Some(level) = self.matched.get(&bucket) {
            return *level;
        }
        let larger = self.deepest.partition_point(|(size, _)| *size > bucket);
        let below_larger = larger.checked_sub(1).map(|last| self.deepest[last].1 + 1);
        let by_rank = || (self.ranks.partition_point(|rank| *rank > bucket) + 1).min(usize::from(MAX_LEVEL)) as u8;
        below_larger.unwrap_or_else(by_rank).min(MAX_LEVEL)
    }
}

fn size_bucket(size: f32) -> i32 {
    (size * SIZE_BUCKET).round() as i32
}

/// Lowercase words without punctuation and without the leading numbering words.
pub(super) fn core_words(text: &str) -> String {
    let lowered = text.to_lowercase();
    let words: Vec<&str> = lowered.split(|character: char| !character.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let first_name_word = words.iter().position(|word| !NUMBERING_WORD.is_match(word)).unwrap_or(words.len());
    words[first_name_word..].join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str, level: u8, page: u32) -> OutlineItem {
        OutlineItem { title: title.into(), level, pdf_page: Some(page) }
    }

    fn heading(text: &str, page: u32, size: f32) -> RawHeading {
        RawHeading { text: text.into(), page, size }
    }

    #[test]
    fn outline_casing_and_level_win_when_the_words_match_nearby() {
        let outline = [item("PART I Introduction", 1, 25), item("Chapter 1 What Is Light and Shadow?", 2, 27), item("The Aim?", 3, 28)];
        let headings = [heading("I INTRODUCTION", 25, 30.0), heading("1 WHAT IS LIGHT AND SHADOW?", 27, 30.0), heading("THE AIM?", 28, 24.75)];
        let names = name_headings(&outline, &headings);
        assert_eq!(names[0], ("PART I Introduction".into(), 1));
        assert_eq!(names[1], ("Chapter 1 What Is Light and Shadow?".into(), 2));
        assert_eq!(names[2], ("The Aim?".into(), 3));
    }

    #[test]
    fn unmatched_headings_follow_matched_sizes() {
        let outline = [item("1: Lighthouse primer", 1, 11), item("Important lighthouse background", 2, 11)];
        let headings = [
            heading("1: Lighthouse primer", 11, 20.7),
            heading("Important lighthouse background", 11, 14.3),
            heading("Orchestration", 11, 12.0),
            heading("Lamps", 40, 14.3),
        ];
        let levels: Vec<u8> = name_headings(&outline, &headings).into_iter().map(|(_, level)| level).collect();
        assert_eq!(levels, [1, 2, 3, 2]);
    }

    #[test]
    fn without_an_outline_levels_follow_the_size_rank() {
        let names = name_headings(&[], &[heading("Big", 1, 20.0), heading("Small", 1, 12.0)]);
        assert_eq!(names, [("Big".into(), 1), ("Small".into(), 2)]);
    }

    #[test]
    fn far_away_outline_items_do_not_match() {
        let names = name_headings(&[item("Conclusion", 3, 34)], &[heading("CONCLUSION", 90, 12.0)]);
        assert_eq!(names[0].0, "CONCLUSION");
    }

    #[test]
    fn a_heading_takes_the_bookmark_and_the_level_that_a_look_through_all_of_them_finds() {
        let mut seed = 7_u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % below
        };
        let words = ["Tides", "Oil", "Chapter 3", "Wicks and Oil"];
        for _ in 0..2_000 {
            let outline: Vec<OutlineItem> = (0..next(12))
                .map(|index| OutlineItem {
                    title: format!("{index}. {}", words[next(4) as usize]),
                    level: 1 + next(6) as u8,
                    pdf_page: (next(5) > 0).then(|| next(12)),
                })
                .collect();
            let headings: Vec<RawHeading> = (0..next(12)).map(|_| heading(words[next(4) as usize], next(12), 8.0 + next(8) as f32)).collect();

            let first_match = |heading: &RawHeading| {
                let is_near = |item: &OutlineItem| item.pdf_page.is_none_or(|page| page.abs_diff(heading.page) <= PAGE_SLACK);
                let core = core_words(&heading.text);
                outline.iter().find(|item| !core.is_empty() && core_words(&item.title) == core && is_near(item))
            };
            let matches: Vec<Option<&OutlineItem>> = headings.iter().map(first_match).collect();
            let matched = matched_level_by_size(&headings, &matches);
            let mut sizes: Vec<i32> = headings.iter().map(|heading| size_bucket(heading.size)).collect();
            sizes.sort_unstable_by_key(|size| std::cmp::Reverse(*size));
            sizes.dedup();
            let expected: Vec<(String, u8)> = headings
                .iter()
                .zip(&matches)
                .map(|(heading, found)| {
                    let size = size_bucket(heading.size);
                    let below_larger = matched.iter().filter(|(larger, _)| **larger > size).map(|(_, level)| level + 1).max();
                    let rank = sizes.iter().position(|other| *other <= size).unwrap() as u8 + 1;
                    let level = matched.get(&size).copied().or(below_larger).unwrap_or(rank);
                    found.map_or((heading.text.clone(), level.min(MAX_LEVEL)), |item| (item.title.clone(), item.level.min(MAX_LEVEL)))
                })
                .collect();
            assert_eq!(name_headings(&outline, &headings), expected);
        }
    }
}
