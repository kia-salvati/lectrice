//! How long the real voices speak for the longest sentence that a computer makes for a phone (`MAX_SPOKEN_LENGTH`). They need the bundles in
//! `models/`: `cargo test -p lectrice-infra --test longest_sentence -- --ignored --nocapture --test-threads 1` prints what was measured.

use std::path::{Path, PathBuf};
use std::time::Instant;

use lectrice_domain::{CorrectionChoices, Corrections, Sentence, SentenceId, SpeechEngine, SpeechRequest, VoiceId, spoken_form};
use lectrice_infra::{KokoroSettings, KokoroSpeechEngine, KokoroVariant};
use lectrice_link::limits::{MAX_CLIP_SECONDS, MAX_SPOKEN_LENGTH, spoken_length};
use lectrice_link::speakable_text;

const THREADS: u32 = 8;
/// Short enough to try every voice.
const SHORT: usize = 300;
/// The bundle that is the usual choice, with the voices that need longest (found with `how_fast_every_voice_speaks`), then the others with the
/// slowest one.
const USUAL: (&str, KokoroVariant) = ("kokoro-lectrice-q8-multi-lang-v1_0", KokoroVariant::Int8);
const SLOWEST_FIRST: [&str; 3] = ["af_nicole", "am_michael", "bm_george"];
const OTHERS: [(&str, KokoroVariant); 2] = [("kokoro-multi-lang-v1_0", KokoroVariant::Fp32), ("kokoro-lectrice-w8-multi-lang-v1_0", KokoroVariant::Int8)];

/// Invented. A sentence is made of these until it is as long as it may be.
const KINDS: [(&str, &[&str]); 6] = [
    (
        "prose",
        &[
            "the lamp stood on the table beside the window and the sea was quiet",
            "Marta tied her scarf twice before she took the matches from the tin box",
            "nobody in the village had asked the old ferryman where he went at night",
            "the path behind the bakery leads down to a canal that has lost its name",
        ],
    ),
    ("commas", &["a red door, two blue chairs, one green lamp", "bread, salt, honey, tea", "rain, wind, fog, and then, at last, sun"]),
    (
        "numbers",
        &[
            "in 1984 the town counted 12,480 people and 3,215 houses",
            "version 4.12 of the plan has 1,024 pages in 37 parts",
            "about 78% of the 650 boats were older than 25 years",
            "house 118 stands 2,350 metres from bridge 9",
        ],
    ),
    (
        "money",
        &[
            "the new bridge cost $3.5 million",
            "the lamp was sold for £240 and the boat for €1,250.75",
            "the town owes $17,300 to the baker",
            "a ticket is $4.20",
        ],
    ),
    (
        "dates",
        &["the ferry sank on 14 March 1987 at 6:45 p.m.", "the school was closed from 1914 to 1918", "the market is held on Dec. 24, 2025, at 10:30 a.m."],
    ),
    (
        "abbreviations",
        &[
            "Dr. Smith and Mrs. Hill of the U.S. office wrote to the BBC",
            "the NGO sent its PDF to the EU, the UN, and the FBI",
            "Prof. Lane lives at 12 Mill St. near the YMCA",
            "the lamps, chairs, etc. were made by Hill & Co. for the BBC",
            "Henry VIII, i.e. the king, is shown on CNN and on ITV",
        ],
    ),
];

/// As the computer gets it from a phone.
fn sent(text: &str) -> String {
    let sentence = Sentence { id: SentenceId(0), text: format!("{text}."), page_index: 0, speech_text: None };
    speakable_text(spoken_form(&sentence, &Corrections::chosen(&CorrectionChoices::default())).text())
}

fn sentence_of(clauses: &[&str], longest: usize) -> String {
    let mut text = clauses[0].to_string();
    for clause in clauses.iter().cycle().skip(1) {
        let longer = format!("{text} and {clause}");
        if spoken_length(&sent(&longer)) > longest {
            break;
        }
        text = longer;
    }
    sent(&text)
}

fn engine((bundle, variant): (&str, KokoroVariant)) -> Option<KokoroSpeechEngine> {
    let model_dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../models").join(bundle);
    if !model_dir.is_dir() {
        return None;
    }
    println!("{bundle}");
    Some(KokoroSpeechEngine::load(&KokoroSettings { model_dir, variant, num_threads: THREADS, provider: "cpu".into() }).unwrap())
}

/// The seconds of sound of the longest sentences of each kind.
fn speak(engine: &KokoroSpeechEngine, voice: &str, longest: usize) -> Vec<f64> {
    KINDS
        .into_iter()
        .map(|(kind, clauses)| {
            let text = sentence_of(clauses, longest);
            let length = spoken_length(&text);
            let started = Instant::now();
            let audio = engine.synthesize(SpeechRequest { text, voice_id: VoiceId::new(voice) }).unwrap();
            let seconds = audio.samples.len() as f64 / f64::from(audio.sample_rate);
            let (said, work) = (length as f64 / seconds, started.elapsed().as_secs_f64());
            println!("{voice:<12} {kind:<14} length {length:>5}: {seconds:>6.1} s of sound, {said:>5.1} a second, made in {work:>5.1} s");
            seconds
        })
        .collect()
}

#[test]
#[ignore = "speaks for minutes with the real voices"]
fn the_longest_sentence_of_a_phone_fits_its_clip_in_the_slowest_voices() {
    let voices = SLOWEST_FIRST.map(|voice| (USUAL, voice)).into_iter().chain(OTHERS.map(|bundle| (bundle, SLOWEST_FIRST[0])));
    for (bundle, voice) in voices {
        let Some(engine) = engine(bundle) else { continue };
        assert!(speak(&engine, voice, MAX_SPOKEN_LENGTH).into_iter().all(|seconds| seconds < f64::from(MAX_CLIP_SECONDS)), "{voice}");
    }
}

#[test]
#[ignore = "speaks for minutes with the real voices"]
fn how_fast_every_voice_speaks() {
    let Some(engine) = engine(USUAL) else { return };
    let mut voices: Vec<(f64, String)> =
        engine.voices().iter().map(|voice| (speak(&engine, voice.id.as_str(), SHORT).iter().sum(), voice.id.to_string())).collect();
    voices.sort_by(|one, other| other.0.total_cmp(&one.0));
    let slowest: Vec<&str> = voices.iter().map(|(_, voice)| voice.as_str()).take(SLOWEST_FIRST.len()).collect();
    assert_eq!(slowest, SLOWEST_FIRST);
}
