//! How long it is quiet between two sentences that are read. The one rule for the player, the export, the phone and a book that a helper
//! computer speaks: the clips themselves hold no pause, it is added when one is given out. Page and phone count with the same numbers
//! (`shared-cases/pauses.json`).

use serde::{Deserialize, Serialize};

use crate::document::{Block, BlockKind, Document, ReadAloud, Sentence};
use crate::ids::SentenceId;
use crate::quiet::{Commas, EDGE_AFTER_MS, EDGE_BEFORE_MS, samples_of};
use crate::speech::Audio;

/// So much quiet two clips in a row have without a pause.
const IN_THE_CLIPS_MS: u32 = EDGE_AFTER_MS + EDGE_BEFORE_MS;

/// How a setting sounds. Whoever wants another sound changes numbers only here, and the same ones in `shared-cases/pauses.json` and
/// `time-left.json`, by which page and phone are tested.
struct Sound {
    /// From the last word to the next one, at 1x.
    sentence_ms: u32,
    paragraph_ms: u32,
    title_ms: u32,
    commas: Commas,
    /// How many characters of the spoken text are read in a second at 1x, with these commas and without the pauses above. Between what was
    /// measured with technical books and with plain prose (`lectrice-infra/tests/speech_pauses.rs`): numbers and names take longer.
    chars_per_second: f64,
}

/// Measured with cut commas: 17.0 to 18.1 (books), 19.4 to 20.5 (prose).
const SHORT: Sound =
    Sound { sentence_ms: IN_THE_CLIPS_MS, paragraph_ms: IN_THE_CLIPS_MS, title_ms: IN_THE_CLIPS_MS, commas: Commas::AFifth, chars_per_second: 18.0 };
/// Chosen by ear: a book gets 10 to 14 % longer, and with `LONG` 18 to 24 %. Measured with these commas: 16.4 to 17.5 (books), 18.6 to 19.6
/// (prose).
const NATURAL: Sound = Sound { sentence_ms: 400, paragraph_ms: 700, title_ms: 850, commas: Commas::UpToMs(200), chars_per_second: 17.5 };
const LONG: Sound = Sound { sentence_ms: 650, paragraph_ms: 1_050, title_ms: 1_100, commas: Commas::WHOLE, chars_per_second: CLIP_CHARS_PER_SECOND };

/// The same for the clips as they are cached, whatever the setting. Measured: 15.9 to 16.9 (books), 17.8 to 19.0 (prose).
pub const CLIP_CHARS_PER_SECOND: f64 = 17.0;

/// The listener's setting. `Short` is how it was before there was one, so it stands for a missing value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PauseStyle {
    #[default]
    Short,
    Natural,
    Long,
}

/// What lies between two sentences that are read one after the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PauseKind {
    /// Also between two items of a list.
    Sentence,
    Paragraph,
    /// One of the two is a heading.
    Title,
}

impl PauseStyle {
    pub const ALL: [Self; 3] = [Self::Short, Self::Natural, Self::Long];

    /// The setting's name on the wire.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Natural => "natural",
            Self::Long => "long",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.name() == name)
    }

    const fn sound(self) -> Sound {
        match self {
            Self::Short => SHORT,
            Self::Natural => NATURAL,
            Self::Long => LONG,
        }
    }

    /// From the last word to the next one, at 1x.
    pub const fn quiet_ms(self, kind: PauseKind) -> u32 {
        match kind {
            PauseKind::Sentence => self.sound().sentence_ms,
            PauseKind::Paragraph => self.sound().paragraph_ms,
            PauseKind::Title => self.sound().title_ms,
        }
    }

    /// The part of [`Self::quiet_ms`] that the clips don't have.
    pub const fn added_ms(self, kind: PauseKind) -> u32 {
        self.quiet_ms(kind).saturating_sub(IN_THE_CLIPS_MS)
    }

    /// How many characters of the spoken text are read in a second at 1x, without the added pauses.
    pub const fn chars_per_second(self) -> f64 {
        self.sound().chars_per_second
    }

    /// Whether a clip is heard as it is cached when no pause comes after it.
    pub fn leaves_clips_alone(self) -> bool {
        self.sound().commas == Commas::WHOLE
    }

    /// Turns a clip as it is cached into what is heard: with the commas of this setting and `pause_ms` of silence at its end.
    pub fn finish(self, clip: Audio, pause_ms: u32) -> Audio {
        let mut heard = if self.leaves_clips_alone() { clip } else { self.sound().commas.shape(clip) };
        heard.samples.resize(heard.samples.len() + samples_of(pause_ms, heard.sample_rate), 0.0);
        heard
    }
}

/// The pause after a sentence. `None` when nothing that is read comes after it, and for one that has nothing to say itself.
pub fn pause_after(document: &Document, sentence_id: SentenceId, read_aloud: ReadAloud) -> Option<PauseKind> {
    let blocks = &document.blocks;
    let is_asked = |sentence: &Sentence| sentence.id == sentence_id;
    let own = blocks.iter().position(|block| block.sentences.iter().chain(&block.cue).any(is_asked))?;
    if blocks[own].sentences.iter().chain(&blocks[own].cue).any(|sentence| is_asked(sentence) && sentence.is_silent()) {
        return None;
    }
    if read_aloud.sentences_of(&blocks[own]).iter().any(|sentence| sentence.id > sentence_id && !sentence.is_silent()) {
        return Some(PauseKind::Sentence);
    }
    let is_heard = |block: &Block| read_aloud.sentences_of(block).iter().any(|sentence| !sentence.is_silent());
    let next = own + 1 + blocks[own + 1..].iter().position(is_heard)?;
    Some(between(blocks, own, next))
}

/// The same for each of `read`, sentences with the index of their block in the order they are read.
pub fn pauses_in(blocks: &[Block], read: &[(usize, &Sentence)]) -> Vec<Option<PauseKind>> {
    let mut next = None;
    let mut pauses: Vec<Option<PauseKind>> = read
        .iter()
        .rev()
        .map(|&(own, sentence)| {
            if sentence.is_silent() {
                return None;
            }
            next.replace(own).map(|next| between(blocks, own, next))
        })
        .collect();
    pauses.reverse();
    pauses
}

fn between(blocks: &[Block], own: usize, next: usize) -> PauseKind {
    if own == next {
        return PauseKind::Sentence;
    }
    match (blocks[own].kind, blocks[next].kind) {
        (BlockKind::Heading, _) | (_, BlockKind::Heading) => PauseKind::Title,
        (BlockKind::ListItem, BlockKind::ListItem) => PauseKind::Sentence,
        _ => PauseKind::Paragraph,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::ids::DocumentId;

    const SHARED_CASES: &str = "../../../shared-cases";
    const SPOKEN: char = 's';

    /// Page and phone run the same files; a missing one must not pass unseen.
    pub(crate) fn shared_cases<T: for<'de> Deserialize<'de>>(file: &str) -> T {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SHARED_CASES).join(file);
        serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))).unwrap()
    }

    #[derive(Deserialize)]
    pub(crate) struct CaseBlock {
        pub kind: BlockKind,
        pub sentences: String,
    }

    /// Every sentence says its number, unless it is silent.
    pub(crate) fn document_of(blocks: &[CaseBlock]) -> Document {
        let mut ids = (0..).map(SentenceId);
        let mut sentence = |text: &str, speech_text| Sentence { id: ids.next().unwrap(), text: text.into(), page_index: 1, speech_text };
        let blocks = blocks.iter().zip(0..).map(|(block, id)| Block {
            id,
            kind: block.kind,
            level: None,
            page_index: 1,
            spoken: block.kind.is_spoken_by_default(),
            text: None,
            sentences: block.sentences.chars().map(|sign| sentence("Some words.", (sign != SPOKEN).then(String::new))).collect(),
            cue: block.kind.cue_text().map(|cue| sentence(cue, None)),
            image: None,
        });
        Document {
            blocks: blocks.collect(),
            id: DocumentId::parse(&"a".repeat(64)).unwrap(),
            title: "T".into(),
            source_file_name: "t.pdf".into(),
            page_count: 1,
            cleaner_version: 1,
            pages: Vec::new(),
            toc: Vec::new(),
        }
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Cases {
        in_the_clips: InTheClips,
        quiet_ms: HashMap<PauseStyle, HashMap<String, u32>>,
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    struct InTheClips {
        after: u32,
        before: u32,
    }

    #[derive(Deserialize)]
    struct Case {
        name: String,
        #[serde(flatten)]
        read_aloud: ReadAloud,
        blocks: Vec<CaseBlock>,
        after: Vec<(u32, Option<String>)>,
    }

    fn kind(name: &str) -> PauseKind {
        match name {
            "sentence" => PauseKind::Sentence,
            "paragraph" => PauseKind::Paragraph,
            "title" => PauseKind::Title,
            other => panic!("{other}"),
        }
    }

    #[test]
    fn the_shared_cases_hold() {
        let Cases { cases, .. } = shared_cases("pauses.json");
        for Case { name, read_aloud, blocks, after } in cases {
            let document = document_of(&blocks);
            let read: Vec<(usize, &Sentence)> = document.read_in_order(read_aloud).collect();
            let pauses = pauses_in(&document.blocks, &read);
            let heard: Vec<(u32, Option<PauseKind>)> =
                read.iter().zip(pauses).filter(|((_, sentence), _)| !sentence.is_silent()).map(|((_, sentence), pause)| (sentence.id.0, pause)).collect();
            let expected: Vec<(u32, Option<PauseKind>)> = after.iter().map(|(id, name)| (*id, name.as_deref().map(kind))).collect();
            assert_eq!(heard, expected, "{name}");
            for (id, pause) in expected {
                assert_eq!(pause_after(&document, SentenceId(id), read_aloud), pause, "{name}, sentence {id}");
            }
        }
    }

    #[test]
    fn the_shared_lengths_hold() {
        let Cases { in_the_clips, quiet_ms, .. } = shared_cases("pauses.json");
        assert_eq!((in_the_clips.after, in_the_clips.before), (EDGE_AFTER_MS, EDGE_BEFORE_MS));
        for style in PauseStyle::ALL {
            for (name, ms) in &quiet_ms[&style] {
                assert_eq!(style.quiet_ms(kind(name)), *ms, "{style:?} {name}");
                assert_eq!(style.added_ms(kind(name)), ms - IN_THE_CLIPS_MS, "{style:?} {name}");
            }
            assert_eq!(quiet_ms[&style].len(), 3);
            assert_eq!((PauseStyle::from_name(style.name()), serde_json::to_value(style).unwrap()), (Some(style), style.name().into()));
        }
        assert_eq!((PauseStyle::from_name("Long"), PauseStyle::default()), (None, PauseStyle::Short));
    }

    #[test]
    fn a_silent_sentence_and_one_that_is_not_there_have_no_pause() {
        let block = |kind, sentences: &str| CaseBlock { kind, sentences: sentences.into() };
        let document = document_of(&[block(BlockKind::Paragraph, "-s"), block(BlockKind::Code, "s"), block(BlockKind::Paragraph, "s")]);
        let after = |id| pause_after(&document, SentenceId(id), ReadAloud::default());
        assert_eq!((after(0), after(1), after(99)), (None, Some(PauseKind::Paragraph), None));
        // Asked for although the setting leaves it out: the cue comes next.
        assert_eq!(after(2), Some(PauseKind::Sentence));
    }
}
