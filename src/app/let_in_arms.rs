use command_packs::RunRecord;
use kernel::graph::{Graph, KeptUndo, removes};
use mere::session::SessionGraph;
use serde_json::{Value, json};

use super::*;
use crate::let_in::{LetIn, by_pack, here};

impl App {
    pub(super) fn set_let_in_paused(&mut self, who: LetIn, paused: bool) -> Vec<Effect> {
        let result = match &who {
            LetIn::Resident(member) => self.set_denizen_paused(*member, paused),
            LetIn::Pack(id) => match &self.packs {
                Some(packs) => packs.set_paused(id, paused),
                None => Err("command packs are not available".into()),
            },
            LetIn::Removed(_) => Err("it is no longer installed".into()),
        };
        if let Err(why) = result {
            self.events.push(AppEvent::LetInRefused(why));
        }
        self.recompute_omnibar_suggestions();
        vec![Effect::Redraw]
    }

    /// Undo every run of this one on this map that can still be undone, newest
    /// first. Anything changed since stays.
    pub(super) fn undo_let_in_changes(&mut self, who: &LetIn) -> Vec<Effect> {
        let here = here(self);
        let subject = match who {
            LetIn::Resident(member) => {
                self.denizens.residents.get(member).map(|resident| resident.subject.to_hex())
            },
            LetIn::Removed(subject) => Some(subject.clone()),
            LetIn::Pack(_) => None,
        };
        let theirs = |run: &RunRecord| match who {
            LetIn::Pack(id) => by_pack(run, id, &here),
            _ => subject.as_ref() == Some(&run.command),
        };
        let mut undos: Vec<Value> = Vec::new();
        let mut collect = |log: &command_packs::RunLog| {
            let theirs = log.records().filter(|run| theirs(run));
            undos.extend(theirs.filter_map(|run| run.receipt.as_ref()?.get("undo").cloned()));
        };
        match (who, &self.packs, &self.resident_changes) {
            (LetIn::Pack(_), Some(packs), _) => packs.read_runs(collect),
            (LetIn::Pack(_), None, _) => {},
            (_, _, Some(log)) => collect(log),
            _ => {},
        }

        let mut effects = Vec::new();
        let mut kept = Vec::new();
        for undo in undos {
            // An unreadable one is counted as kept, since nothing is undone.
            kept.push(serde_json::from_value::<KeptUndo>(undo).map_or(1, |undo| {
                self.apply_undo(&undo, &mut effects)
            }));
        }
        let total: usize = kept.iter().sum();
        let mut kept = kept.into_iter();
        let at = command_packs::now_unix();
        let mark = |run: &mut RunRecord| {
            let undoable = run.receipt.as_ref().is_some_and(|r| r.get("undo").is_some());
            if !undoable || !theirs(run) {
                return false;
            }
            run.receipt = Some(json!({ "undone_at": at, "kept": kept.next().unwrap_or(0) }));
            true
        };
        let saved = match (who, &self.packs, &mut self.resident_changes) {
            (LetIn::Pack(_), Some(packs), _) => packs.edit_runs(mark),
            (LetIn::Pack(_), None, _) => Ok(()),
            (_, _, Some(log)) => log.edit(mark).map_err(|error| error.to_string()),
            _ => Ok(()),
        };
        self.events.push(match saved {
            Ok(()) => AppEvent::LetInUndone { kept: total },
            Err(why) => AppEvent::LetInRefused(why),
        });
        effects.extend([Effect::SaveSession, Effect::Redraw]);
        effects
    }

    /// Apply one run's undo and say how many parts were kept.
    fn apply_undo(&mut self, undo: &KeptUndo, effects: &mut Vec<Effect>) -> usize {
        let plan = undo.against(self.graph_runtimes.graph());
        let mut kept = plan.kept.len();
        let (pages, edits): (Vec<_>, Vec<_>) =
            plan.edits.into_iter().partition(|edit| removes(edit).is_some());
        self.graph_runtimes.active_canvas_mut().ingest_graph(|graph| {
            let author = mere::model::author::Author::user();
            for edit in &edits {
                let applied = Graph::edit_of(edit, &author)
                    .and_then(|edit| SessionGraph::apply(graph, edit));
                kept += usize::from(applied.is_err());
            }
            !edits.is_empty()
        });
        // A page goes to the recycle bin, as when the person deletes it.
        let selected = self.graph_runtimes.active_canvas().selected_members();
        for page in pages.iter().filter_map(removes) {
            self.graph_runtimes.active_canvas_mut().select_member(page);
            effects.extend(self.delete_focused_node());
            kept += usize::from(self.graph_runtimes.graph().get_node_by_id(page).is_some());
        }
        if !pages.is_empty() {
            let canvas = self.graph_runtimes.active_canvas_mut();
            canvas.clear_selection();
            for member in selected {
                canvas.toggle_select_member(member);
            }
        }
        kept
    }
}
