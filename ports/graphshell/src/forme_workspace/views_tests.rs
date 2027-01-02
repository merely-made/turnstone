use super::*;

fn graph() -> (Graph, [Uuid; 3]) {
    let mut graph = Graph::new();
    let ids = [1, 2, 3].map(Uuid::from_u128);
    for member in ids {
        kernel::graph::apply::add_node(
            &mut graph,
            Some(member),
            "https://example.test/shared".into(),
            Default::default(),
        );
    }
    (graph, ids)
}

#[test]
fn zoom_records_load_old_profiles_and_keep_a_clamped_request() {
    use platen::workspace::WorkspacePreferences;
    let id = Uuid::from_u128(11);
    let member = Uuid::from_u128(22);
    let mut json = serde_json::to_value(GraphshellFormePreferences::default()).unwrap();
    assert!(json.get("page_zooms").is_none());
    let mut prefs: GraphshellFormePreferences = serde_json::from_value(json.take()).unwrap();
    assert!(prefs.page_zooms.is_empty());
    prefs.page_zooms.insert(member, (member, 1200));
    prefs.validate(id, &[member]).unwrap();
    assert!(prefs.validate(id, &[]).is_err());
    prefs.page_zooms.insert(member, (member, 0));
    assert!(prefs.validate(id, &[member]).is_err());
}

fn passage(y: f32) -> tabard::ReadingAnchor {
    tabard::ReadingAnchor {
        source: "https://example.test/shared".into(),
        revision: 1,
        text: 4,
        offset: 0,
        exact: "A retained passage".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: y,
    }
}

#[test]
fn duplicate_view_keeps_the_passage_both_directions_and_independent_state_on_reload() {
    let (graph, [first, source, last]) = graph();
    let owner = Uuid::from_u128(10);
    let copy = Uuid::from_u128(70);
    let mut workspace = FormeWorkspace::new(owner);
    for member in [first, source, last] {
        workspace.read(member, &graph).unwrap();
    }
    let scope = &mut workspace.preferences.scope_navigation;
    for focus in [first, source, last] {
        scope.visit(crate::scope_policy::ScopeVisit {
            place: crate::scope_policy::Place {
                graph: owner,
                level: crate::scope_policy::ScopeLevel::Document,
                focus: Some(focus),
                root: Some(first),
                contexts: None,
            },
            anchor: None,
            camera: None,
        });
    }
    assert!(scope.step(false));
    let mut trail = workspace.preferences.reading_trail.clone();
    assert_eq!(trail.step(false), Some(source));
    workspace.open_view(source, &graph).unwrap();
    workspace.preferences.reading_trail = trail;
    workspace
        .preferences
        .reading_anchors
        .insert(source, passage(135.));
    workspace.preferences.page_zooms.insert(source, (source, 150));
    let mut appearance = workspace.preferences.reading_preferences.get(&source);
    appearance.step_text(true);
    workspace
        .preferences
        .reading_preferences
        .set(source, appearance);
    let mut session = GraphshellFormeSession::new(workspace);
    let changed = session
        .personal_edit(|workspace| {
            workspace.duplicate_view_as(source, copy, &graph)?;
            assert_eq!(
                workspace.layout().open_members(),
                [first, source, copy, last]
            );
            assert_eq!(workspace.preferences.focused_reading, Some(copy));
            assert_eq!(workspace.preferences.reading_anchors[&copy], passage(135.));
            assert_eq!(
                workspace.preferences.reading_preferences.get(&copy),
                appearance
            );
            assert_eq!(workspace.preferences.page_zooms[&copy], (source, 150));
            workspace.preferences.page_zooms.insert(copy, (source, 75));
            let scope = &workspace.preferences.scope_navigation;
            assert_eq!(scope.current().unwrap().place.focus, Some(copy));
            assert_eq!(scope.current().unwrap().anchor, Some(passage(135.)));
            assert_eq!(scope.destination(false).unwrap().place.focus, Some(first));
            assert_eq!(scope.destination(true).unwrap().place.focus, Some(last));
            let trail = &workspace.preferences.reading_trail;
            assert_eq!(trail.current(), Some(&copy));
            assert_eq!(trail.current_anchor(), Some(&passage(135.)));
            assert!(trail.can_back() && trail.can_forward());
            workspace.read(source, &graph)?;
            assert_eq!(workspace.preferences.focused_reading, Some(copy));
            let mut bigger = appearance;
            bigger.step_text(true);
            workspace.preferences.reading_preferences.set(copy, bigger);
            workspace
                .preferences
                .reading_anchors
                .insert(copy, passage(240.));
            workspace
                .preferences
                .reading_trail
                .anchor_current(passage(240.));
            workspace.open_view(first, &graph)?;
            workspace.open(source, &graph)?;
            assert_eq!(workspace.preferences.focused_reading, Some(source));
            assert_eq!(
                workspace.preferences.reading_preferences.get(&source),
                appearance
            );
            assert_eq!(
                workspace.preferences.reading_anchors[&source],
                passage(135.)
            );
            assert_eq!(workspace.members().len(), 4);
            Ok(())
        })
        .unwrap();
    let prepared = session.prepare_save(changed, 1).unwrap();
    let bytes = prepared.bytes().unwrap();
    session.finish_save(prepared, Ok(())).unwrap();
    let restored = GraphshellFormeSession::from_bytes(Some(&bytes), owner, &graph).unwrap();
    let mut cold = restored.view().clone();
    let original = cold.preferences.reading_trail.clone();
    cold.open_view(copy, &graph).unwrap();
    assert_eq!(cold.preferences.focused_reading, Some(copy));
    assert_eq!(cold.document_for_view(copy), source);
    assert_eq!(cold.preferences.page_zooms[&source], (source, 150));
    assert_eq!(cold.preferences.page_zooms[&copy], (source, 75));
    assert_eq!(cold.preferences.reading_anchors[&copy], passage(240.));
    assert_ne!(cold.preferences.reading_preferences.get(&copy), appearance);
    let trail = &mut cold.preferences.reading_trail;
    assert_eq!(trail.step(true), Some(last));
    assert_eq!(trail.step(false), Some(copy));
    assert_eq!(trail.current_anchor(), Some(&passage(240.)));
    assert_eq!(trail.step(false), Some(first));
    assert_eq!(cold.preferences.reading_trails[&source], original);
    assert!(original.can_forward() && original.can_back());
    assert!(graph.get_node_by_id(copy).is_none());
}
