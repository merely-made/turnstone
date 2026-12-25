use super::*;
use crate::trail_memory::shared_source::arrival_id;

fn arrive(app: &mut App, request: &CaptureRequest, stored: &StoredSourceDocument) -> bool {
    let effects = app.apply_update(Update::SourceCaptureRevalidated {
        capture_generation: app.source_capture_generation,
        request: request.clone(),
        stored: stored.clone(),
    });
    let saves = |effect: &Effect| matches!(effect, Effect::SaveSession);
    effects.iter().any(saves)
}

#[test]
fn a_source_from_another_device_is_saved_here_too_and_stays_so() {
    let root = tempfile::tempdir().unwrap();
    let (mut app, node) = fixture(root.path());
    let stored = StoredSourceDocument {
        raw_manifest: "blake3:raw".into(),
        annotation_manifest: "sealed-v1:blake3:annotation".into(),
    };
    let mut request = begin(&mut app, node);
    let unfinished = request.id;
    request.id = arrival_id(request.session, node, &stored.annotation_manifest);
    let (session, graph) = (request.session, request.graph);
    assert!(!arrive(&mut app, &request, &stored), "no page names it yet");
    assert_eq!(
        app.source_captures[&request.id].phase,
        CapturePhase::Recoverable
    );

    app.graph_runtimes
        .edit_facets(|facets| {
            source_capture::append_reference(facets, node, stored.annotation_manifest.clone())
                .unwrap();
        })
        .unwrap();
    assert!(arrive(&mut app, &request, &stored));
    assert!(!arrive(&mut app, &request, &stored), "it is attached once");
    assert_eq!(app.source_captures[&request.id].phase, CapturePhase::Saved);
    assert_eq!(
        references(&app, node),
        vec![stored.annotation_manifest.clone()]
    );
    let shared = browsing::shared_part(app.graph_runtimes.get(graph).unwrap().canvas.graph());
    let ledger = periplus::FacetId::new("capture.source-requests/v1");
    assert!(shared.unwrap().facets().get(&node, &ledger).is_none());

    app.source_captures.remove(&unfinished);
    app.persist_session_graph().unwrap();
    drop(app);
    let mut reopened = app_at(root.path());
    reopened
        .sessions
        .load_from_disk(session::sessions_root(root.path()))
        .unwrap();
    reopened.adopt_session(session);
    assert!(!arrive(&mut reopened, &request, &stored));
    assert_eq!(
        reopened.source_captures[&request.id].phase,
        CapturePhase::Saved
    );
}
