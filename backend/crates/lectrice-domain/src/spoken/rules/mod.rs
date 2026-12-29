//! The rules behind the entries of the list. Each looks at one sentence and says which parts of it are read in other words. When in doubt it
//! leaves the text alone: a wrong word is worse than an odd one.

mod before_numbers;
mod chapters;
mod comparisons;
mod context;
mod money;
mod roman;
mod rulers;
mod saints_and_streets;
mod titles;
mod words;
mod world_wars;

pub(super) use before_numbers::before_numbers;
pub(super) use chapters::chapters;
pub(super) use comparisons::comparisons;
pub(super) use money::money;
pub(super) use rulers::rulers;
pub(super) use saints_and_streets::saints_and_streets;
pub(super) use titles::titles;
pub(super) use words::word;
