use cambium_rootstock::WindowDom;
use layout_dom_api::DomMutation;

use super::*;

const MOST_KEPT: usize = 4096;

#[derive(Default)]
pub(super) struct Changes {
    seen: u64,
    kept: Vec<DomMutation<DomNodeId>>,
    lost: bool,
}

impl Changes {
    pub(super) fn seen(&self) -> u64 {
        self.seen
    }

    pub(super) fn note(&mut self, dom: &ScriptedDom) {
        let (base, pending) = dom.pending_mutations();
        let known = self.seen.saturating_sub(base).min(pending.len() as u64);
        let new = &pending[known as usize..];
        self.lost |= self.seen < base || self.kept.len() + new.len() > MOST_KEPT;
        self.seen = base + pending.len() as u64;
        if self.lost {
            self.kept.clear();
        } else {
            self.kept.extend_from_slice(new);
        }
    }

    pub(super) fn take(&mut self, window: &WindowDom<'_>) -> Option<Vec<DomMutation<DomNodeId>>> {
        let mut kept = std::mem::take(&mut self.kept);
        kept.retain(|change| window.concerns(change));
        (!std::mem::take(&mut self.lost)).then_some(kept)
    }

    pub(super) fn none_since(&self, dom: &ScriptedDom) -> bool {
        let (base, pending) = dom.pending_mutations();
        !self.lost && self.kept.is_empty() && self.seen == base + pending.len() as u64
    }
}
