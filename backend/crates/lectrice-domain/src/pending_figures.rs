use serde::{Deserialize, Serialize};

use crate::cleaned::FigureRegion;
use crate::ids::BlockId;

/// The figures of a saved document that are still to be drawn: the reader died or ran out of time before them. Saved
/// beside the document, which only knows that they have no image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingFigures {
    /// The block ids are those of the document saved with this version.
    pub cleaner_version: u32,
    /// How often they were tried again since the import.
    pub redraws: u32,
    /// The size of the document's pictures so far.
    pub drawn_bytes: u64,
    pub figures: Vec<PendingFigure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingFigure {
    pub block: BlockId,
    pub region: FigureRegion,
}
