// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashMap;

use super::{
    ContextBinding, PaneContext, PaneId, PaneSource, PaneSpec, SourceRef, SourceSelector, SpaceId,
};

/// Runtime index for resolving focus-following pane sources without storing a
/// mutable graph id on every follower.
#[derive(Clone, Debug, Default)]
pub struct ContextIndex {
    admission: uuid::Uuid,
    application: PaneContext,
    published: HashMap<PaneId, PaneContext>,
    /// What a contributed surface presents, for panes that follow it (D1).
    records: HashMap<PaneId, cambium::SurfaceRecord>,
    space_of: HashMap<PaneId, SpaceId>,
    focus_history: HashMap<SpaceId, Vec<PaneId>>,
}

impl ContextIndex {
    /// Process-only admission for captured context controls. Returning through
    /// A/B/A never restores an old control; unchanged frame publication does.
    pub fn admission(&self) -> uuid::Uuid {
        self.admission
    }

    pub(crate) fn invalidate(&mut self) {
        self.admission = uuid::Uuid::new_v4();
    }

    /// Remove closed publishers so an explicit follower cannot resolve a stale
    /// context and a focused follower cannot resurrect a closed pane.
    pub(crate) fn retain_panes(&mut self, live: &std::collections::HashSet<PaneId>) {
        let before = self.space_of.len();
        self.space_of.retain(|pane, _| live.contains(pane));
        self.published.retain(|pane, _| live.contains(pane));
        self.records.retain(|pane, _| live.contains(pane));
        for history in self.focus_history.values_mut() {
            history.retain(|pane| live.contains(pane));
        }
        if self.space_of.len() != before {
            self.invalidate();
        }
    }

    pub fn set_application(&mut self, context: PaneContext) {
        if self.application != context {
            self.invalidate();
        }
        self.application = context;
    }

    pub fn place(&mut self, pane: PaneId, space: SpaceId) {
        if self.space_of.get(&pane) != Some(&space) {
            self.invalidate();
        }
        self.space_of.insert(pane, space);
    }

    pub fn publish(&mut self, pane: PaneId, context: PaneContext) {
        if self.published.get(&pane) != Some(&context) {
            self.invalidate();
        }
        self.published.insert(pane, context);
    }

    /// Returns whether the pane's record changed.
    pub fn publish_record(&mut self, pane: PaneId, record: Option<cambium::SurfaceRecord>) -> bool {
        if self.records.get(&pane) == record.as_ref() {
            return false;
        }
        self.invalidate();
        match record {
            Some(record) => self.records.insert(pane, record),
            None => self.records.remove(&pane),
        };
        true
    }

    /// The record of the pane `requester` follows. In its own space that is
    /// the last focused publisher, and only if that publisher has a record.
    pub fn resolve_record(
        &self,
        requester: PaneId,
        binding: &ContextBinding,
    ) -> Option<&cambium::SurfaceRecord> {
        let source = match binding {
            ContextBinding::Own => requester,
            ContextBinding::Follow(pane) if *pane != requester => *pane,
            ContextBinding::Follow(_) | ContextBinding::Application => return None,
            ContextBinding::FocusedInOwnSpace => {
                let space = self.space_of.get(&requester)?;
                *self.focus_history.get(space)?.iter().rev().find(|pane| {
                    **pane != requester
                        && (self.published.contains_key(pane) || self.records.contains_key(pane))
                })?
            },
        };
        self.records.get(&source)
    }

    pub fn focus(&mut self, pane: PaneId) {
        let Some(space) = self.space_of.get(&pane).cloned() else {
            return;
        };
        if self.focus_history.get(&space).and_then(|h| h.last()) != Some(&pane) {
            self.invalidate();
        }
        let history = self.focus_history.entry(space).or_default();
        history.retain(|candidate| *candidate != pane);
        history.push(pane);
    }

    pub fn resolve_source(&self, pane: &PaneSpec) -> Option<SourceRef> {
        match &pane.source {
            PaneSource::Fixed(source) => Some(source.clone()),
            PaneSource::FromContext(selector) => self
                .resolve_context(pane.id, &pane.context, *selector)
                .and_then(|context| context.source(*selector)),
        }
    }

    pub fn resolve_context(
        &self,
        requester: PaneId,
        binding: &ContextBinding,
        selector: SourceSelector,
    ) -> Option<PaneContext> {
        let candidate = match binding {
            ContextBinding::Own => self.published.get(&requester).copied(),
            ContextBinding::Follow(pane) if *pane != requester => self.published.get(pane).copied(),
            ContextBinding::Follow(_) => None,
            ContextBinding::FocusedInOwnSpace => {
                let space = self.space_of.get(&requester)?;
                self.focus_history
                    .get(space)?
                    .iter()
                    .rev()
                    .find_map(|pane| {
                        (*pane != requester)
                            .then(|| self.published.get(pane).copied())
                            .flatten()
                            .filter(|context| context.supplies(selector))
                    })
            },
            ContextBinding::Application => Some(self.application),
        }?;
        candidate.supplies(selector).then_some(candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captured_context_never_revives_after_aba_but_repaint_keeps_it() {
        let mut index = ContextIndex::default();
        let pane = PaneId(7);
        let a = PaneContext {
            member: Some(uuid::Uuid::new_v4()),
            ..Default::default()
        };
        let b = PaneContext {
            member: Some(uuid::Uuid::new_v4()),
            ..Default::default()
        };
        index.publish(pane, a);
        let offered = index.admission();
        index.publish(pane, a);
        assert_eq!(index.admission(), offered);
        index.publish(pane, b);
        index.publish(pane, a);
        assert_ne!(index.admission(), offered);
        let current = index.admission();
        index.invalidate();
        assert_ne!(index.admission(), current);
    }

    #[test]
    fn a_follower_reads_the_record_of_the_last_focused_publisher_only() {
        let (graph, surface, inspector) = (PaneId(1), PaneId(2), PaneId(3));
        let space = SpaceId::new("primary");
        let mut index = ContextIndex::default();
        for pane in [graph, surface, inspector] {
            index.place(pane, space.clone());
        }
        index.publish(graph, PaneContext::default());
        let record = cambium::SurfaceRecord {
            id: Some("rec-1".into()),
            title: "Field notes".into(),
            sections: Vec::new(),
        };
        assert!(index.publish_record(surface, Some(record.clone())));
        assert!(!index.publish_record(surface, Some(record.clone())));
        let own_space = ContextBinding::FocusedInOwnSpace;

        index.focus(surface);
        index.focus(inspector);
        assert_eq!(index.resolve_record(inspector, &own_space), Some(&record));
        index.focus(graph);
        assert_eq!(index.resolve_record(inspector, &own_space), None);
        assert_eq!(
            index.resolve_record(inspector, &ContextBinding::Follow(surface)),
            Some(&record)
        );

        index.retain_panes(&[graph, inspector].into_iter().collect());
        assert_eq!(
            index.resolve_record(inspector, &ContextBinding::Follow(surface)),
            None
        );
    }
}
