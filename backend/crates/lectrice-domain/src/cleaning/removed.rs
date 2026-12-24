//! The other half of the order promise: every line that didn't become a block, with the rule that removed it.

use super::lines::{Line, LineRole};
use super::page::{Page, PageRole};
use crate::cleaned::{RemovalRule, RemovedLine};

pub fn removed_lines(pages: &[Page]) -> Vec<RemovedLine> {
    pages
        .iter()
        .flat_map(|page| page.lines.iter().chain(&page.slanted).filter_map(|line| removal_rule(page, line).map(|rule| (line, rule))))
        .map(|(line, rule)| RemovedLine { page_index: line.page, rule, text: line.text.clone() })
        .collect()
}

fn removal_rule(page: &Page, line: &Line) -> Option<RemovalRule> {
    match line.role {
        LineRole::RunningHeader => Some(RemovalRule::RunningHeaderOrFooter),
        LineRole::PageNumber => Some(RemovalRule::PageNumber),
        LineRole::InsideFigure => Some(RemovalRule::InsideFigure),
        LineRole::Watermark => Some(RemovalRule::Watermark),
        LineRole::MarginText => Some(RemovalRule::MarginText),
        LineRole::Junk => Some(RemovalRule::ToolLeftover),
        // Both are kept as silent notes.
        LineRole::Footnote | LineRole::MarginNote => None,
        LineRole::Content => match page.role {
            PageRole::TableOfContents => Some(RemovalRule::TableOfContents),
            PageRole::Index => Some(RemovalRule::Index),
            // An empty page has no content lines.
            PageRole::Empty | PageRole::Body | PageRole::Bibliography | PageRole::Copyright => None,
        },
    }
}
