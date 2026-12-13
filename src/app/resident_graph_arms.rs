// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use crate::action::{Action, Effect};
use crate::panes::{ContextBinding, PaneId, PaneKindId, PaneSpec};

use super::App;

impl App {
    pub(crate) fn open_resident_graph(&mut self, domain: &str) -> Vec<Effect> {
        let kind = PaneKindId::new(crate::resident_graph::PANE_KIND);
        let source = match crate::resident_graph::addressed(domain) {
            Ok(source) => source,
            Err(reason) => {
                self.events
                    .push(crate::observe::AppEvent::InteractionMissed {
                        what: "open-resident-graph",
                        target: reason,
                    });
                return vec![Effect::Redraw];
            },
        };
        // A reused live pane may have navigated away from this session or
        // record since the address was last opened.
        self.open_contributed_source(kind, source, domain.contains('/'))
    }

    /// The resident graph pane in focus, or the one the focused pane follows.
    fn resident_graph_in_context(&self) -> Option<PaneId> {
        let is_resident = |pane| {
            self.pane_content(pane)
                .is_some_and(|content| content.kind_id().as_str() == crate::resident_graph::PANE_KIND)
        };
        let active = self.active_pane?;
        if is_resident(active) {
            return Some(active);
        }
        let binding = self
            .pane_binding_spec(active)
            .map_or(ContextBinding::FocusedInOwnSpace, |spec| spec.context);
        let source = self.pane_context.resolve_record_source(active, &binding)?;
        is_resident(source).then_some(source)
    }

    /// `Follow kept links` (plan D59), offered while a resident graph pane is
    /// focused or followed: it opens the Kept links drawer tab for that
    /// graph's domain.
    pub(crate) fn follow_kept_links_row(&self) -> Option<(String, Action)> {
        let pane = self.resident_graph_in_context()?;
        let space = self.space_of(pane)?;
        let frame = self.space(space)?.outer_workspace().ok()?;
        let spec: PaneSpec = serde_json::from_value(frame.descriptors.get(&pane.0)?.clone()).ok()?;
        let domain = crate::resident_graph::domain_of(&spec.source)?;
        Some((
            "Follow kept links".into(),
            Action::SummonContributedPane {
                kind: PaneKindId::new(crate::resident_graph::KEPT_LINKS_KIND),
                source: crate::resident_graph::source(&domain),
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::App;
    use crate::action::Action;
    use crate::panes::PaneKindId;

    #[test]
    fn reopening_an_exact_session_resolves_it_again_in_the_same_pane() {
        let mut app = App::test_stub();
        let address = format!(
            "notes@{}/{}",
            uuid::Uuid::from_u128(3),
            uuid::Uuid::from_u128(4)
        );
        app.open_resident_graph(&address);
        let pane = app.active_pane.unwrap();
        assert_eq!(
            app.open_resident_graph(&address),
            [
                crate::action::Effect::ReopenContributedPane(pane),
                crate::action::Effect::Redraw
            ]
        );
        assert_eq!(app.active_pane, Some(pane));
    }

    #[test]
    fn saving_a_resident_revision_keeps_its_exact_source_in_the_workspace() {
        use crate::action::Effect;
        use crate::panes::{PaneKindId, PaneSpec};

        let mut app = App::test_stub();
        app.open_resident_graph("notes");
        let live_pane = app.active_pane.unwrap();
        let revision = scenotime::EngineRevision {
            session: uuid::Uuid::from_u128(9).to_string(),
            cursor: 12,
            digest: "graph-digest".into(),
        };
        let source = crate::resident_graph::source_at("notes", Some(revision));
        let save = Action::SummonContributedPane {
            kind: PaneKindId::new(crate::resident_graph::PANE_KIND),
            source: source.clone(),
        };
        assert!(app.update(save.clone()).contains(&Effect::SaveSession));
        let saved_pane = app.active_pane.unwrap();
        assert_ne!(saved_pane, live_pane);
        let frame = app
            .space(app.space_of(saved_pane).unwrap())
            .unwrap()
            .outer_workspace()
            .unwrap();
        let spec: PaneSpec =
            serde_json::from_value(frame.descriptors[&saved_pane.0].clone()).unwrap();
        assert_eq!(spec.source, source);
        app.update(save);
        assert_eq!(app.active_pane, Some(saved_pane));
    }

    fn follow_row(app: &App) -> Option<crate::action::Action> {
        app.available_actions()
            .into_iter()
            .find(|(label, _)| label == "Follow kept links")
            .map(|(_, action)| action)
    }

    #[test]
    fn follow_kept_links_is_offered_only_with_a_resident_graph_in_focus_or_followed() {
        use crate::panes::{PaneContent, kind};
        let mut app = App::test_stub();
        assert_eq!(follow_row(&app), None, "no resident graph pane");
        app.update(Action::OpenAddress("mere://resident/notes".into()));
        let resident = app.active_pane.unwrap();
        let Some(Action::SummonContributedPane { kind: tab, source }) = follow_row(&app) else {
            panic!("a focused resident graph offers it");
        };
        assert_eq!(tab.as_str(), crate::resident_graph::KEPT_LINKS_KIND);
        assert_eq!(source, crate::resident_graph::source("notes"));

        // Followed: Arrange has focus and follows the graph's published record.
        app.update(Action::SummonPane(PaneKindId::new(kind::ARRANGE)));
        let arrange = app
            .frisket
            .iter_leaves()
            .find_map(|(id, content, _)| {
                matches!(content, PaneContent::Registered(k) if k.as_str() == kind::ARRANGE)
                    .then_some(id)
            })
            .expect("Arrange pane");
        app.active_pane = Some(resident);
        let record = crate::resident_graph::surface_record(
            crate::resident_graph::LABEL,
            "Resident graph: notes",
            &mere_view::ViewStatus::Ready,
            None,
            None,
        );
        assert!(app.publish_surface_record(resident, Some(record)));
        app.active_pane = Some(arrange);
        assert!(follow_row(&app).is_some(), "a followed resident graph offers it");

        // Neither focused nor followed: no row.
        app.update(Action::SummonPane(PaneKindId::new(kind::PLACES)));
        let places = app.active_pane.unwrap();
        assert_ne!(places, arrange);
        app.publish_surface_record(resident, None);
        assert_eq!(follow_row(&app), None);
    }

    #[test]
    fn follow_kept_links_opens_one_kept_links_tab_in_the_drawer_for_that_graph() {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("mere://resident/notes".into()));
        let resident = app.active_pane.unwrap();
        let follow = follow_row(&app).expect("offered");
        app.update(follow.clone());
        let tab = app.active_pane.unwrap();
        assert_ne!(tab, resident);
        assert_eq!(
            app.pane_content(tab).unwrap().kind_id().as_str(),
            crate::resident_graph::KEPT_LINKS_KIND
        );
        assert!(app.pane_content(tab).is_some_and(crate::panes::PaneContent::is_drawer_tool));
        assert!(!app.pane_content(resident).is_some_and(crate::panes::PaneContent::is_drawer_tool));
        // A second use reveals the same tab; another graph gets its own.
        app.update(follow);
        let tabs = |app: &App| {
            app.frisket
                .iter_leaves()
                .filter(|(_, content, _)| {
                    content.kind_id().as_str() == crate::resident_graph::KEPT_LINKS_KIND
                })
                .count()
        };
        assert_eq!(tabs(&app), 1);
        app.update(Action::OpenAddress("mere://resident/field".into()));
        app.update(follow_row(&app).expect("offered for the other graph"));
        assert_eq!(tabs(&app), 2);
    }

    #[test]
    fn reopening_a_resident_graph_reuses_the_pane_for_that_domain() {
        let mut app = App::test_stub();
        let open = |app: &mut App, domain: &str| {
            app.update(Action::OpenAddress(format!(
                "{}{domain}",
                crate::resident_graph::ADDRESS_PREFIX
            )));
            app.active_pane.unwrap()
        };
        let notes = open(&mut app, "notes");
        let field = open(&mut app, "field");
        assert_ne!(notes, field);
        assert_eq!(open(&mut app, "notes"), notes);
        assert!(matches!(app.focus, crate::surface::FocusTarget::Pane(pane) if pane == notes));
    }
}
