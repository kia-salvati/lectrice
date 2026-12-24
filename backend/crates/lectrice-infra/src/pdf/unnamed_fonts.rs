//! Some programs (browsers printing to PDF) embed fonts without a name, so nothing says which one is monospace. Their chars
//! do: in a monospace font every char is equally wide.

use std::collections::HashMap;

use lectrice_domain::TextRun;

use super::run_builder::CharInfo;

/// The name given to runs in an unnamed monospace font.
const FIXED_WIDTH_NAME: &str = "UnnamedMono";
/// Fewer measured chars than this prove nothing.
const MIN_CHARS: usize = 60;
const MIN_EQUAL_SHARE: f32 = 0.9;
/// Advances are compared in hundredths of the font size.
const PRECISION: f32 = 100.0;
/// A wider step holds a space or a column gap.
const MAX_ADVANCE: f32 = 1.0;
/// The width of one or two chars says little about the font.
const MAX_UNMEASURED_CHARS: f32 = 2.0;
const ADVANCE_TOLERANCE: f32 = 0.05;
const SAME_BASELINE_TOLERANCE: f32 = 0.5;

/// Char advances per font size, for fonts without a name.
#[derive(Default)]
pub struct UnnamedFonts {
    advances: HashMap<i32, HashMap<i32, usize>>,
    /// The size, left edge and baseline of the char before.
    previous: Option<(i32, f32, f32)>,
}

impl UnnamedFonts {
    pub fn measure(&mut self, character: &CharInfo) {
        let is_space = char::from_u32(character.unicode).is_none_or(|unicode| unicode.is_whitespace() || unicode.is_control());
        if !character.font_name.is_empty() || character.generated || character.slanted.is_some() || is_space || character.font_size <= 0.0 {
            self.previous = None;
            return;
        }
        let size = size_key(character.font_size);
        if let Some((previous_size, left, baseline)) = self.previous
            && previous_size == size
            && (baseline - character.baseline).abs() < SAME_BASELINE_TOLERANCE
        {
            let advance = (character.bounds.left - left) / character.font_size;
            if (0.0..MAX_ADVANCE).contains(&advance) {
                *self.advances.entry(size).or_default().entry((advance * PRECISION).round() as i32).or_default() += 1;
            }
        }
        self.previous = Some((size, character.bounds.left, character.baseline));
    }

    pub fn name_fixed_width(&self, runs: &mut [TextRun]) {
        for run in runs.iter_mut().filter(|run| run.font_name.is_empty()) {
            if self.fixed_advance(size_key(run.font_size)).is_some_and(|advance| has_advance(run, advance)) {
                run.font_name = FIXED_WIDTH_NAME.into();
            }
        }
    }

    /// The one advance (a share of the size) that nearly all chars of this size have.
    fn fixed_advance(&self, size: i32) -> Option<f32> {
        let advances = self.advances.get(&size)?;
        let total: usize = advances.values().sum();
        // Rounding can put equal advances into two neighbouring steps.
        let with_next = |step: i32| advances[&step] + advances.get(&(step + 1)).unwrap_or(&0);
        let step = advances.keys().copied().max_by_key(|step| with_next(*step))?;
        (total >= MIN_CHARS && with_next(step) as f32 >= total as f32 * MIN_EQUAL_SHARE).then(|| (step as f32 + 0.5) / PRECISION)
    }
}

/// Other unnamed fonts can share the size (a table beside the listings): the run itself must be as wide as its chars.
fn has_advance(run: &TextRun, advance: f32) -> bool {
    let chars = run.text.trim_end().chars().count() as f32;
    let measured = run.bbox.width() / (chars * run.font_size);
    chars <= MAX_UNMEASURED_CHARS || (measured - advance).abs() <= ADVANCE_TOLERANCE
}

fn size_key(size: f32) -> i32 {
    (size * 10.0).round() as i32
}

#[cfg(test)]
mod tests {
    use lectrice_domain::BoundingBox;

    use super::*;

    fn fonts(advance: impl Fn(usize) -> f32) -> UnnamedFonts {
        let mut fonts = UnnamedFonts::default();
        let mut left = 0.0;
        for index in 0..100 {
            let bounds = BoundingBox { left, bottom: 0.0, right: left + 5.0, top: 10.0 };
            let font_name = String::new();
            fonts.measure(&CharInfo { unicode: 'a' as u32, generated: false, hyphen: false, font_name, font_size: 10.0, bounds, baseline: 2.0, slanted: None });
            left += advance(index);
        }
        fonts
    }

    #[test]
    fn equal_advances_mean_a_monospace_font() {
        assert!(fonts(|_| 6.0).fixed_advance(100).is_some_and(|advance| (advance - 0.6).abs() < 0.02));
        assert_eq!(fonts(|index| 3.0 + (index % 5) as f32).fixed_advance(100), None);
        assert_eq!(fonts(|_| 6.0).fixed_advance(120), None, "nothing measured at that size");
    }
}
