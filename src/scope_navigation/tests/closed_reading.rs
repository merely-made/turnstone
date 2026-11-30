// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn reopen_closed_reading_returns_to_its_tab_and_passage() {
    let (mut app, a, b, c) = fixture();
    let pane = app.active_pane.unwrap();
    let target = ReadTarget { pane, member: b };
    let anchor = tabard::ReadingAnchor {
        source: "https://scope.test/b".into(),
        revision: 1,
        text: 4,
        offset: 7,
        exact: "winter birds".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: 480.0,
    };
    app.reading.anchors.insert(target, anchor.clone());
    let wb = app.workbench_for_pane_mut(pane).unwrap();
    wb.open_in_slot_of(b, a);
    wb.open_in_slot_of(c, b);
    let before = wb.open_members();
    app.close_reading_view(target);
    app.close_reading_view(ReadTarget { pane, member: c });
    app.update(Action::ReopenClosedReading);
    let effects = app.update(Action::ReopenClosedReading);
    assert_eq!(app.active_pane, Some(pane));
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), before);
    assert_eq!(app.scope_place().focus, Some(b));
    assert!(effects.contains(&Effect::RestoreReadingAnchor { target, anchor }));
    assert!(app.update(Action::ReopenClosedReading).is_empty());
}

#[test]
fn detached_document_and_graph_titles_follow_their_own_content() {
    use crate::panes::{FrisketLayout, PaneNode};
    let (mut app, a, b, _) = fixture();
    let graph = app.graph_runtimes.active_graph();
    let mut manifest = pandect::GraphSessionManifest::new(app.session_id, graph);
    manifest.display_name = Some("Field notes".into());
    app.sessions.insert(manifest);
    for (id, content) in [(701, PaneContent::Orrery), (702, PaneContent::Tile(b))] {
        app.lenses.push(Some(FrisketLayout {
            root: PaneNode::Leaf {
                pane_id: PaneId(id),
                content,
                graph_id: graph,
            },
            ..Default::default()
        }));
    }
    let lens = app.lenses.len();
    let document = app.graph_runtimes.graph().get_node_by_id(b).unwrap().0;
    let label = app.graph_runtimes.graph().node_display_label(document);
    assert_eq!(
        app.native_window_title(lens),
        format!("{label} · Lens {lens} | Turnstone")
    );
    let map = app.native_window_title(lens - 1);
    assert!(map.starts_with("Field notes · Lens "));
    let pane = app.active_pane.unwrap();
    app.read_visit_in_pane(pane, a);
    assert_eq!(app.native_window_title(lens - 1), map);
}
