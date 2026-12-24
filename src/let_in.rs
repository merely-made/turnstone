//! Everything let in that can act: what it is, what it may do, what it changed
//! here, and undoing that. It reads the records other parts keep.

use std::collections::{BTreeMap, BTreeSet};

use command_packs::RunRecord;
use kernel::graph::{Graph, KeptUndo};
use serde_json::{Value, json};
use servitor::resident::Lifecycle;
use uuid::Uuid;

use crate::app::App;

/// A run whose undo is larger than this is saved without it.
const UNDO_LIMIT: usize = 64 * 1024;
const LATEST: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LetIn {
    Pack(String),
    Resident(Uuid),
    /// A script or component taken off the list, by its subject.
    Removed(String),
}

/// What something did to this map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub runs: usize,
    pub pages: usize,
    pub latest: Vec<String>,
    pub undoable: usize,
    pub undone: usize,
    pub kept: u64,
    pub too_big: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidentRow {
    pub member: Uuid,
    pub name: String,
    pub component: bool,
    pub state: String,
    pub paused: bool,
    pub checksum: String,
    pub signed: String,
    pub may: String,
    /// The version it can go back to.
    pub previous: Option<String>,
    pub changes: Changes,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub residents: Vec<ResidentRow>,
    pub packs: BTreeMap<String, Changes>,
    /// Gone from the list, with changes that can still be undone.
    pub removed: Vec<(LetIn, String, Changes)>,
    pub problem: Option<String>,
}

fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

impl Changes {
    pub fn line(&self) -> String {
        if self.runs == 0 {
            return "Has changed nothing on this map".into();
        }
        let mut text =
            format!("Changed {} in {}", count(self.pages, "page"), count(self.runs, "run"));
        if !self.latest.is_empty() {
            text.push_str(&format!(": {}", self.latest.join(", ")));
        }
        if self.undone > 0 {
            text.push_str(&format!(". {} undone", count(self.undone, "run")));
            if self.kept > 0 {
                let kept = usize::try_from(self.kept).unwrap_or(usize::MAX);
                text.push_str(&format!(", keeping {} made since", count(kept, "change")));
            }
        }
        if self.too_big > 0 {
            text.push_str(&format!(". {} too large to undo", count(self.too_big, "run")));
        }
        text
    }

    /// `itself` is its own node, which its links reach and it did not change.
    fn of<'a>(
        runs: impl Iterator<Item = &'a RunRecord>,
        graph: &Graph,
        itself: Option<Uuid>,
    ) -> Self {
        let mut out = Self::default();
        let itself = itself.map(|id| id.to_string());
        let mut pages = BTreeSet::new();
        for run in runs {
            out.runs += 1;
            for id in run.changed.iter().filter(|id| itself.as_ref() != Some(id)) {
                if pages.insert(id.clone())
                    && out.latest.len() < LATEST
                    && let Some((_, node)) =
                        Uuid::parse_str(id).ok().and_then(|id| graph.get_node_by_id(id))
                {
                    let title = node.title.trim();
                    out.latest.push(if title.is_empty() { node.url() } else { title }.to_string());
                }
            }
            let Some(receipt) = &run.receipt else { continue };
            out.undoable += usize::from(receipt.get("undo").is_some());
            out.undone += usize::from(receipt.get("undone_at").is_some());
            out.too_big += usize::from(receipt.get("undo_too_big").is_some());
            out.kept += receipt["kept"].as_u64().unwrap_or(0);
        }
        out.pages = pages.len();
        out
    }
}

/// What to save with a run so it can be undone after a restart. `before` is the
/// map as the run began.
pub fn receipt(app: &App, before: &Graph, cursor: u64, author: &str) -> Option<Value> {
    let graph = app.graph_runtimes.active_graph();
    let change: Vec<_> = {
        let journal = app.journal.lock().ok()?;
        let entries = journal.entries().iter().rev().take_while(|entry| entry.seq > cursor);
        entries
            .filter(|entry| entry.author.id == author && entry.origin.graph == graph)
            .map(|entry| entry.delta.clone())
            .collect()
    };
    let change: Vec<_> = change.into_iter().rev().collect();
    let undo = KeptUndo::of(&change, before, app.graph_runtimes.graph());
    if undo.is_empty() {
        return None;
    }
    let undo = serde_json::to_value(&undo).ok()?;
    if undo.to_string().len() > UNDO_LIMIT {
        return Some(json!({ "undo_too_big": true }));
    }
    Some(json!({ "undo": undo }))
}

pub(crate) fn here(app: &App) -> String {
    format!("session:{}", app.session_id.as_uuid())
}

pub(crate) fn by_pack(run: &RunRecord, id: &str, here: &str) -> bool {
    run.name == id && run.target.as_deref() == Some(here)
}

pub fn listing(app: &App) -> Listing {
    let graph = app.graph_runtimes.graph();
    let mut out = Listing {
        problem: app.denizens.admission_error.clone(),
        ..Listing::default()
    };
    let mut subjects = BTreeSet::new();
    for (member, resident) in &app.denizens.residents {
        let subject = resident.subject.to_hex();
        let record = app.denizens.admissions.get(*member);
        let runs = app.resident_changes.iter().flat_map(|log| log.records());
        let release = record.and_then(|record| record.release.as_ref());
        let lifecycle = resident.binding.lifecycle;
        let skipped = record.map_or(0, |record| record.skipped);
        out.residents.push(ResidentRow {
            member: *member,
            name: resident.label.clone(),
            component: graph
                .facets()
                .facets_of(member)
                .is_some_and(|facets| {
                    facets.iter().any(|(id, _)| id.as_str() == crate::denizen::COMPONENT_FACET)
                }),
            state: match lifecycle {
                Lifecycle::Active => "Running".into(),
                Lifecycle::Paused if skipped > 0 => {
                    format!("Paused, {} skipped", count(usize::try_from(skipped).unwrap_or(0), "run"))
                },
                Lifecycle::Paused => "Paused".into(),
                Lifecycle::Revoked => "Stopped: it must be installed again".into(),
            },
            paused: lifecycle == Lifecycle::Paused,
            checksum: crate::resident_admission::revision_text(&resident.binding.revision),
            signed: release.map_or_else(
                || "Unsigned: changes to it always ask".into(),
                |release| format!("Version {}, signed by {}", release.version, release.author),
            ),
            may: record
                .filter(|record| !record.asks.is_empty())
                .map_or_else(|| "none recorded".into(), |record| record.asks.join(", ")),
            previous: record.and_then(|record| record.previous.as_ref()).map(|previous| {
                previous
                    .release
                    .as_ref()
                    .map_or_else(|| "the earlier version".into(), |r| r.version.to_string())
            }),
            changes: Changes::of(runs.filter(|run| run.command == subject), graph, Some(*member)),
        });
        subjects.insert(subject);
    }
    out.residents.sort_by(|a, b| (&a.name, a.member).cmp(&(&b.name, b.member)));

    if let Some(log) = &app.resident_changes {
        let gone: BTreeMap<_, _> = log
            .records()
            .filter(|run| !subjects.contains(&run.command))
            .map(|run| (run.command.clone(), run.name.clone()))
            .collect();
        for (subject, name) in gone {
            let changes =
                Changes::of(log.records().filter(|run| run.command == subject), graph, None);
            if changes.undoable > 0 {
                out.removed.push((LetIn::Removed(subject), name, changes));
            }
        }
    }
    if let Some(packs) = &app.packs {
        let installed: BTreeSet<_> = packs.rows().into_iter().map(|row| row.id).collect();
        let here = here(app);
        packs.read_runs(|log| {
            let names: BTreeSet<_> = log.records().map(|run| run.name.clone()).collect();
            for id in names {
                let changes =
                    Changes::of(log.records().filter(|run| by_pack(run, &id, &here)), graph, None);
                if installed.contains(&id) {
                    out.packs.insert(id, changes);
                } else if changes.undoable > 0 {
                    out.removed.push((LetIn::Pack(id.clone()), id, changes));
                }
            }
        });
    }
    out
}
