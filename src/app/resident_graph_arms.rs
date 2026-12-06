// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use crate::action::Effect;
use crate::panes::PaneKindId;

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
}

#[cfg(test)]
mod tests {
    use super::App;
    use crate::action::Action;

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
