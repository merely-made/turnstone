use super::*;
use crate::panes::{
    ActivityPlacement, FrisketId, PaneKindId, RailCommand, activity_entries, kind,
    legacy_pane_content,
};

impl App {
    pub(crate) fn primary_publisher(&self) -> Option<PaneId> {
        self.pane_context
            .last_matching(&SpaceId::new("primary"), |id| {
                matches!(
                    self.pane_content(id),
                    Some(PaneContent::Orrery | PaneContent::Workbench)
                )
            })
    }

    // Rebuild the hidden source for a restored follower. This is not a
    // navigation, a request to show the source, or a keyboard focus change.
    pub(crate) fn restore_publisher(&mut self, source: Option<PaneId>) {
        let Some(pane) = source else { return };
        match self.pane_content(pane) {
            Some(PaneContent::Orrery) => {
                self.publish_graph_context(pane);
            },
            Some(PaneContent::Workbench) => {
                let member = self
                    .active_tile(pane)
                    .map(|view| self.live_document(self.read_target(pane, view)));
                self.publish_member_context(pane, member);
            },
            _ => return,
        }
        self.pane_context.focus(pane);
    }

    pub(super) fn activity(&mut self, role: &str, placement: ActivityPlacement) -> Vec<Effect> {
        match self.place_activity(role, placement) {
            Ok(effects) => effects,
            Err(target) => {
                self.events.push(AppEvent::InteractionMissed {
                    what: "activity",
                    target,
                });
                vec![Effect::Redraw]
            },
        }
    }

    fn place_activity(
        &mut self,
        role: &str,
        placement: ActivityPlacement,
    ) -> Result<Vec<Effect>, String> {
        let custom = crate::controls::places::Role::parse(role);
        let valid = custom.is_some_and(|r| {
            crate::controls::places::admitted(&self.project)
                && self.personal.library().title(r).is_some()
        });
        if !valid
            && !activity_entries(&self.project)
                .iter()
                .any(|entry| matches!(entry.command,RailCommand::Pane(id) if role==id))
        {
            return Err(format!("Activity unavailable: {role}"));
        }
        self.ensure_shared_space(SpaceRef::Primary)?;
        let graph = self
            .frisket
            .base_graph()
            .unwrap_or_else(|| self.graph_runtimes.active_graph());
        let mut effects = Vec::new();
        let window = matches!(
            placement,
            ActivityPlacement::Window | ActivityPlacement::Drop(workbench::DropTarget::Outside)
        );
        let previous = self.active_pane;
        let pane = if window {
            // Ordinary tear-out may re-use a lens or seed it with Map. This
            // command requests a new, single-activity window every time.
            let content = legacy_pane_content(&PaneKindId::new(role)).ok_or("Unknown activity")?;
            let graph_id = if content.follows_active_graph() {
                graph
            } else {
                GraphId::nil()
            };
            let pane_id = PaneId(self.next_pane_id);
            let ordinal = self.lenses.len();
            let mut lens = FrisketLayout {
                id: FrisketId::new(format!("lens-{ordinal}")),
                label: format!("lens {ordinal}"),
                root: PaneNode::Leaf {
                    pane_id,
                    content,
                    graph_id,
                },
            };
            lens.adopt_workspace()?;
            self.next_pane_id = self
                .next_pane_id
                .checked_add(1)
                .ok_or("No pane identity available")?;
            self.lenses.push(Some(lens));
            self.lens_blueprints.push(None);
            self.events.push(AppEvent::WindowOpened);
            effects.push(Effect::OpenWindow { ordinal });
            pane_id
        } else {
            self.frisket
                .place_activity(role, graph, &mut self.next_pane_id, placement)?
        };
        if let Some(title) = custom.and_then(|r| self.personal.library().title(r)) {
            let layout = if window {
                self.lenses.last_mut().and_then(Option::as_mut)
            } else {
                Some(&mut self.frisket)
            };
            if let Some(tile) = layout
                .and_then(|l| l.workspace_mut())
                .and_then(|f| f.workspace.tile_mut(workbench::TileId(pane.0)))
            {
                tile.title = title;
            }
        }
        self.index_pane_spaces();
        if window && self.has_pane_binding(pane) {
            // A fresh window has no focus history of its own. Follow the
            // originating publisher through the ordinary source binding.
            if let Some(source) = previous
                .filter(|id| {
                    matches!(
                        self.pane_content(*id),
                        Some(PaneContent::Orrery | PaneContent::Workbench | PaneContent::Tile(_))
                    )
                })
                .or_else(|| self.primary_publisher())
                .or_else(|| self.frisket.pane_for_kind(kind::GRAPH))
            {
                self.apply_pane_binding(crate::pane_binding::BindingIntent {
                    pane,
                    admission: self.pane_context.admission(),
                    choice: crate::pane_binding::BindingChoice::FollowPane(source),
                });
            }
        }
        if role == kind::SETTINGS
            && let Some(mods) = &self.mods
        {
            mods.refresh_changes();
        }
        if self.omnibar.open && matches!(self.omnibar.mode, crate::ui::OmnibarMode::Address) {
            effects.extend(self.close_omnibar());
        }
        self.maximized = None;
        self.active_pane = Some(pane);
        self.focus = if role == kind::GRAPH {
            self.publish_graph_context(pane);
            FocusTarget::Graph(pane)
        } else {
            FocusTarget::Pane(pane)
        };
        if role == kind::WORKBENCH {
            self.remember_focused_reading();
        }
        effects.extend([Effect::SaveSession, Effect::Redraw]);
        Ok(effects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ActivityPlacement::*;
    fn activate(app: &mut App, role: &'static str, place: ActivityPlacement) -> PaneId {
        let effects = app.update(Action::Activity(role.into(), place));
        assert!(
            effects.contains(&Effect::SaveSession),
            "{role}: {effects:?}"
        );
        let id = app.active_pane.unwrap();
        assert_eq!(app.pane_content(id).unwrap().kind_id().as_str(), role);
        id
    }

    #[test]
    fn all_activities_reuse_one_stack_without_creating_visits_or_closing_a_split() {
        let mut app = App::test_stub();
        let entries = activity_entries(&app.project);
        let roles: Vec<_> = entries
            .iter()
            .filter_map(|e| {
                if let RailCommand::Pane(id) = e.command {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(roles.len(), 9);
        assert_eq!(entries.len(), 12);
        app.update(Action::OmnibarOpen { command: false });
        app.omnibar.set_text("https://example.test/not-committed");
        let mut views = std::collections::HashMap::new();
        for &role in &roles {
            let id = activate(&mut app, role, Base);
            assert_eq!(activate(&mut app, role, Base), id);
            views.insert(role, id);
            assert_eq!(
                app.frisket.outer_workspace().unwrap().active_ids(),
                [workbench::TileId(id.0)]
            );
            assert_eq!(app.frisket.base_activity().unwrap().as_str(), role);
        }
        assert!(!app.omnibar.open);
        let side = activate(&mut app, kind::INSPECTOR, Beside);
        assert_ne!(side, views[kind::INSPECTOR]);
        let ratio = app.frisket.split_at(&[]).unwrap();
        for role in roles {
            app.reveal_pane(side);
            assert_eq!(activate(&mut app, role, Base), views[role]);
            assert!(app.frisket.showing(side));
            assert_eq!(app.frisket.split_at(&[]).unwrap(), ratio);
        }
        assert_eq!(app.frisket.iter_leaves().count(), 10);
        assert_eq!(app.graph_runtimes.graph().node_count(), 0);
        assert!(app.lenses.is_empty());
    }

    #[test]
    fn windows_do_not_reuse_a_lens_or_seed_an_extra_map() {
        let mut app = App::test_stub();
        let before = app.frisket.clone();
        for (ordinal, role) in [kind::INSPECTOR, kind::WORKBENCH, kind::GRAPH]
            .into_iter()
            .enumerate()
        {
            let effects = app.update(Action::Activity(role.into(), Window));
            assert!(effects.contains(&Effect::OpenWindow { ordinal }));
            let lens = app.lenses[ordinal].as_ref().unwrap();
            assert_eq!(lens.iter_leaves().count(), 1);
            assert_eq!(lens.base_activity().unwrap().as_str(), role);
            assert_eq!(app.frisket, before);
        }
        assert_eq!(app.lenses.len(), 3);
        assert_eq!(activate(&mut app, kind::GRAPH, Base), PaneId(0));
    }

    #[test]
    fn read_resumes_its_showing_and_passage_without_following_the_map_selection() {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://example.test/read".into()));
        app.update(Action::OpenInWorkbench);
        let read = app.focused_read_target().unwrap();
        let graph = app.graph_for_pane(read.pane).unwrap();
        let anchor = tabard::ReadingAnchor {
            source: "https://example.test/read".into(),
            revision: 1,
            text: 4,
            offset: 0,
            exact: "Retained".into(),
            prefix: String::new(),
            suffix: String::new(),
            line_offset: 0.,
            fallback_y: 425.,
        };
        app.reading.anchors.insert(read, anchor.clone());
        let map = activate(&mut app, kind::GRAPH, Base);
        let other = app
            .with_graph_pane(map, |c| {
                let key = c.visit("https://example.test/other");
                c.graph().get_node(key).unwrap().id
            })
            .unwrap();
        app.graph_pane_select_member(map, other);
        app.publish_graph_context(map);
        let before = app.graph_runtimes.canvas(graph).unwrap().camera();
        let inspect = activate(&mut app, kind::INSPECTOR, Base);
        assert_eq!(app.follower_context(inspect).unwrap().member, Some(other));
        app.apply_pane_binding(crate::pane_binding::BindingIntent {
            pane: inspect,
            admission: app.pane_context.admission(),
            choice: crate::pane_binding::BindingChoice::Pin {
                graph,
                member: Some(other),
            },
        });
        assert_eq!(activate(&mut app, kind::WORKBENCH, Base), read.pane);
        assert_eq!(app.focused_read_target(), Some(read));
        assert_eq!(app.reading.anchors[&read], anchor);
        assert_eq!(app.current_page(graph), Some(read.member));
        assert_eq!(activate(&mut app, kind::GRAPH, Base), map);
        assert_eq!(app.graph_pane_focused_member(map), Some(other));
        let after = app.graph_runtimes.canvas(graph).unwrap().camera();
        assert_eq!((after.zoom, after.offset), (before.zoom, before.offset));
        app.update(Action::SetWorkspaceMap(true));
        assert_eq!(app.graph_pane_focused_member(map), Some(read.member));
        assert_eq!(activate(&mut app, kind::INSPECTOR, Base), inspect);
        assert_eq!(app.follower_context(inspect).unwrap().member, Some(other));
    }

    #[test]
    fn restored_follower_keeps_its_covered_read_source_and_the_keys() {
        let root = tempfile::tempdir().unwrap();
        let mut app = App::test_stub_at(root.path().to_owned());
        app.update(Action::OpenAddress("https://example.test/reader".into()));
        app.update(Action::OpenInWorkbench);
        let target = app.focused_read_target().unwrap();
        activate(&mut app, kind::GRAPH, Base);
        activate(&mut app, kind::WORKBENCH, Base);
        let inspect = activate(&mut app, kind::INSPECTOR, Base);
        assert_eq!(app.primary_publisher(), Some(target.pane));
        crate::panes::store::save_primary(
            root.path(),
            &app.frisket,
            app.active_pane,
            Some(app.next_pane_id),
            app.primary_publisher(),
        )
        .unwrap();
        let restored = crate::panes::store::load_primary(root.path())
            .unwrap()
            .unwrap();
        let publisher = restored.publisher();
        assert_eq!(publisher, Some(target.pane));
        app.frisket = restored.layout;
        app.pane_context = Default::default();
        app.index_pane_spaces();
        assert!(app.follower_context(inspect).is_none());
        app.restore_publisher(publisher);
        assert_eq!(
            app.follower_context(inspect).unwrap().member,
            Some(target.member)
        );
        assert_eq!(app.active_pane, Some(inspect));
        assert!(app.frisket.showing(inspect));
        assert!(!app.frisket.showing(target.pane));
    }

    #[test]
    fn rail_respects_admission_and_keeps_the_drawer_route_independent() {
        let mut app = App::test_stub();
        let base = activate(&mut app, kind::INSPECTOR, Base);
        let toggle = Action::ToggleToolPane(PaneKindId::new(kind::INSPECTOR));
        app.update(toggle.clone());
        let drawer = app.frisket.drawer_tile(None).unwrap();
        assert_ne!(base, drawer);
        assert!(app.frisket.showing(base));
        app.update(toggle);
        assert!(app.frisket.showing(base));
        assert!(!app.frisket.showing(drawer));
        let before = app.frisket.clone();
        app.project = crate::application::Application::load(
            crate::application::STOCK,
            [kind::GRAPH, kind::WORKBENCH],
        )
        .unwrap();
        for placement in [Base, Beside, Window] {
            let effects = app.update(Action::Activity(kind::INSPECTOR.into(), placement));
            assert!(!effects.contains(&Effect::SaveSession));
            assert_eq!(app.frisket, before);
            assert!(app.lenses.is_empty());
        }
    }
}
