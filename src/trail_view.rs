use incipit::trail::{TrailInput, TrailItem, TrailRemoved, build_trail_items};

use crate::app::App;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowAction {
    Title,
    Muted,
    Navigate(String),
    Recover(String),
    RecoverSession(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailRow {
    pub text: String,
    pub action: RowAction,
}

pub fn trail_rows(app: &App) -> Vec<TrailRow> {
    let graph = app.graph_runtimes.graph();
    let recent = crate::session::recent_visited_urls(graph, 8);
    let history: Vec<String> = app
        .graph_runtimes
        .focused_member()
        .and_then(|m| graph.get_node_by_id(m).map(|(key, _)| key))
        .map(|key| graph.node_history_projection(key).entries)
        .unwrap_or_default();

    let mut seen = std::collections::HashSet::new();
    let removed: Vec<TrailRemoved> = app
        .removed
        .iter()
        .filter(|r| graph.get_node_key_by_id(r.node_id).is_none())
        .filter(|r| seen.insert(r.node_id))
        .take(8)
        .map(|r| TrailRemoved {
            url: r.url.clone(),
            node_id: r.node_id.to_string(),
        })
        .collect();

    let items = build_trail_items(&TrailInput {
        recent_urls: recent.clone(),
        history_urls: history.clone(),
        removed,
    });

    let mut recent_it = recent.into_iter();
    let mut history_it = history.into_iter();
    let mut in_history = false;
    let mut rows: Vec<TrailRow> = items
        .into_iter()
        .map(|item| match item {
            TrailItem::SectionTitle(title) => {
                in_history = title == "This node";
                TrailRow {
                    text: title.to_string(),
                    action: RowAction::Title,
                }
            },
            TrailItem::MutedRow(text) => TrailRow {
                text: text.to_string(),
                action: RowAction::Muted,
            },
            TrailItem::Row(text) => {
                let url = if in_history {
                    history_it.next()
                } else {
                    recent_it.next()
                };
                TrailRow {
                    text,
                    action: url.map(RowAction::Navigate).unwrap_or(RowAction::Muted),
                }
            },
            TrailItem::Recover { text, node_id } => TrailRow {
                text: format!("Recover {text}"),
                action: RowAction::Recover(node_id),
            },
        })
        .collect();

    if !app.trash.is_empty() {
        rows.push(TrailRow {
            text: "Removed sessions".to_string(),
            action: RowAction::Title,
        });
        for m in app.trash.iter().take(8) {
            let label = m
                .display_name
                .clone()
                .unwrap_or_else(|| m.session_id.as_uuid().to_string()[..8].to_string());
            rows.push(TrailRow {
                text: format!("Recover session {label}"),
                action: RowAction::RecoverSession(m.session_id.as_uuid().to_string()),
            });
        }
    }
    rows
}
