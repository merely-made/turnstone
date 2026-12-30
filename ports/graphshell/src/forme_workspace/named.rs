use super::{FormeWorkspace, GraphshellFormeSession, GraphshellSaveKind};
use crate::scope_policy::ScopeLevel;
use platen::{Workbench, workspace::WorkspacePreferences};
use serde_json::Value;

pub fn save_catalog(
    session: &GraphshellFormeSession,
    key: &str,
    catalog: Value,
) -> GraphshellSaveKind {
    session.preferences_update(false, |prefs| {
        prefs.named_layouts.insert(key.to_owned(), catalog.clone());
    })
}

pub fn restore(
    workspace: &mut FormeWorkspace,
    key: &str,
    frame: Value,
    reading_active: bool,
    reading: &Workbench,
    preferred: Option<uuid::Uuid>,
) -> Result<(), String> {
    for view in reading.open_members() {
        if workspace.tile_for_member(view).is_none()
            || workspace.document_for_view(view) != reading.document_for_view(view)
        {
            return Err(format!(
                "Reading view {view} no longer belongs to this workspace"
            ));
        }
    }
    let active = || reading.slot_views().map(|slot| slot.members[slot.active]);
    let focused = preferred
        .filter(|current| active().any(|id| id == *current))
        .or_else(|| active().next());
    workspace.keep_layout(reading);
    let prefs = &mut workspace.preferences;
    prefs.workspaces.insert(key.to_owned(), frame);
    prefs.set_focused_reading(focused);
    if prefs.reading_trail.current().copied() != focused {
        prefs.reading_trail = Default::default();
        if let Some(view) = focused {
            prefs.reading_trail.visit(view);
            if let Some(anchor) = prefs.reading_anchors.get(&view) {
                prefs.reading_trail.anchor_current(anchor.clone());
            }
        }
    }
    for view in reading.open_members() {
        if Some(view) != focused {
            prefs.reading_trails.entry(view).or_insert_with(|| {
                let mut trail = tabard::ReadingTrail::default();
                trail.visit(view);
                if let Some(anchor) = prefs.reading_anchors.get(&view) {
                    trail.anchor_current(anchor.clone());
                }
                trail
            });
        }
    }
    if let Some(mut visit) = prefs.scope_navigation.current().cloned() {
        if let Some(view) = focused.filter(|_| reading_active) {
            visit.place = visit.place.reading(visit.place.graph, view);
            visit.anchor = prefs.reading_anchors.get(&view).cloned();
        } else if visit.place.level == ScopeLevel::Document {
            visit.place = visit.place.project(ScopeLevel::Graph, None, None);
            visit.anchor = None;
        }
        prefs.scope_navigation.capture(visit);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scope_policy::{Place, ScopeVisit};
    use kernel::graph::{Graph, apply};
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn only_a_confirmed_catalog_update_replaces_its_workspace_entry() {
        let owner = Uuid::new_v4();
        let mut workspace = FormeWorkspace::new(owner);
        let saved = &mut workspace.preferences.named_layouts;
        saved.insert("one".into(), json!("old"));
        saved.insert("two".into(), json!("separate"));
        let mut session = GraphshellFormeSession::new(workspace);
        let change = save_catalog(&session, "one", json!("updated"));
        let failed = session.prepare_save(change.clone(), 1).unwrap();
        assert!(session.finish_save(failed, Err("quota".into())).is_err());
        assert_eq!(session.committed().preferences.named_layouts["one"], "old");

        let retry = session.prepare_save(change, 2).unwrap();
        let bytes = retry.bytes().unwrap();
        session.finish_save(retry, Ok(())).unwrap();
        let cold = GraphshellFormeSession::from_bytes(Some(&bytes), owner, &Graph::new()).unwrap();
        let saved = &cold.committed().preferences.named_layouts;
        assert_eq!(saved["one"], "updated");
        assert_eq!(saved["two"], "separate");
    }

    #[test]
    fn both_levels_reopen_together_with_the_same_duplicate_and_local_history() {
        let owner = Uuid::new_v4();
        let mut graph = Graph::new();
        let mut workspace = FormeWorkspace::new(owner);
        let [a, b] = [1, 2].map(Uuid::from_u128);
        for id in [a, b] {
            apply::add_node(
                &mut graph,
                Some(id),
                format!("mere://{id}"),
                Default::default(),
            );
            workspace.read(id, &graph).unwrap();
        }
        let duplicate = workspace.duplicate_view(b, &graph).unwrap();
        let tile_id = workspace.tile_for_member(duplicate).unwrap();
        let reading = workspace.layout();
        let mut current = reading.clone();
        current.close_tile(duplicate);
        workspace.keep_layout(&current);
        workspace.open_view(a, &graph).unwrap();
        let prefs = &mut workspace.preferences;
        prefs.workspaces.insert("one".into(), json!("current"));
        prefs.named_layouts.insert("one".into(), json!("catalog"));
        prefs.scope_navigation.visit(ScopeVisit {
            place: Place {
                level: ScopeLevel::Document,
                graph: owner,
                root: None,
                focus: Some(a),
                contexts: None,
            },
            camera: None,
            anchor: None,
        });
        let local = prefs.reading_trails[&duplicate].clone();
        let mut session = GraphshellFormeSession::new(workspace);
        let apply =
            |w: &mut FormeWorkspace| restore(w, "one", json!("saved"), true, &reading, None);
        let kind = session.personal_edit(apply).unwrap();
        let failed = session.prepare_save(kind, 1).unwrap();
        assert!(session.finish_save(failed, Err("quota".into())).is_err());
        session.discard().unwrap();
        assert_eq!(session.view().preferences.workspaces["one"], "current");
        assert!(!session.view().members().contains(&duplicate));

        let kind = session.personal_edit(apply).unwrap();
        let save = session.prepare_save(kind, 2).unwrap();
        let bytes = save.bytes().unwrap();
        session.finish_save(save, Ok(())).unwrap();
        let cold = GraphshellFormeSession::from_bytes(Some(&bytes), owner, &graph).unwrap();
        let opened = cold.committed();
        let prefs = &opened.preferences;
        assert_eq!(opened.tile_for_member(duplicate), Some(tile_id));
        assert_eq!(opened.document_for_view(duplicate), b);
        assert_eq!(opened.geometry, reading.geometry());
        assert_eq!(prefs.workspaces["one"], "saved");
        assert_eq!(prefs.named_layouts["one"], "catalog");
        assert_eq!(prefs.focused_reading, Some(duplicate));
        assert_eq!(
            prefs.scope_navigation.current().unwrap().place.focus,
            Some(duplicate)
        );
        assert_eq!(prefs.reading_trail, local);
    }

    #[test]
    fn preferred_stack_and_local_trails_round_trip_without_seeding_a_peer() {
        let owner = Uuid::new_v4();
        let mut graph = Graph::new();
        let mut workspace = FormeWorkspace::new(owner);
        let [a, b, c, x] = [1, 2, 3, 4].map(Uuid::from_u128);
        for id in [x, b, c, a] {
            apply::add_node(
                &mut graph,
                Some(id),
                format!("mere://{id}"),
                Default::default(),
            );
            workspace.read(id, &graph).unwrap();
        }
        let mut pair = Workbench::new();
        pair.open_split(&[b, c]);
        let mut single = Workbench::new();
        single.open_tile(a);
        let prefs = &mut workspace.preferences;
        prefs.reading_trails.remove(&c);
        let mut local = tabard::ReadingTrail::default();
        local.visit(x);
        local.visit(b);
        prefs.reading_trails.insert(b, local.clone());
        let original = prefs.reading_trail.clone();
        restore(&mut workspace, "one", json!("pair"), true, &pair, Some(b)).unwrap();
        assert_eq!(workspace.preferences.reading_trail, local);
        assert_eq!(workspace.preferences.reading_trails[&c].current(), Some(&c));
        assert!(!workspace.preferences.reading_trails[&c].can_back());
        restore(
            &mut workspace,
            "one",
            json!("single"),
            true,
            &single,
            Some(a),
        )
        .unwrap();
        assert_eq!(workspace.preferences.reading_trail, original);
        restore(&mut workspace, "one", json!("pair"), true, &pair, Some(c)).unwrap();
        assert_eq!(workspace.preferences.focused_reading, Some(c));
        assert_eq!(workspace.preferences.reading_trails[&b], local);
    }

    #[test]
    fn stale_or_rebound_views_cannot_replace_a_personal_frame() {
        let owner = Uuid::new_v4();
        let mut workspace = FormeWorkspace::new(owner);
        let mut graph = Graph::new();
        let member = Uuid::new_v4();
        apply::add_node(
            &mut graph,
            Some(member),
            "mere://one".into(),
            Default::default(),
        );
        workspace.read(member, &graph).unwrap();
        workspace
            .preferences
            .workspaces
            .insert("one".into(), json!("current"));
        let mut session = GraphshellFormeSession::new(workspace);
        for view in [Uuid::new_v4(), member] {
            let mut layout = Workbench::new();
            assert!(layout.open_view_in_slot_of(view, Uuid::new_v4(), None));
            let result =
                session.personal_edit(|w| restore(w, "one", json!("other"), true, &layout, None));
            assert!(result.is_err());
            assert!(session.pending_personal().is_none());
            assert_eq!(session.view().preferences.workspaces["one"], "current");
        }
    }
}
