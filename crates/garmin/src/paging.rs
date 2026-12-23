//! Collects the pages of the activity list, which can shift between two requests.

use serde_json::Value;

use crate::Failure;
use crate::record::activity_id;

/// How many activities a page asks for.
pub(crate) const LIMIT: usize = 100;

/// A page with fewer is taken for the last one. Lower than [`LIMIT`], in case Garmin gives less
/// than asked for.
const SURELY_FULL: usize = 20;

const RESTARTS: u32 = 2;

/// Each page starts with the last activity of the page before. If it does not, the list has
/// shifted, one may have been skipped, and collecting starts over.
#[derive(Default)]
pub(crate) struct Paging {
    seen: Vec<Value>,
    restarts: u32,
    /// Whether only a page without anything new ends the list.
    thorough: bool,
}

pub(crate) enum Next {
    Page(Paging),
    Whole(Vec<Value>),
}

impl Paging {
    /// Makes sure that nothing follows what was collected.
    pub fn confirm(seen: Vec<Value>) -> Self {
        Self {
            seen,
            restarts: 0,
            thorough: true,
        }
    }

    /// Where the next page starts.
    pub fn start(&self) -> usize {
        self.seen.len().saturating_sub(1)
    }

    pub fn add(mut self, page: Vec<Value>) -> Result<Next, Failure> {
        let overlap = usize::from(!self.seen.is_empty());
        if overlap == 1 && page.first().map(activity_id) != self.seen.last().map(activity_id) {
            if self.restarts == RESTARTS {
                return Err(Failure::NotAnswering);
            }
            return Ok(Next::Page(Self {
                seen: Vec::new(),
                restarts: self.restarts + 1,
                ..self
            }));
        }
        let received = page.len();
        self.seen.extend(page.into_iter().skip(overlap));
        if received == overlap || (received < SURELY_FULL && !self.thorough) {
            return Ok(Next::Whole(self.seen));
        }
        Ok(Next::Page(self))
    }
}
