use lectrice_domain::{AppError, AppResult, ErrorName};

/// With so many failures one after the other it isn't the sentences.
const MAX_IN_A_ROW: u32 = 3;

/// What becomes of a sentence that the voice can't read while nobody listens (exports, prepared chapters): it is left out and counted, as a
/// player does it, until it is the third in a row.
#[derive(Debug, Default)]
pub(crate) struct LeftOut {
    pub count: u32,
    in_a_row: u32,
}

impl LeftOut {
    /// `count` were left out before.
    pub fn after(count: u32) -> Self {
        Self { count, in_a_row: 0 }
    }

    pub fn note_read(&mut self) {
        self.in_a_row = 0;
    }

    /// Leaves out the sentence that failed with `error`, or gives the error back when the work has to stop: at the third in a row, and at
    /// once when it isn't about this sentence.
    pub fn leave_out(&mut self, error: AppError) -> AppResult<()> {
        self.in_a_row += 1;
        if !error.is(ErrorName::SpeechSynthesisFailed) || self.in_a_row == MAX_IN_A_ROW {
            return Err(error);
        }
        self.count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_in_a_row_are_left_out_and_the_third_stops() {
        let mut left_out = LeftOut::after(4);
        let failed = || AppError::new(ErrorName::SpeechSynthesisFailed);
        for _ in 0..3 {
            assert!(left_out.leave_out(failed()).is_ok() && left_out.leave_out(failed()).is_ok());
            left_out.note_read();
        }
        assert_eq!(left_out.count, 10);
        assert!(left_out.leave_out(failed()).is_ok() && left_out.leave_out(failed()).is_ok());
        assert_eq!(left_out.leave_out(failed()).unwrap_err().primary(), ErrorName::SpeechSynthesisFailed);
    }

    #[test]
    fn a_voice_that_is_gone_stops_at_once() {
        let gone = LeftOut::default().leave_out(AppError::new(ErrorName::SpeechEngineUnavailable));
        assert_eq!(gone.unwrap_err().primary(), ErrorName::SpeechEngineUnavailable);
    }
}
