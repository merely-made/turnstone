use kernel::graph::apply::{GraphDelta, apply_graph_delta};
pub use scenomise::history::Change;
use scenomise::history::RevisionChanges;
use scenomise::host_dataset::{
    HOST_DATASET_SCHEMA_V1, HostDatasetRevision, HostDatasetRevisionV2, HostDatasetV1,
    HostDatasetV2,
};

use crate::host_dataset_view::{HostDatasetView, host_dataset_view};
use scenomise::projection::ProjectionDataset;

pub fn change_word(change: Change) -> &'static str {
    match change {
        Change::Added => "added",
        Change::Updated => "updated",
        Change::Stable => "stable",
        Change::Removed => "removed",
    }
}

pub fn change_mark(change: Change) -> &'static str {
    match change {
        Change::Added => "+",
        Change::Updated => "~",
        Change::Stable => "\u{b7}",
        Change::Removed => "\u{2212}",
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewedChange {
    pub occurrence_id: String,
    pub label: String,
    pub change: Change,
    pub fields: Vec<String>,
    pub relationships_differ: bool,
}

impl ViewedChange {
    pub fn spoken(&self) -> String {
        let mut parts = self.fields.clone();
        if self.relationships_differ {
            parts.push("relations".into());
        }
        let text = format!("{}: {}", self.label, change_word(self.change));
        if parts.is_empty() {
            text
        } else {
            format!("{text} ({})", parts.join(", "))
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewedRelationChange {
    pub id: String,
    pub label: String,
    pub from: String,
    pub to: String,
    pub change: Change,
}

impl ViewedRelationChange {
    pub fn spoken(&self) -> String {
        format!(
            "{}: {} to {}, {}",
            self.label,
            self.from,
            self.to,
            change_word(self.change)
        )
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ViewedChanges {
    pub occurrences: Vec<ViewedChange>,
    pub relationships: Vec<ViewedRelationChange>,
}

impl ViewedChanges {
    pub fn count(&self, change: Change) -> usize {
        self.occurrences
            .iter()
            .filter(|entry| entry.change == change)
            .count()
    }

    pub fn summary(&self) -> String {
        [
            Change::Added,
            Change::Updated,
            Change::Stable,
            Change::Removed,
        ]
        .into_iter()
        .map(|change| format!("{} {}", self.count(change), change_word(change)))
        .collect::<Vec<_>>()
        .join(", ")
    }

    pub fn spoken(&self) -> Vec<String> {
        self.occurrences
            .iter()
            .map(ViewedChange::spoken)
            .chain(
                self.relationships
                    .iter()
                    .filter(|entry| entry.change != Change::Stable)
                    .map(ViewedRelationChange::spoken),
            )
            .collect()
    }
}

pub struct HistoryView {
    pub view: HostDatasetView,
    pub changes: Option<ViewedChanges>,
}

pub fn checkpoint_text(history: &HostDatasetV2, index: usize) -> String {
    let revision = history
        .revisions
        .get(index)
        .map_or("", |entry| entry.revision.as_str());
    format!(
        "Checkpoint {} of {}: {revision}",
        index + 1,
        history.revisions.len()
    )
}

pub fn revision_envelope(history: &HostDatasetV2, index: usize) -> Option<HostDatasetV1> {
    let entry = history.revisions.get(index)?;
    Some(HostDatasetV1 {
        schema: HOST_DATASET_SCHEMA_V1.to_owned(),
        dataset: entry.dataset.clone(),
        relationships: entry.relationships.clone(),
        revisions: history.revisions[..=index]
            .iter()
            .map(|entry| HostDatasetRevision {
                sequence: entry.sequence,
                revision: entry.revision.clone(),
            })
            .collect(),
    })
}

pub fn host_history_view(history: &HostDatasetV2, index: usize) -> Result<HistoryView, String> {
    let envelope = revision_envelope(history, index)
        .ok_or_else(|| format!("the history has no checkpoint {}", index + 1))?;
    history_view(history, index, host_dataset_view(&envelope)?)
}

pub fn history_view(
    history: &HostDatasetV2,
    index: usize,
    mut view: HostDatasetView,
) -> Result<HistoryView, String> {
    let envelope = revision_envelope(history, index)
        .ok_or_else(|| format!("the history has no checkpoint {}", index + 1))?;
    if view.revision != envelope.dataset.revision.as_str() {
        return Err("The view does not represent the selected checkpoint".into());
    }
    let changes = if history.revisions.len() > 1 {
        history.changes_at(index)
    } else {
        None
    };
    let previous = index
        .checked_sub(1)
        .and_then(|previous| history.revisions.get(previous));
    let changes = changes.map(|changes| {
        mark_changes(&mut view, &changes);
        viewed_changes(&changes, &envelope, previous)
    });
    Ok(HistoryView { view, changes })
}

pub fn mark_changes(view: &mut HostDatasetView, changes: &RevisionChanges) {
    for entry in &changes.occurrences {
        let url = format!("urn:host-dataset:{}", entry.occurrence_id);
        let Some((key, _)) = view.graph.get_node_by_url(&url) else {
            continue;
        };
        let title = format!(
            "{} {}",
            change_mark(entry.change),
            view.graph.node_display_label(key)
        );
        apply_graph_delta(&mut view.graph, GraphDelta::SetNodeTitle { key, title });
    }
}

fn label_of(dataset: &ProjectionDataset, occurrence: &str) -> String {
    dataset
        .occurrences
        .iter()
        .find(|entry| entry.occurrence_id == occurrence)
        .and_then(|entry| entry.values.get("label"))
        .and_then(|value| value.text())
        .unwrap_or(occurrence)
        .to_owned()
}

fn viewed_changes(
    changes: &RevisionChanges,
    current: &HostDatasetV1,
    previous: Option<&HostDatasetRevisionV2>,
) -> ViewedChanges {
    let dataset = &current.dataset;
    let named_in = |change: Change| match (change, previous) {
        (Change::Removed, Some(previous)) => &previous.dataset,
        _ => dataset,
    };
    let occurrences = changes
        .occurrences
        .iter()
        .map(|entry| ViewedChange {
            occurrence_id: entry.occurrence_id.clone(),
            label: label_of(named_in(entry.change), &entry.occurrence_id),
            change: entry.change,
            fields: entry.fields.clone(),
            relationships_differ: entry.relationships_differ,
        })
        .collect();
    let relationship_label = |id: &str| {
        current
            .relationships
            .iter()
            .chain(previous.map_or(&[][..], |previous| &previous.relationships))
            .find(|relationship| relationship.id == id)
            .map(|relationship| relationship.label.clone())
    };
    let relationships = changes
        .relationships
        .iter()
        .map(|entry| ViewedRelationChange {
            id: entry.id.clone(),
            label: relationship_label(&entry.id).unwrap_or_else(|| entry.id.clone()),
            from: label_of(dataset, &entry.from_occurrence),
            to: label_of(dataset, &entry.to_occurrence),
            change: entry.change,
        })
        .collect();
    ViewedChanges {
        occurrences,
        relationships,
    }
}

#[cfg(test)]
#[path = "host_history_view_tests.rs"]
mod tests;
