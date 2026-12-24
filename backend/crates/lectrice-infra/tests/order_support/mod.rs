#![allow(dead_code)]

//! The order check: compares a cleaned document with a reference text of each page and counts blocks that are
//! misplaced, missing or doubled. It shares no code with the cleaner. References come from two places: the
//! order PDFium reports the characters in (the PDF's own drawing order) and poppler's `pdftotext`, which works the
//! reading order out from the page geometry by itself. Only letters and digits are compared, so spaces, hyphens and
//! quotes the cleaner changes don't count.

pub mod places;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::process::Command;

use lectrice_domain::{BlockKind, CleanedBlock, CleanedDocument, PdfContent, RemovalRule};
use unicode_normalization::UnicodeNormalization;

/// Texts are matched by pieces of this many characters…
const GRAM: usize = 10;
/// …and an unexplained gap in the reference counts as missing from this many characters on.
const MIN_MISSING: usize = 10;

/// The reference text of each page, letters and digits only, by 1-based page number.
pub type Reference = BTreeMap<u32, Vec<char>>;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Findings {
    /// Page pieces of blocks that were compared.
    pub compared: usize,
    /// Blocks outside the longest run of blocks that follows the reference.
    pub misplaced: Vec<(u32, String)>,
    /// Blocks whose own text jumps back in the reference (lines of two columns mixed into one paragraph).
    pub scrambled: Vec<(u32, String)>,
    /// Reference text that is in no block and in no removed line.
    pub missing: Vec<(u32, String)>,
    /// Block text the reference has fewer copies of.
    pub doubled: Vec<(u32, String)>,
}

impl Findings {
    pub fn is_clean(&self) -> bool {
        self.misplaced.is_empty() && self.scrambled.is_empty() && self.missing.is_empty() && self.doubled.is_empty()
    }

    pub fn counts(&self) -> [usize; 5] {
        [self.compared, self.misplaced.len(), self.scrambled.len(), self.missing.len(), self.doubled.len()]
    }
}

pub fn letters(text: &str) -> Vec<char> {
    text.nfkc().filter(|character| character.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

pub fn drawing_order(content: &PdfContent) -> Reference {
    let mut pages: Reference = content.pages.iter().map(|page| (page.index, Vec::new())).collect();
    for run in &content.runs {
        pages.entry(run.pdf_page).or_default().extend(letters(&run.text));
    }
    pages
}

/// `None` when poppler isn't installed or can't read the file.
pub fn poppler_order(pdf: &Path) -> Option<Reference> {
    Some(poppler_text(pdf)?.into_iter().map(|(page, text)| (page, letters(&text))).collect())
}

/// The text of each page as poppler reads it.
pub fn poppler_text(pdf: &Path) -> Option<BTreeMap<u32, String>> {
    let output = Command::new("pdftotext").args(["-enc", "UTF-8"]).arg(pdf).arg("-").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    output.status.success().then(|| text.split('\u{c}').zip(1..).map(|(page, index)| (index, page.to_string())).collect())
}

/// Footnotes move to the end of the block that was open when their page ended, by rule, so they are only checked for
/// missing and doubled text.
fn is_footnote(block: &CleanedBlock) -> bool {
    block.kind == BlockKind::Footnote
}

pub fn check(cleaned: &CleanedDocument, reference: &Reference) -> Findings {
    let mut findings = Findings::default();
    let mut removed: HashMap<u32, Vec<Vec<char>>> = HashMap::new();
    for line in &cleaned.removed {
        removed.entry(line.page_index).or_default().push(letters(&line.text));
    }
    let mut pieces: BTreeMap<u32, Vec<(Vec<char>, bool)>> = BTreeMap::new();
    for block in &cleaned.blocks {
        let mut by_page: BTreeMap<u32, String> = BTreeMap::new();
        for span in &block.spans {
            by_page.entry(span.page_index).or_default().push_str(&span.text);
        }
        for (page, text) in by_page {
            let text = letters(&text);
            if !text.is_empty() {
                pieces.entry(page).or_default().push((text, is_footnote(block)));
            }
        }
    }
    let empty = Vec::new();
    for (page, text) in reference {
        let blocks = pieces.get(page).map_or(&[][..], Vec::as_slice);
        check_page(*page, text, blocks, removed.get(page).unwrap_or(&empty), &mut findings);
    }
    findings
}

fn check_page(page: u32, reference: &[char], blocks: &[(Vec<char>, bool)], removed: &[Vec<char>], findings: &mut Findings) {
    let mut matcher = Matcher::new(reference);
    let mut positions: Vec<(usize, usize, String)> = Vec::new();
    // Long texts first: a short label must not take the place of the same words inside a paragraph.
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(blocks[*index].0.len()));
    let mut located: Vec<Vec<(usize, usize)>> = vec![Vec::new(); blocks.len()];
    for index in order {
        let (text, _) = &blocks[index];
        let found = matcher.place(text);
        if found.doubled >= GRAM.min(text.len()) {
            findings.doubled.push((page, excerpt(text)));
        }
        located[index] = found.segments;
    }
    for (index, (text, footnote)) in blocks.iter().enumerate() {
        let segments = &located[index];
        let Some((start, length)) = segments.iter().copied().max_by_key(|(_, length)| *length) else { continue };
        if *footnote {
            continue;
        }
        findings.compared += 1;
        if segments.windows(2).any(|pair| pair[1].0 < pair[0].0) {
            findings.scrambled.push((page, excerpt(text)));
        }
        positions.push((start, length, excerpt(text)));
    }
    let kept = longest_rising(&positions.iter().map(|(start, _, _)| *start).collect::<Vec<_>>());
    findings.misplaced.extend(positions.iter().enumerate().filter(|(index, _)| !kept.contains(index)).map(|(_, (_, _, text))| (page, text.clone())));
    removed.iter().for_each(|text| {
        matcher.place(text);
    });
    let mut start = 0;
    while start < reference.len() {
        let length = matcher.used[start..].iter().take_while(|used| !**used).count();
        if length >= MIN_MISSING {
            findings.missing.push((page, excerpt(&reference[start..start + length])));
        }
        start += length + 1;
    }
}

struct Placed {
    /// `(start in the reference, length)` in block order.
    segments: Vec<(usize, usize)>,
    doubled: usize,
}

struct Matcher<'a> {
    reference: &'a [char],
    grams: HashMap<&'a [char], Vec<usize>>,
    used: Vec<bool>,
}

impl<'a> Matcher<'a> {
    fn new(reference: &'a [char]) -> Self {
        let mut grams: HashMap<&[char], Vec<usize>> = HashMap::new();
        for (start, gram) in reference.windows(GRAM).enumerate() {
            grams.entry(gram).or_default().push(start);
        }
        Self { reference, grams, used: vec![false; reference.len()] }
    }

    /// Finds `text` in the unused part of the reference, whole if possible, else in as few pieces as possible.
    fn place(&mut self, text: &[char]) -> Placed {
        let mut segments = Vec::new();
        let mut doubled = 0;
        let mut at = 0;
        while at < text.len() {
            let rest = &text[at..];
            let candidates: Vec<usize> = match rest.get(..GRAM) {
                Some(gram) => self.grams.get(gram).cloned().unwrap_or_default(),
                None => (0..=self.reference.len().saturating_sub(rest.len())).filter(|start| self.reference[*start..].starts_with(rest)).collect(),
            };
            let free = candidates.iter().map(|start| (*start, self.free_length(*start, rest))).filter(|(_, length)| *length >= GRAM.min(rest.len()));
            let expected = segments.last().map_or(0, |(start, length): &(usize, usize)| start + length);
            let best = free.max_by_key(|(start, length)| (*length, std::cmp::Reverse(start.abs_diff(expected))));
            match best {
                Some((start, length)) => {
                    self.used[start..start + length].fill(true);
                    segments.push((start, length));
                    at += length;
                }
                None => {
                    doubled += usize::from(!candidates.is_empty());
                    at += 1;
                }
            }
        }
        Placed { segments, doubled }
    }

    fn free_length(&self, start: usize, text: &[char]) -> usize {
        self.reference[start..].iter().zip(&self.used[start..]).zip(text).take_while(|((reference, used), character)| !**used && reference == character).count()
    }
}

/// The indexes of a longest strictly rising subsequence.
fn longest_rising(values: &[usize]) -> Vec<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; values.len()];
    for index in 0..values.len() {
        let place = tails.partition_point(|tail| values[*tail] < values[index]);
        previous[index] = place.checked_sub(1).map(|before| tails[before]);
        if place == tails.len() {
            tails.push(index);
        } else {
            tails[place] = index;
        }
    }
    let mut kept = Vec::new();
    let mut next = tails.last().copied();
    while let Some(index) = next {
        kept.push(index);
        next = previous[index];
    }
    kept
}

/// For the local report only (`LECTRICE_ORDER_DETAILS`): the first letters of a finding.
fn excerpt(text: &[char]) -> String {
    text.iter().take(40).collect()
}

pub fn removed_by_rule(cleaned: &CleanedDocument) -> Vec<(RemovalRule, usize)> {
    let mut counts: Vec<(RemovalRule, usize)> = Vec::new();
    for line in &cleaned.removed {
        match counts.iter_mut().find(|(rule, _)| *rule == line.rule) {
            Some((_, count)) => *count += 1,
            None => counts.push((line.rule, 1)),
        }
    }
    counts
}
