//! The quiet in what the real voice says. They need the bundles in `models/`: `cargo test -p lectrice-infra --test speech_pauses -- --ignored
//! --nocapture` also prints what was measured.

mod invented_books;

use std::path::{Path, PathBuf};

use invented_books::{ALL, document};
use lectrice_domain::quiet::{Commas, neutral, samples_of};
use lectrice_domain::{Audio, PauseStyle, ReadAloud, SpeechEngine, SpeechRequest, VoiceId, pauses_in};
use lectrice_infra::{KokoroSettings, KokoroSpeechEngine, KokoroVariant};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};

const THREADS: u32 = 4;
const VOICE: &str = "af_heart";
/// Its speaker number in the bundle.
const SPEAKER: i32 = 3;
const QUIET: f32 = 0.01;
/// The bundles the apps offer, as far as they are here: the full model, and the faster one that is the usual choice.
const BUNDLES: [(&str, KokoroVariant, &str); 2] =
    [("kokoro-multi-lang-v1_0", KokoroVariant::Fp32, "model.onnx"), ("kokoro-lectrice-q8-multi-lang-v1_0", KokoroVariant::Int8, "model.int8.onnx")];

const SENTENCES: [&str; 12] = [
    "The lamp was lit.",
    "Nobody had asked her to do it, but she went.",
    "Marta tied her scarf twice, took the matches from the tin box, and closed the door behind her.",
    "Most cities are not built for it; they are built for arriving.",
    "The new bridge cost $3.5 million and took four years.",
    "Before you drill any holes, check the following points:",
    "\u{201c}Four hundred and twelve,\u{201d} said the boy, without looking up.",
    "On Walking Slowly",
    "And yet the slow walker finds a path, because every city, however busy, has a back side: a lane behind the bakery, a canal nobody has renamed, a row of garages with one blue door.",
    "Did the ferry, after all, come back?",
    "Table 4 shows the readings from 6 a.m. to noon.",
    "No.",
];

fn model_dir(bundle: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../models").join(bundle)
}

fn engine(bundle: &str, variant: KokoroVariant) -> KokoroSpeechEngine {
    KokoroSpeechEngine::load(&KokoroSettings { model_dir: model_dir(bundle), variant, num_threads: THREADS, provider: "cpu".into() }).unwrap()
}

/// sherpa-onnx itself, as the engine made its clips before there were pauses.
fn library(bundle: &str, model_file: &str) -> OfflineTts {
    let file = |name: &str| Some(model_dir(bundle).join(name).to_str().unwrap().to_string());
    let kokoro = OfflineTtsKokoroModelConfig {
        model: file(model_file),
        voices: file("voices.bin"),
        tokens: file("tokens.txt"),
        lexicon: file("lexicon-us-en.txt"),
        data_dir: file("espeak-ng-data"),
        ..OfflineTtsKokoroModelConfig::default()
    };
    let model = OfflineTtsModelConfig { kokoro, num_threads: 4, provider: Some("cpu".into()), ..OfflineTtsModelConfig::default() };
    OfflineTts::create(&OfflineTtsConfig { model, ..OfflineTtsConfig::default() }).unwrap()
}

fn say(engine: &KokoroSpeechEngine, text: &str) -> Audio {
    engine.synthesize(SpeechRequest { text: text.into(), voice_id: VoiceId::new(VOICE) }).unwrap()
}

fn ms(samples: usize, audio: &Audio) -> u32 {
    u32::try_from(samples * 1_000 / audio.sample_rate as usize).unwrap()
}

fn length(audio: &Audio) -> u32 {
    ms(audio.samples.len(), audio)
}

/// Before the first sound, the longest between two sounds, and after the last one, in ms.
fn quiet_parts(audio: &Audio) -> (u32, u32, u32) {
    let is_sound = |sample: &f32| sample.abs() > QUIET;
    let first = audio.samples.iter().position(is_sound).unwrap();
    let last = audio.samples.iter().rposition(is_sound).unwrap();
    let inside = audio.samples[first..=last].split(is_sound).map(<[f32]>::len).max().unwrap_or_default();
    (ms(first, audio), ms(inside, audio), ms(audio.samples.len() - last - 1, audio))
}

/// `Short` is what everybody heard until now.
#[test]
#[ignore = "loads the real Kokoro models"]
fn short_is_as_long_as_the_speech_library_made_it() {
    for (bundle, variant, model_file) in BUNDLES {
        let (engine, library) = (engine(bundle, variant), library(bundle, model_file));
        for text in SENTENCES {
            let cut = GenerationConfig { sid: SPEAKER, ..GenerationConfig::default() };
            let theirs = library.generate_with_config(text, &cut, None::<fn(&[f32], f32) -> bool>).unwrap();
            let theirs = Audio { samples: theirs.samples().to_vec(), sample_rate: 24_000 };
            let made = say(&engine, text);
            let ours = Commas::AFifth.shape(made.clone());
            println!(
                "{bundle} {:3} characters: library {:5} ms {:?}, neutral {:5} ms {:?}, short {:5} ms",
                text.len(),
                length(&theirs),
                quiet_parts(&theirs),
                length(&made),
                quiet_parts(&made),
                length(&ours)
            );
            assert!(length(&theirs).abs_diff(length(&ours)) <= 100, "{text}");
            let (before, inside, after) = quiet_parts(&made);
            assert!(before <= 60 && after <= 90 && inside <= 400, "{text}");
            assert_eq!(neutral(made.clone()), made);
        }
    }
}

/// How long the three texts are with each setting, and how many characters of them are read in a second.
#[test]
#[ignore = "loads the real Kokoro models"]
fn the_growth_and_the_speed_of_reading() {
    for (bundle, variant, _) in BUNDLES {
        let engine = engine(bundle, variant);
        for (number, (name, blocks)) in (1..).zip(ALL) {
            let document = document(number, blocks);
            let read: Vec<_> = document.read_in_order(ReadAloud::default()).collect();
            let characters: usize = read.iter().map(|(_, sentence)| sentence.spoken_text().chars().count()).sum();
            let clips: Vec<Audio> = read.iter().map(|(_, sentence)| say(&engine, sentence.spoken_text())).collect();
            let mut short_total = 0;
            for style in PauseStyle::ALL {
                let clip = |audio: &Audio| style.finish(audio.clone(), 0).samples.len();
                let speech: usize = clips.iter().map(clip).sum();
                let pauses: usize = pauses_in(&document.blocks, &read).into_iter().flatten().map(|kind| samples_of(style.added_ms(kind), 24_000)).sum();
                let total = speech + pauses;
                if style == PauseStyle::Short {
                    short_total = total;
                }
                println!(
                    "{bundle} {name} {style:?}: {characters} characters, {} sentences, speech {:.1} s ({:.2} characters a second), with pauses {:.1} s, {:+.1} %",
                    clips.len(),
                    speech as f64 / 24_000.0,
                    characters as f64 / (speech as f64 / 24_000.0),
                    total as f64 / 24_000.0,
                    (total as f64 / short_total as f64 - 1.0) * 100.0
                );
            }
        }
    }
}
