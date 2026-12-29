//! The quiet parts of a clip. A voice makes them as long as it likes; here they are brought to lengths that the pauses ([`crate::pauses`]) can
//! count on. Only quiet is ever taken out, never a sound.

use crate::speech::Audio;

/// What stays before the first word and after the last one.
pub const EDGE_BEFORE_MS: u32 = 60;
pub const EDGE_AFTER_MS: u32 = 90;
/// The longest quiet inside a sentence in the cache. The speech library takes "3.5" for the end of a sentence and waits nearly a second there.
const MAX_INSIDE_MS: u32 = 400;
/// The speech library's own rule, which every clip went through before there were pauses: a quiet part longer than this is cut to a fifth.
const COMMA_FROM_MS: u32 = 200;
const COMMA_DIVISOR: usize = 5;
/// A sample up to this counts as quiet, there as here.
const QUIET_LEVEL: f32 = 0.01;
const MS_PER_SECOND: u64 = 1_000;

/// The clip as it is cached and sent: without a pause, and with commas as long as the voice makes them, up to a limit.
pub fn neutral(audio: Audio) -> Audio {
    let limit = |ms| samples_of(ms, audio.sample_rate);
    let (before, after, inside) = (limit(EDGE_BEFORE_MS), limit(EDGE_AFTER_MS), limit(MAX_INSIDE_MS));
    shape(audio, |place, length| {
        length.min(match place {
            Place::Before => before,
            Place::After => after,
            Place::Inside => inside,
            Place::Everywhere => before + after,
        })
    })
}

/// How long it is quiet at commas and other stops inside a sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commas {
    /// As they were before there were pauses.
    AFifth,
    /// As the voice makes them, but no longer than this.
    UpToMs(u32),
}

impl Commas {
    /// As they are in a [`neutral`] clip.
    pub const WHOLE: Self = Self::UpToMs(MAX_INSIDE_MS);

    /// Brings the commas of a neutral clip to this length.
    pub fn shape(self, audio: Audio) -> Audio {
        let limit = |ms| samples_of(ms, audio.sample_rate);
        match self {
            Self::AFifth => {
                let from = limit(COMMA_FROM_MS);
                shape(audio, |place, length| if place == Place::Inside && length > from { length / COMMA_DIVISOR } else { length })
            }
            Self::UpToMs(ms) => {
                let longest = limit(ms);
                shape(audio, |place, length| if place == Place::Inside { length.min(longest) } else { length })
            }
        }
    }
}

pub fn samples_of(ms: u32, sample_rate: u32) -> usize {
    usize::try_from(u64::from(ms) * u64::from(sample_rate) / MS_PER_SECOND).unwrap_or(usize::MAX)
}

/// Where in the clip a quiet part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Before,
    Inside,
    After,
    /// There is no sound at all.
    Everywhere,
}

/// Cuts every quiet part to the length that `kept` gives. What goes is as far from the sounds as can be, so none of them is clipped.
fn shape(audio: Audio, kept: impl Fn(Place, usize) -> usize) -> Audio {
    let Audio { samples, sample_rate } = audio;
    let mut shaped = Vec::with_capacity(samples.len());
    let mut at = 0;
    while at < samples.len() {
        let is_quiet = |sample: &f32| sample.abs() <= QUIET_LEVEL;
        let sound = samples[at..].iter().take_while(|sample| !is_quiet(sample)).count();
        let quiet = samples[at + sound..].iter().take_while(|sample| is_quiet(sample)).count();
        let (from, to) = (at + sound, at + sound + quiet);
        shaped.extend_from_slice(&samples[at..from]);
        let place = match (from == 0, to == samples.len()) {
            (true, true) => Place::Everywhere,
            (true, false) => Place::Before,
            (false, true) => Place::After,
            (false, false) => Place::Inside,
        };
        let kept = kept(place, quiet).min(quiet);
        let first = match place {
            Place::Before => 0,
            Place::Inside => kept / 2,
            Place::After | Place::Everywhere => kept,
        };
        shaped.extend_from_slice(&samples[from..from + first]);
        shaped.extend_from_slice(&samples[to - (kept - first)..to]);
        at = to;
    }
    Audio { samples: shaped, sample_rate }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;
    const SOUND: f32 = 0.5;

    /// At 1 000 samples a second: positive numbers are ms of sound, negative ones of quiet.
    fn clip(parts: &[i32]) -> Audio {
        let samples = parts.iter().flat_map(|&ms| vec![if ms > 0 { SOUND } else { 0.0 }; ms.unsigned_abs() as usize]).collect();
        Audio { samples, sample_rate: RATE }
    }

    #[test]
    fn edges_and_long_quiet_parts_are_cut_and_all_else_stays() {
        assert_eq!(neutral(clip(&[-300, 200, -210, 100, -790, 50, -500])), clip(&[-60, 200, -210, 100, -400, 50, -90]));
        assert_eq!(neutral(clip(&[-20, 200, -400, 100, -30])), clip(&[-20, 200, -400, 100, -30]), "shorter ones are not made longer");
    }

    #[test]
    fn a_clip_without_quiet_without_sound_or_with_nothing_is_no_trouble() {
        for (made, expected) in [(&[700][..], &[700][..]), (&[-900], &[-150]), (&[-100], &[-100]), (&[], &[]), (&[-300, 1, -300], &[-60, 1, -90])] {
            assert_eq!(neutral(clip(made)), clip(expected), "{made:?}");
        }
    }

    #[test]
    fn neutral_twice_is_neutral_once() {
        let once = neutral(clip(&[-300, 200, -790, 50, -500]));
        assert_eq!(neutral(once.clone()), once);
    }

    #[test]
    fn short_commas_are_a_fifth_and_the_edges_stay() {
        assert_eq!(Commas::AFifth.shape(clip(&[-60, 200, -300, 100, -200, 50, -90])), clip(&[-60, 200, -60, 100, -200, 50, -90]));
        // The edges of a clip of an older version can be longer.
        assert_eq!(Commas::AFifth.shape(clip(&[-250, 200, -250])), clip(&[-250, 200, -250]));
    }

    #[test]
    fn commas_can_have_a_limit_of_their_own() {
        assert_eq!(Commas::UpToMs(200).shape(clip(&[-60, 200, -300, 100, -150, 50, -400, 9, -90])), clip(&[-60, 200, -200, 100, -150, 50, -200, 9, -90]));
        let neutral = neutral(clip(&[-300, 200, -790, 50, -500]));
        assert_eq!(Commas::WHOLE.shape(neutral.clone()), neutral);
    }

    #[test]
    fn what_goes_is_the_middle_of_a_pause_and_the_far_end_of_an_edge() {
        let faint = |from: usize, to: usize| (from..to).map(|at| at as f32 / 1e6).collect::<Vec<f32>>();
        let samples = [faint(0, 300), vec![SOUND], faint(0, 1_000), vec![SOUND], faint(0, 300)].concat();
        let expected = [faint(240, 300), vec![SOUND], faint(0, 200), faint(800, 1_000), vec![SOUND], faint(0, 90)].concat();
        assert_eq!(neutral(Audio { samples, sample_rate: RATE }).samples, expected);
    }

    /// The voice's own noise in a pause stays under the level; a sound is over it, also a negative one.
    #[test]
    fn the_level_is_the_speech_librarys() {
        let samples = [vec![0.01; 300], vec![-0.0101; 5], vec![-0.01; 300]].concat();
        assert_eq!(neutral(Audio { samples, sample_rate: RATE }).samples.len(), 60 + 5 + 90);
    }

    #[test]
    fn a_length_in_samples_fits_any_rate() {
        assert_eq!((samples_of(60, 24_000), samples_of(90, 24_000), samples_of(1, 999), samples_of(5, 0)), (1_440, 2_160, 0, 0));
    }
}
