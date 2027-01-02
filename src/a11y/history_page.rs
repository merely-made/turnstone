use super::*;
use crate::history_page::{EffectiveHistoryConfig, HistoryPageAction, HistoryPageModel};

const BASE: &str = "turnstone/chrome/history-page";

pub(super) struct HistoryNodes {
    pub region: NodeId,
    pub nodes: Vec<(NodeId, Node)>,
    pub controls: Vec<(NodeId, HistoryPageAction)>,
}

struct Builder {
    nodes: Vec<(NodeId, Node)>,
    controls: Vec<(usize, NodeId, HistoryPageAction)>,
    next: usize,
}

impl Builder {
    fn control(&mut self, label: impl Into<String>, action: HistoryPageAction) -> NodeId {
        let index = self.next;
        self.next += 1;
        self.control_at(index, label, action)
    }

    fn control_at(
        &mut self,
        index: usize,
        label: impl Into<String>,
        action: HistoryPageAction,
    ) -> NodeId {
        let id = node_id_for_path(&format!("{BASE}/control/{index}"));
        let mut button = Node::new(Role::Button);
        button.set_label(label.into());
        button.add_action(accesskit::Action::Click);
        button.add_action(accesskit::Action::Focus);
        self.nodes.push((id, button));
        self.controls.push((index, id, action));
        id
    }

    fn holding(&mut self, path: &str, role: Role, label: &str, children: Vec<NodeId>) -> NodeId {
        let id = if path.is_empty() {
            region()
        } else {
            node_id_for_path(&format!("{BASE}/{path}"))
        };
        let mut node = Node::new(role);
        if !label.is_empty() {
            node.set_label(label);
        }
        node.set_children(children);
        self.nodes.push((id, node));
        id
    }
}

pub(super) fn region() -> NodeId {
    node_id_for_path(BASE)
}

pub(super) fn control(app: &App, index: usize) -> Option<(NodeId, HistoryPageAction)> {
    let controls = history_nodes(app)?.controls;
    controls.into_iter().nth(index)
}

pub(super) fn history_nodes(app: &App) -> Option<HistoryNodes> {
    if !app.history_page.open {
        return None;
    }
    let config = app.effective_history_config();
    let mut build = Builder {
        nodes: Vec::new(),
        controls: Vec::new(),
        next: 0,
    };
    let children = if config.all_sections_off() {
        Vec::new()
    } else {
        sections(&mut build, &app.history_page.model, &config)
    };
    let region = build.holding("", Role::Region, "History page", children);
    build.controls.sort_by_key(|(index, ..)| *index);
    Some(HistoryNodes {
        region,
        nodes: build.nodes,
        controls: build
            .controls
            .into_iter()
            .map(|(_, id, action)| (id, action))
            .collect(),
    })
}

fn sections(
    build: &mut Builder,
    model: &HistoryPageModel,
    config: &EffectiveHistoryConfig,
) -> Vec<NodeId> {
    use pandect::HistorySessions;
    let mut children = vec![
        build.control(
            "All sessions",
            HistoryPageAction::SetSessions(HistorySessions::All),
        ),
        build.control(
            "This session",
            HistoryPageAction::SetSessions(HistorySessions::Current),
        ),
    ];
    for (i, notice) in model.notices().iter().enumerate() {
        children.push(build.holding(&format!("notice/{i}"), Role::Status, notice, Vec::new()));
    }
    if config.last_trail
        && let Some(trail) = &model.last_trail
    {
        if let Some((session, name)) = &trail.foreign_session {
            let label = format!("Open that session: {name}");
            children.push(build.control(label, HistoryPageAction::OpenSession(*session)));
        }
        let first = build.next;
        build.next += trail.visit_order.len();
        let mut items = Vec::new();
        for (i, entry) in trail.visit_order.iter().enumerate() {
            let open = build.control_at(
                first + entry.position,
                entry.accessible_label(),
                HistoryPageAction::OpenAddress(entry.url.clone()),
            );
            items.push(build.holding(&format!("trail/{i}"), Role::ListItem, "", vec![open]));
        }
        children.push(build.holding("trail", Role::List, "Last trail", items));
    }
    if config.unfinished {
        let mut items = Vec::new();
        for (i, row) in model.unfinished.iter().enumerate() {
            let label = format!("{} ({}%)", row.title, row.percent);
            let mut row_controls = vec![
                build.control(label, HistoryPageAction::OpenUnfinished(row.target())),
                build.control(format!("Done: {}", row.title), row.done()),
            ];
            if let Some(name) = &row.foreign_session {
                let label = format!("Open that session: {name}");
                row_controls.push(build.control(label, HistoryPageAction::OpenSession(row.session)));
            }
            items.push(build.holding(&format!("unfinished/{i}"), Role::ListItem, "", row_controls));
        }
        children.push(build.holding("unfinished", Role::List, "Unfinished", items));
    }
    if config.keep_coming_back {
        let mut items = Vec::new();
        for (i, row) in model.keep_coming_back.iter().enumerate() {
            let label = format!("{} ({})", row.title, row.site);
            let mut row_controls =
                vec![build.control(label, HistoryPageAction::OpenAddress(row.url.clone()))];
            if let Some((session, name)) = &row.foreign_session {
                let label = format!("Open that session: {name}");
                row_controls.push(build.control(label, HistoryPageAction::OpenSession(*session)));
            }
            items.push(build.holding(&format!("recurring/{i}"), Role::ListItem, "", row_controls));
        }
        children.push(build.holding("recurring", Role::List, "Keep coming back to", items));
    }
    children
}
