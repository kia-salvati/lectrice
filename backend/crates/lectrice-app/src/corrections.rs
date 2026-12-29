//! "Words from Lectrice", the list of corrections of what is spoken: `ListCorrections`, `SwitchCorrection`. They work without a speech
//! engine, and what is chosen counts from the next sentence that is asked for.

use std::sync::Arc;

use lectrice_domain::{AppError, AppResult, CorrectionEntry, CorrectionStore, ErrorName, correction_entries, correction_entry};
use tracing::info;

use crate::{RequestContext, UseCase};

/// The whole list, in the order to show.
pub struct ListCorrections {
    corrections: Arc<dyn CorrectionStore>,
}

impl ListCorrections {
    pub fn new(corrections: Arc<dyn CorrectionStore>) -> Self {
        Self { corrections }
    }
}

impl UseCase for ListCorrections {
    const NAME: &'static str = "ListCorrections";
    type Args = ();
    type Output = Vec<CorrectionEntry>;

    fn run(&self, ctx: &RequestContext, _args: ()) -> AppResult<Vec<CorrectionEntry>> {
        let entries = correction_entries(&self.corrections.choices());
        info!(service = Self::NAME, request_id = %ctx.request_id, entries = entries.len(), on = entries.iter().filter(|entry| entry.on).count(), "corrections listed");
        Ok(entries)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchCorrectionArgs {
    pub id: String,
    pub on: bool,
}

/// Switches one entry of the list, for every book.
pub struct SwitchCorrection {
    corrections: Arc<dyn CorrectionStore>,
}

impl SwitchCorrection {
    pub fn new(corrections: Arc<dyn CorrectionStore>) -> Self {
        Self { corrections }
    }
}

impl UseCase for SwitchCorrection {
    const NAME: &'static str = "SwitchCorrection";
    type Args = SwitchCorrectionArgs;
    type Output = CorrectionEntry;

    fn run(&self, ctx: &RequestContext, args: SwitchCorrectionArgs) -> AppResult<CorrectionEntry> {
        let SwitchCorrectionArgs { id, on } = args;
        let not_found = || AppError::new(ErrorName::CorrectionNotFound);
        let entry = correction_entry(&id, &self.corrections.choices()).ok_or_else(not_found)?;
        info!(service = Self::NAME, request_id = %ctx.request_id, correction = %entry.id, on, "switching a correction");
        let choices = self.corrections.update(&mut |choices| choices.switch(&id, on))?;
        correction_entry(&id, &choices).ok_or_else(not_found)
    }
}

#[cfg(test)]
pub(crate) mod fakes {
    use std::sync::Mutex;

    use lectrice_domain::CorrectionChoices;

    use super::*;

    /// Everything on until something is switched.
    #[derive(Default)]
    pub(crate) struct MemoryCorrections(Mutex<CorrectionChoices>);

    impl CorrectionStore for MemoryCorrections {
        fn choices(&self) -> CorrectionChoices {
            self.0.lock().unwrap().clone()
        }

        fn update(&self, change: &mut dyn FnMut(&mut CorrectionChoices)) -> AppResult<CorrectionChoices> {
            let mut choices = self.0.lock().unwrap();
            change(&mut choices);
            Ok(choices.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fakes::MemoryCorrections;

    #[test]
    fn a_switched_entry_is_off_in_the_list_and_comes_back() {
        let store = Arc::new(MemoryCorrections::default());
        let (list, switch) = (ListCorrections::new(store.clone()), SwitchCorrection::new(store));
        let ctx = RequestContext::new("test");
        let off = || list.run(&ctx, ()).unwrap().into_iter().filter(|entry| !entry.on).map(|entry| entry.id).collect::<Vec<_>>();
        assert!(off().is_empty());
        let money = |on| switch.run(&ctx, SwitchCorrectionArgs { id: "money".into(), on }).unwrap();
        assert!(!money(false).on && !money(false).on);
        assert_eq!(off(), ["money"]);
        assert!(money(true).on);
        assert!(off().is_empty());
    }

    #[test]
    fn an_unknown_entry_is_not_found_and_not_kept() {
        let store = Arc::new(MemoryCorrections::default());
        let error = SwitchCorrection::new(store.clone()).run(&RequestContext::new("test"), SwitchCorrectionArgs { id: "of-tomorrow".into(), on: false });
        assert_eq!(error.unwrap_err().primary(), ErrorName::CorrectionNotFound);
        assert!(store.choices().for_backup().off.is_empty());
    }
}
