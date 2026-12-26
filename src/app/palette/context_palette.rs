use super::*;
use crate::app::collections::{Command, Question};
use crate::page_askers::ContentLink;
use crate::surface::FocusTarget;
use uuid::Uuid;

const OPEN_LINK: &str = "Open link in a new tile";
const COPY_LINK: &str = "Copy link address";
const KEEP_LINK: &str = "Keep link on Map";

impl App {
    pub(in super::super) fn open_context_palette(
        &mut self,
        at: (f32, f32),
        link: Option<ContentLink>,
    ) -> Vec<Effect> {
        let focus = match self.focus {
            FocusTarget::Chrome => self.focus_after_omnibar(),
            focus => focus,
        };
        let effects = self.open_omnibar(true);
        if !self.session_load_refused() {
            self.omnibar.set_text("");
            self.omnibar.context = Some(crate::ui::ContextPalette { at, focus, link });
            self.recompute_omnibar_suggestions();
        }
        effects
    }

    pub(in super::super) fn focus_after_omnibar(&self) -> FocusTarget {
        if let crate::ui::OmnibarMode::Collections { back_to, .. } = &self.omnibar.mode {
            return *back_to;
        }
        self.omnibar.context.as_ref().map_or_else(
            || FocusTarget::Graph(self.default_graph_pane()),
            |context| context.focus,
        )
    }

    pub(in super::super) fn command_rows(
        &mut self,
        query: &str,
        rows: usize,
    ) -> Vec<(String, Action)> {
        let link = self
            .omnibar
            .context
            .as_ref()
            .and_then(|context| context.link.clone());
        let on_map = link.is_none()
            && self
                .omnibar
                .context
                .as_ref()
                .is_some_and(|context| matches!(context.focus, FocusTarget::Graph(_)));
        let menu = &mut self.omnibar.menu;
        menu.context = (!on_map).then(|| CONTEXT_COMMANDS.to_string());
        menu.set_query(query);
        let mut lane = link.map_or_else(Vec::new, |ContentLink { source, url, asker }| {
            vec![
                (
                    OPEN_LINK.to_string(),
                    Action::FollowContentLink {
                        source,
                        url: url.clone(),
                        new_surface: true,
                        asker,
                    },
                ),
                (COPY_LINK.to_string(), Action::CopyText(url.clone())),
                (KEEP_LINK.to_string(), Action::KeepLink { source, url }),
            ]
        });
        if on_map {
            let mut map = self.map_rows(query);
            if query.trim().is_empty() {
                map.truncate(rows.saturating_sub(2).max(1));
            }
            lane.extend(map);
        }
        let rest = self.command_lane(&self.omnibar.menu, rows.saturating_sub(lane.len()));
        let rest: Vec<_> = rest
            .into_iter()
            .filter(|(label, _)| !lane.iter().any(|(lead, _)| lead == label))
            .collect();
        lane.extend(rest);
        lane
    }

    fn map_rows(&self, query: &str) -> Vec<(String, Action)> {
        let node = self
            .omnibar
            .context
            .as_ref()
            .and_then(|context| match context.focus {
                FocusTarget::Graph(pane) => self.graph_pane_focused_member(pane),
                _ => None,
            })
            .is_some();
        let query = query.trim().to_lowercase();
        let catalog = self.command_catalog();
        let mut rows: Vec<(usize, String, Action)> = catalog
            .set
            .commands()
            .iter()
            .filter(|command| query.is_empty() || command.label.to_lowercase().contains(&query))
            .filter_map(|command| {
                let action = catalog.action(&command.id)?;
                let rank = map_rank(action, node)?;
                Some((rank, command.label.clone(), action.clone()))
            })
            .collect();
        rows.sort_by_key(|(rank, _, _)| *rank);
        rows.dedup_by_key(|(rank, _, _)| *rank);
        rows.into_iter().map(|(_, label, action)| (label, action)).collect()
    }

    pub(in super::super) fn keep_link(&mut self, source: Uuid, url: String) -> Vec<Effect> {
        let Some(graph) = self.pane_or_unique_member_graph(source) else {
            return vec![Effect::Redraw];
        };
        let node = self
            .graph_pane_for_navigation(graph)
            .and_then(|pane| {
                self.with_graph_pane(pane, |canvas| {
                    if let Some(existing) =
                        canvas.graph().get_node_by_url(&url).map(|(_, node)| node.id)
                    {
                        canvas.ingest_graph(|graph| link_existing(graph, source, existing));
                        return Some(existing);
                    }
                    let selected = canvas.selected_members();
                    let minted = canvas.follow_link(source, &url, true);
                    canvas.set_selected_members(&selected);
                    minted
                })
            })
            .flatten();
        let Some(node) = node else {
            return vec![Effect::Redraw];
        };
        let mut effects = self.keep_node(node);
        effects.extend(self.graph_snapshot_save_effect(graph));
        effects
    }
}

fn link_existing(graph: &mut kernel::graph::Graph, source: Uuid, member: Uuid) -> bool {
    use kernel::graph::{NavigationTrigger, RelationClaim, apply};
    use mere::profile::core;
    let (Some(from), Some(to)) = (
        graph.get_node_key_by_id(source),
        graph.get_node_key_by_id(member),
    ) else {
        return false;
    };
    if from == to {
        return false;
    }
    let hyperlink =
        mere::model::RelationSelector::predicate(core::iri(core::ids::REL_HYPERLINK));
    let linked = graph
        .projected_relations_between(from, to)
        .any(|(_, relation)| relation.has_relation(&hyperlink));
    let traversed = graph
        .find_edge_key(from, to)
        .and_then(|edge| graph.get_edge(edge))
        .is_some_and(|edge| !edge.traversals().is_empty());
    if !linked {
        let _ = apply::assert_relation(
            graph,
            from,
            to,
            RelationClaim::of(core::ids::REL_HYPERLINK),
        );
    }
    if !traversed {
        apply::apply_graph_delta(
            graph,
            apply::GraphDelta::AppendTraversal {
                from,
                to,
                trigger: NavigationTrigger::LinkClick,
                timestamp_ms: None,
            },
        );
    }
    !(linked && traversed)
}

fn map_rank(action: &Action, node: bool) -> Option<usize> {
    let rank = match action {
        Action::OpenInWorkbench if node => 0,
        Action::KeepNode { .. } if node => 1,
        Action::FoldSelection if node => 2,
        Action::DeleteFocusedNode if node => 3,
        Action::Collection(Command::Ask(Question::Add(_))) if node => 4,
        Action::ShowConnection(_) => 5,
        Action::FitView => 10,
        Action::ToggleIsometric => 11,
        Action::OrbitBy(delta) if *delta < 0.0 => 12,
        Action::OrbitBy(_) => 13,
        Action::TogglePhysics => 14,
        Action::ReseedLayout => 15,
        _ => return None,
    };
    Some(rank)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(app: &App) -> Vec<String> {
        app.omnibar
            .suggestions
            .iter()
            .filter_map(|row| match row {
                crate::ui::Suggestion::Act { label, .. } => Some(label.clone()),
                _ => None,
            })
            .collect()
    }

    fn page(app: &mut App, url: &str) -> (Uuid, FocusTarget) {
        app.update(Action::OpenAddress(url.into()));
        let member = app.graph_runtimes.focused_member().unwrap();
        let focus = FocusTarget::Content {
            node: member,
            appearance: crate::surface::SurfaceId::content(member),
        };
        app.focus = focus;
        (member, focus)
    }

    #[test]
    fn a_right_click_opens_the_command_set_at_the_pointer() {
        let mut app = App::test_stub();
        let (_, focus) = page(&mut app, "https://first.test/");
        app.set_link_preview(Some("https://stale.test/".into()));
        app.update(Action::OmnibarOpenAt {
            at: (40.0, 50.0),
            link: None,
        });
        let context = app.omnibar.context.clone().unwrap();
        assert_eq!((context.at, context.focus, context.link), ((40.0, 50.0), focus, None));
        assert_eq!(app.omnibar.command_query(), Some(""), "the field is the search");
        let rows = labels(&app);
        let limit = app.shell_chrome_config().omnibar.context_rows;
        assert!(rows.len() <= limit && rows.last().map(String::as_str) == Some(ALL_COMMANDS_ROW));

        app.update(Action::OmnibarInsert("relo".into()));
        let found = labels(&app);
        assert!(!found.is_empty() && found.iter().all(|label| label.to_lowercase().contains("relo")));
        app.update(Action::OmnibarClose);
        assert_eq!(app.focus, focus, "closing gives the page its focus back");

        app.update(Action::OmnibarOpen { command: true });
        assert!(app.omnibar.context.is_none() && app.omnibar.text() == ">");
    }

    #[test]
    fn a_right_click_on_map_leads_with_map_rows_not_the_pages() {
        let label = |action: Action| {
            crate::action::palette_actions()
                .into_iter()
                .find(|(_, row)| *row == action)
                .map(|(label, _)| label)
                .unwrap()
        };
        let mut app = App::test_stub();
        page(&mut app, "https://first.test/");
        let pane = app.default_graph_pane();
        app.focus = FocusTarget::Graph(pane);
        app.update(Action::OmnibarOpenAt {
            at: (40.0, 50.0),
            link: None,
        });
        let rows = labels(&app);
        let limit = app.shell_chrome_config().omnibar.context_rows;
        assert!(rows.len() <= limit && rows.last().map(String::as_str) == Some(ALL_COMMANDS_ROW));
        assert_eq!(
            rows[..4],
            [
                label(Action::OpenInWorkbench),
                "Keep page".to_string(),
                label(Action::FoldSelection),
                label(Action::DeleteFocusedNode),
            ]
        );
        assert_eq!(rows[4], "Add to collection…");
        assert!(rows.contains(&label(Action::FitView)));
        app.update(Action::OmnibarInsert("orbit".into()));
        assert_eq!(labels(&app)[..2], [label(Action::OrbitBy(-0.15)), label(Action::OrbitBy(0.15))]);
        app.update(Action::OmnibarClose);
        assert_eq!(app.focus, FocusTarget::Graph(pane));
    }

    #[test]
    fn a_file_address_is_typed_and_committed_one_character_at_a_time() {
        let mut app = App::test_stub();
        app.update(Action::OmnibarOpen { command: false });
        for character in "file:///C:".chars() {
            app.update(Action::OmnibarInsert(character.into()));
        }
        app.update(Action::OmnibarCommit);
        assert!(!app.omnibar.open);
    }

    #[test]
    fn a_links_rows_lead_and_keep_adds_a_kept_node_without_opening_it() {
        let mut app = App::test_stub();
        let (member, focus) = page(&mut app, "https://first.test/");
        let link = "https://first.test/next".to_string();
        let open = |app: &mut App| {
            app.update(Action::OmnibarOpenAt {
                at: (40.0, 50.0),
                link: Some(ContentLink {
                    source: member,
                    url: link.clone(),
                    asker: Default::default(),
                }),
            });
        };
        open(&mut app);
        assert_eq!(labels(&app)[..3], [OPEN_LINK, COPY_LINK, KEEP_LINK]);
        assert!(labels(&app).len() <= app.shell_chrome_config().omnibar.context_rows);

        let effects = app.update(Action::OmnibarCommitRow(1));
        assert!(effects.contains(&Effect::CopyText(link.clone())));
        assert_eq!(app.focus, focus);

        let count = app.graph_runtimes.graph().node_count();
        open(&mut app);
        let effects = app.update(Action::OmnibarCommitRow(2));
        let graph = app.graph_runtimes.graph();
        assert_eq!(graph.node_count(), count + 1);
        let kept = graph.get_node_by_url(&link).unwrap().1.id;
        let source_key = graph.get_node_key_by_id(member).unwrap();
        let kept_key = graph.get_node_key_by_id(kept).unwrap();
        let hyperlink = mere::model::RelationSelector::predicate(mere::profile::core::iri(
            mere::profile::core::ids::REL_HYPERLINK,
        ));
        assert!(
            graph
                .projected_relations_between(source_key, kept_key)
                .any(|(_, relation)| relation.has_relation(&hyperlink))
        );
        assert!(app.node_is_kept(kept) && !app.node_is_kept(member));
        assert_eq!(app.graph_runtimes.focused_member(), Some(member), "selection stays");
        assert_eq!(app.focus, focus, "and so does the page's focus");
        assert!(!effects.iter().any(|effect| matches!(
            effect,
            Effect::FetchPage { .. } | Effect::SpawnContent { .. }
        )));

        open(&mut app);
        app.update(Action::OmnibarCommitRow(2));
        assert_eq!(app.graph_runtimes.graph().node_count(), count + 1);
    }

    #[test]
    fn keeping_a_link_links_its_page_and_leaves_any_selection_alone() {
        for existing in [false, true] {
            for selected in 0..3 {
                let mut app = App::test_stub();
                let (source, focus) = page(&mut app, "https://first.test/");
                let pane = app.default_graph_pane();
                let link = "https://first.test/next".to_string();
                let members = app
                    .with_graph_pane(pane, |canvas| {
                        let others = ["a", "b"].map(|name| {
                            canvas.open_member_as_new_node(None, &format!("https://{name}.test/"))
                        });
                        if existing {
                            canvas.open_member_as_new_node(None, &link);
                        }
                        canvas.set_selected_members(&others[..selected]);
                        others
                    })
                    .unwrap();
                let selection = |app: &mut App| {
                    let mut held = app
                        .with_graph_pane(pane, |canvas| canvas.selected_members())
                        .unwrap();
                    held.sort();
                    held
                };
                let mut expected = members[..selected].to_vec();
                expected.sort();
                app.focus = focus;
                let history = |app: &App, id: Uuid| {
                    let graph = app.graph_runtimes.graph();
                    let key = graph.get_node_key_by_id(id).unwrap();
                    graph.node_history_projection(key).entries.len()
                };
                let visits = app
                    .graph_runtimes
                    .graph()
                    .get_node_by_url(&link)
                    .map(|(_, node)| node.id)
                    .map(|id| history(&app, id));
                for _ in 0..2 {
                    let effects = app.update(Action::KeepLink {
                        source,
                        url: link.clone(),
                    });
                    assert!(!effects.iter().any(|effect| matches!(
                        effect,
                        Effect::FetchPage { .. } | Effect::SpawnContent { .. }
                    )));
                    assert_eq!(selection(&mut app), expected, "{existing} {selected}");
                    assert_eq!(app.focus, focus);
                }
                let graph = app.graph_runtimes.graph();
                let kept = graph.get_node_by_url(&link).unwrap().1.id;
                let (from, to) = (
                    graph.get_node_key_by_id(source).unwrap(),
                    graph.get_node_key_by_id(kept).unwrap(),
                );
                let hyperlink = mere::model::RelationSelector::predicate(
                    mere::profile::core::iri(mere::profile::core::ids::REL_HYPERLINK),
                );
                assert!(
                    graph
                        .projected_relations_between(from, to)
                        .any(|(_, relation)| relation.has_relation(&hyperlink)),
                    "{existing} {selected}"
                );
                let edge = graph.find_edge_key(from, to).unwrap();
                assert_eq!(graph.get_edge(edge).unwrap().traversals().len(), 1);
                assert!(app.node_is_kept(kept));
                if let Some(visits) = visits {
                    assert_eq!(history(&app, kept), visits, "keeping is not a visit");
                }
            }
        }
    }
}
