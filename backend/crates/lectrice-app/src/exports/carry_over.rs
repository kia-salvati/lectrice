//! An unfinished export whose book was cleaned again meanwhile. Its sentences have other numbers then, and some say something else.

use lectrice_domain::{Document, ExportRange, ExportRecord, ExportStage, ExportedText, PlaceFinder, SentenceId, SentenceMark, text_hash};

use super::plan::{ExportPlan, ExportStep, PlanOptions, export_plan, spoken_chars};

/// The text an export is made from: that of `document`, with the ends of the range as places that are found in another cleaning, too.
pub(super) fn exported_text(document: &Document, range: Option<ExportRange>) -> ExportedText {
    let range = range.and_then(|range| {
        let places = PlaceFinder::new(document);
        Some([places.anchor(range.from_sentence)?, places.anchor(range.to_sentence)?])
    });
    ExportedText { cleaner_version: document.cleaner_version, range }
}

/// The export for the text that the book has now, or `None` when it is made from that already. The range follows its text. The finished
/// parts stay when the book still says what is in them, else it starts again: a file never holds a mixture of two texts.
pub(super) fn carry_over(record: &ExportRecord, document: &Document, options: PlanOptions) -> Option<ExportRecord> {
    let export = &record.export;
    let range = match &record.text {
        Some(text) if text.cleaner_version == document.cleaner_version => return None,
        Some(ExportedText { range: Some(ends), .. }) => {
            let places = PlaceFinder::new(document);
            let [from, to] = ends.each_ref().map(|end| places.locate(end).unwrap_or(SentenceId(0)));
            Some(ExportRange { from_sentence: from.min(to), to_sentence: from.max(to) })
        }
        // Older versions didn't save which text it was: its numbers tell, but not where a range has gone.
        None if export.range.is_some() => return None,
        _ => None,
    };
    let plan = export_plan(document, PlanOptions { range, ..options });
    let parts_total = u32::try_from(plan.parts.len()).unwrap_or(u32::MAX);
    let marks = marks_now(record, &plan);
    let is_as_long = (plan.sentences, parts_total) == (export.sentences_total, export.parts_total);
    let has_same_words = marks.as_ref() == Some(&record.sentences) || !record.has_complete_map();
    if record.text.is_none() && is_as_long && has_same_words {
        return None;
    }

    let mut carried = record.clone();
    carried.text = Some(exported_text(document, range));
    (carried.export.range, carried.export.sentences_total, carried.export.parts_total) = (range, plan.sentences, parts_total);
    match marks {
        Some(marks) => carried.sentences = marks,
        None => {
            carried.discard_parts();
            (carried.export.sentences_done, carried.export.sentences_left_out, carried.export.parts_done) = (0, 0, 0);
        }
    }
    if carried.export.parts_done < parts_total {
        carried.export.stage = ExportStage::Parts;
    }
    Some(carried)
}

/// The marks of the finished parts with the numbers that their sentences have now. `None` when the plan has other words there, or when the
/// parts are from a version that didn't save them. Sentences that were left out have no mark; there are as many without one in the plan.
fn marks_now(record: &ExportRecord, plan: &ExportPlan<'_>) -> Option<Vec<SentenceMark>> {
    let steps_done = match record.parts.len().checked_sub(1) {
        None => 0,
        Some(last) => plan.parts.get(last)?.steps.end,
    };
    let spoken: Vec<_> = plan.steps[..steps_done]
        .iter()
        .filter_map(|step| if let ExportStep::Sentence(sentence, _) = step { Some(*sentence) } else { None })
        .filter(|sentence| spoken_chars(sentence) > 0)
        .collect();
    let left_out = usize::try_from(record.export.sentences_left_out).unwrap_or(usize::MAX);
    if !record.has_complete_map() || spoken.len() != record.sentences.len().saturating_add(left_out) {
        return None;
    }
    let mut spoken = spoken.into_iter();
    record
        .sentences
        .iter()
        .map(|mark| {
            let sentence = spoken.find(|sentence| text_hash(sentence.spoken_text()) == mark.hash())?;
            Some(SentenceMark(sentence.id, mark.hash().to_string(), mark.start_ms()))
        })
        .collect()
}
