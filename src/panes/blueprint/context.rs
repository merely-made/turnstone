// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::cell::RefCell;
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
    actions: HashMap<PaneId, cambium::SurfaceActions>,
    /// The controls a contributed surface offers to following panes (D46).
    controls: HashMap<PaneId, cambium::SurfaceControls>,
    /// The search a contributed surface offers to read (D56).
    searches: HashMap<PaneId, cambium::SurfaceSearch>,
    action_followers: RefCell<HashMap<PaneId, (ContextBinding, Option<PaneId>, uuid::Uuid)>>,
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
        let changed = self.space_of.keys().any(|pane| !live.contains(pane))
            || self.published.keys().any(|pane| !live.contains(pane))
            || self.records.keys().any(|pane| !live.contains(pane))
            || self.actions.keys().any(|pane| !live.contains(pane))
            || self.controls.keys().any(|pane| !live.contains(pane))
            || self.searches.keys().any(|pane| !live.contains(pane));
        self.space_of.retain(|pane, _| live.contains(pane));
        self.published.retain(|pane, _| live.contains(pane));
        self.records.retain(|pane, _| live.contains(pane));
        self.actions.retain(|pane, _| live.contains(pane));
        self.controls.retain(|pane, _| live.contains(pane));
        self.searches.retain(|pane, _| live.contains(pane));
        self.action_followers
            .get_mut()
            .retain(|pane, _| live.contains(pane));
        for history in self.focus_history.values_mut() {
            history.retain(|pane| live.contains(pane));
        }
        if changed {
            self.invalidate();
            self.refresh_action_followers();
        }
    }

    pub fn set_application(&mut self, context: PaneContext) {
        if self.application != context {
            self.invalidate();
        }
        self.application = context;
    }

    pub fn place(&mut self, pane: PaneId, space: SpaceId) {
        let changed = self.space_of.get(&pane) != Some(&space);
        if changed {
            self.invalidate();
            self.space_of.insert(pane, space);
            self.refresh_action_followers();
        }
    }

    pub fn publish(&mut self, pane: PaneId, context: PaneContext) {
        if self.published.get(&pane) != Some(&context) {
            self.invalidate();
            self.published.insert(pane, context);
            self.refresh_action_followers();
        }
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
        self.refresh_action_followers();
        true
    }

    /// The record of the pane `requester` follows. In its own space that is
    /// the last focused publisher, and only if that publisher has a record.
    pub fn resolve_record(
        &self,
        requester: PaneId,
        binding: &ContextBinding,
    ) -> Option<&cambium::SurfaceRecord> {
        let source = self.resolve_record_source(requester, binding)?;
        self.records.get(&source)
    }

    pub fn resolve_record_source(
        &self,
        requester: PaneId,
        binding: &ContextBinding,
    ) -> Option<PaneId> {
        record_source(
            requester,
            binding,
            &self.space_of,
            &self.published,
            &self.records,
            &self.focus_history,
        )
    }

    pub fn publish_actions(
        &mut self,
        pane: PaneId,
        actions: Option<cambium::SurfaceActions>,
    ) -> bool {
        if self.actions.get(&pane) == actions.as_ref() {
            return false;
        }
        match actions {
            Some(actions) => {
                self.actions.insert(pane, actions);
            },
            None => {
                self.actions.remove(&pane);
            },
        }
        true
    }

    pub fn resolve_actions(
        &self,
        requester: PaneId,
        binding: &ContextBinding,
    ) -> Option<(PaneId, uuid::Uuid, &cambium::SurfaceActions)> {
        let source = self.resolve_record_source(requester, binding)?;
        let admission = self.follower_admission(requester, binding, source);
        Some((source, admission, self.actions.get(&source)?))
    }

    pub fn publish_controls(&mut self, pane: PaneId, controls: Option<cambium::SurfaceControls>) -> bool {
        if self.controls.get(&pane) == controls.as_ref() {
            return false;
        }
        match controls {
            Some(controls) => {
                self.controls.insert(pane, controls);
            },
            None => {
                self.controls.remove(&pane);
            },
        }
        true
    }

    /// The controls of the pane `requester follows, with the follower's
    /// admission token (the same one record actions use).
    pub fn resolve_controls(&self, requester: PaneId, binding: &ContextBinding) -> Option<(PaneId, uuid::Uuid, &cambium::SurfaceControls)> {
        let source = self.resolve_record_source(requester, binding)?;
        let admission = self.follower_admission(requester, binding, source);
        Some((source, admission, self.controls.get(&source)?))
    }

    /// Returns whether the pane's offered search changed.
    pub fn publish_search(&mut self, pane: PaneId, search: Option<cambium::SurfaceSearch>) -> bool {
        if self.searches.get(&pane) == search.as_ref() {
            return false;
        }
        match search {
            Some(search) => {
                self.searches.insert(pane, search);
            },
            None => {
                self.searches.remove(&pane);
            },
        }
        true
    }

    /// The search the pane requester follows offers, with the follower's
    /// admission token (the one controls use) and the source pane.
    pub fn resolve_search(
        &self,
        requester: PaneId,
        binding: &ContextBinding,
    ) -> Option<(PaneId, uuid::Uuid, &cambium::SurfaceSearch)> {
        let source = self.resolve_record_source(requester, binding)?;
        let admission = self.follower_admission(requester, binding, source);
        Some((source, admission, self.searches.get(&source)?))
    }

    fn follower_admission(&self, requester: PaneId, binding: &ContextBinding, source: PaneId) -> uuid::Uuid {
        let mut followers = self.action_followers.borrow_mut();
        let entry = followers
            .entry(requester)
            .or_insert_with(|| (binding.clone(), Some(source), uuid::Uuid::new_v4()));
        if entry.0 != *binding || entry.1 != Some(source) {
            *entry = (binding.clone(), Some(source), uuid::Uuid::new_v4());
        }
        entry.2
    }

    pub(crate) fn invalidate_action_follower(&mut self, pane: PaneId) {
        if let Some(entry) = self.action_followers.get_mut().get_mut(&pane) {
            entry.2 = uuid::Uuid::new_v4();
        }
    }

    fn refresh_action_followers(&self) {
        let Self {
            action_followers,
            space_of,
            published,
            records,
            focus_history,
            ..
        } = self;
        let mut followers = action_followers.borrow_mut();
        for (pane, (binding, source, generation)) in followers.iter_mut() {
            let resolved =
                record_source(*pane, binding, space_of, published, records, focus_history);
            if *source != resolved {
                *source = resolved;
                *generation = uuid::Uuid::new_v4();
            }
        }
    }

    pub fn last_focused(&self, space: &SpaceId) -> Option<PaneId> {
        self.focus_history.get(space)?.last().copied()
    }

    pub fn focus(&mut self, pane: PaneId) {
        let Some(space) = self.space_of.get(&pane).cloned() else {
            return;
        };
        let changed = self.focus_history.get(&space).and_then(|h| h.last()) != Some(&pane);
        if !changed {
            return;
        }
        self.invalidate();
        let history = self.focus_history.entry(space).or_default();
        history.retain(|candidate| *candidate != pane);
        history.push(pane);
        self.refresh_action_followers();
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

fn record_source(
    requester: PaneId,
    binding: &ContextBinding,
    space_of: &HashMap<PaneId, SpaceId>,
    published: &HashMap<PaneId, PaneContext>,
    records: &HashMap<PaneId, cambium::SurfaceRecord>,
    focus_history: &HashMap<SpaceId, Vec<PaneId>>,
) -> Option<PaneId> {
    let source = match binding {
        ContextBinding::Own => requester,
        ContextBinding::Follow(pane) if *pane != requester => *pane,
        ContextBinding::Follow(_) | ContextBinding::Application => return None,
        ContextBinding::FocusedInOwnSpace => {
            let space = space_of.get(&requester)?;
            *focus_history.get(space)?.iter().rev().find(|pane| {
                **pane != requester && (published.contains_key(pane) || records.contains_key(pane))
            })?
        },
    };
    records.contains_key(&source).then_some(source)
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
        let actions = cambium::SurfaceActions {
            target: "surface-generation".into(),
            offers: vec![],
            status: String::new(),
        };
        assert!(index.publish_actions(surface, Some(actions.clone())));
        let admission = index.admission();
        assert!(!index.publish_actions(surface, Some(actions.clone())));
        assert_eq!(index.admission(), admission);
        let mut status_update = actions.clone();
        status_update.status = "Connected".into();
        assert!(index.publish_actions(surface, Some(status_update)));
        assert_eq!(index.admission(), admission);
        let mut other = actions.clone();
        other.target = "other-generation".into();
        index.publish_actions(surface, Some(other));
        index.publish_actions(surface, Some(actions.clone()));
        assert_eq!(index.admission(), admission);
        let own_space = ContextBinding::FocusedInOwnSpace;

        index.focus(surface);
        index.focus(inspector);
        assert_eq!(index.resolve_record(inspector, &own_space), Some(&record));
        let (source, follower_admission, offered) =
            index.resolve_actions(inspector, &own_space).unwrap();
        assert_eq!((source, offered), (surface, &actions));
        let mut harmless = actions.clone();
        harmless.status = "Still connected".into();
        index.publish_actions(surface, Some(harmless));
        assert_eq!(
            index.resolve_actions(inspector, &own_space).unwrap().1,
            follower_admission
        );
        index.focus(inspector);
        assert_eq!(
            index.resolve_actions(inspector, &own_space).unwrap().1,
            follower_admission
        );
        let other = PaneId(9);
        index.place(other, SpaceId::new("other"));
        index.publish(other, PaneContext::default());
        index.focus(other);
        assert_eq!(
            index.resolve_actions(inspector, &own_space).unwrap().1,
            follower_admission
        );
        index.focus(graph);
        assert_eq!(index.resolve_record(inspector, &own_space), None);
        assert_eq!(index.resolve_actions(inspector, &own_space), None);
        index.focus(surface);
        let returned_admission = index.resolve_actions(inspector, &own_space).unwrap().1;
        assert_ne!(returned_admission, follower_admission);
        index.invalidate_action_follower(inspector);
        assert_ne!(
            index.resolve_actions(inspector, &own_space).unwrap().1,
            returned_admission
        );
        assert_eq!(
            index.resolve_record(inspector, &ContextBinding::Follow(surface)),
            Some(&record)
        );

        index.retain_panes(&[graph, inspector].into_iter().collect());
        assert_eq!(
            index.resolve_record(inspector, &ContextBinding::Follow(surface)),
            None
        );
        assert_eq!(
            index.resolve_actions(inspector, &ContextBinding::Follow(surface)),
            None
        );
    }

    #[test]
    fn a_follower_reads_the_controls_of_the_pane_it_follows_and_loses_them_with_it() {
        let (surface, arrange) = (PaneId(2), PaneId(3));
        let space = SpaceId::new("primary");
        let mut index = ContextIndex::default();
        for pane in [surface, arrange] {
            index.place(pane, space.clone());
        }
        let record = cambium::SurfaceRecord {
            id: None,
            title: "Notes".into(),
            sections: Vec::new(),
        };
        let controls = cambium::SurfaceControls {
            revision: "r1".into(),
            controls: vec![cambium::SurfaceControl {
                id: "layout".into(),
                label: "Layout".into(),
                group: "layout".into(),
                kind: cambium::SurfaceControlKind::Action,
            }],
        };
        let own_space = ContextBinding::FocusedInOwnSpace;
        index.publish_record(surface, Some(record));
        assert!(index.publish_controls(surface, Some(controls.clone())));
        assert!(!index.publish_controls(surface, Some(controls.clone())));
        index.focus(surface);
        index.focus(arrange);
        let (source, admission, offered) = index.resolve_controls(arrange, &own_space).unwrap();
        assert_eq!((source, offered), (surface, &controls));
        assert_eq!(index.resolve_controls(arrange, &own_space).unwrap().1, admission);
        assert!(index.publish_controls(surface, None));
        assert_eq!(index.resolve_controls(arrange, &own_space), None);
        index.publish_controls(surface, Some(controls));
        index.retain_panes(&[arrange].into_iter().collect());
        assert_eq!(index.resolve_controls(arrange, &ContextBinding::Follow(surface)), None);
    }

    #[test]
    fn a_follower_reads_the_search_of_the_pane_it_follows_and_loses_it_with_it() {
        let (surface, arrange) = (PaneId(2), PaneId(3));
        let space = SpaceId::new("primary");
        let mut index = ContextIndex::default();
        for pane in [surface, arrange] {
            index.place(pane, space.clone());
        }
        let record = cambium::SurfaceRecord {
            id: None,
            title: "Notes".into(),
            sections: Vec::new(),
        };
        let search = cambium::SurfaceSearch {
            revision: "r1".into(),
            label: "Kept pages".into(),
            prompt: "Search kept pages".into(),
        };
        let own_space = ContextBinding::FocusedInOwnSpace;
        index.publish_record(surface, Some(record));
        assert!(index.publish_search(surface, Some(search.clone())));
        assert!(!index.publish_search(surface, Some(search.clone())));
        index.focus(surface);
        index.focus(arrange);
        let (source, admission, offered) = index.resolve_search(arrange, &own_space).unwrap();
        assert_eq!((source, offered), (surface, &search));
        assert_eq!(index.resolve_search(arrange, &own_space).unwrap().1, admission);
        assert_eq!(index.resolve_search(surface, &ContextBinding::Own).unwrap().0, surface);
        assert!(index.publish_search(surface, None));
        assert_eq!(index.resolve_search(arrange, &own_space), None);
        index.publish_search(surface, Some(search));
        index.retain_panes(&[arrange].into_iter().collect());
        assert_eq!(index.resolve_search(arrange, &ContextBinding::Follow(surface)), None);
    }
}