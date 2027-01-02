use super::*;
use mere_shacl::Recursion::{Greatest, Least};

#[test]
fn saved_shacl_mode_and_shex_selection_are_revision_local() {
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::new();
    let directory =
        crate::trail_memory::memory_dir(&root.path().join(session.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut store = FjallStore::open(crate::trail_memory::sealed_memory_dir(&directory)).unwrap();
    let page = keep_page(session, &mut store, HTML, fixture_custody());
    let generation = Uuid::new_v4();
    let run = |shapes| {
        page.request(&directory, generation, shapes)
            .run(
                &directory,
                generation,
                Some(&page.custody),
                Some(&store),
                &Ok(StorageLimits::default()),
            )
            .result
    };
    let path = root.path().join("cycle.ttl");
    std::fs::write(&path, format!(
        "@prefix sh: <http://www.w3.org/ns/shacl#> . <urn:S> a sh:NodeShape ; sh:targetNode <{ACCEPTED}> ; sh:node <urn:S> ."
    )).unwrap();
    let mode = |report: &Report| match &report.projection {
        Projection::Shacl(v) => v.report().recursion,
        Projection::Saved { .. } => {
            if report.execution.as_ref().unwrap().greatest {
                Greatest
            } else {
                Least
            }
        },
        _ => panic!("expected SHACL"),
    };
    let least = run(Shapes::File(path)).unwrap();
    assert_eq!(mode(&least), Least);
    assert!(!least.conforms);
    let id = least.revisions.last().unwrap().id;
    let greatest = run(Shapes::Recursion(Greatest)).unwrap();
    assert_eq!(mode(&greatest), Greatest);
    assert!(greatest.conforms);
    assert_eq!(mode(&run(Shapes::Reopen).unwrap()), Greatest);
    assert_eq!(least.projection.revision(), greatest.projection.revision());

    let map = root.path().join("records.map");
    for (extension, schema_text) in [
        ("shex", format!("<urn:Record> {{ <{PATH}> <http://www.w3.org/2001/XMLSchema#integer> }}")),
        ("shexj", serde_json::json!({
            "type": "Schema", "shapes": [
              { "id":"urn:Record", "type":"ShapeDecl", "shapeExpr": {
                "type":"Shape", "expression":{"type":"TripleConstraint", "predicate":PATH,
                "valueExpr":{"type":"NodeConstraint","datatype":"http://www.w3.org/2001/XMLSchema#integer"}}
              }}
            ]
        }).to_string()),
    ] {
        let schema = root.path().join(format!("records.{extension}"));
        std::fs::write(&schema, schema_text).unwrap();
        std::fs::write(&map, format!("<{INVALID}>@<urn:Record>")).unwrap();
        let checked = run(Shapes::ShEx { schema: schema.clone(), map: map.clone() }).unwrap();
        assert!(!checked.conforms);
        assert_eq!(checked.findings.len(), 1);
        assert!(checked.findings[0].evidence.iter().any(|e| e.id == order(HTML, "finding")));
        assert!(run(Shapes::Recursion(Least)).is_err());
        std::fs::write(schema, "changed").unwrap();
        std::fs::write(&map, "also changed").unwrap();
        let reopened = run(Shapes::Reopen).unwrap();
        assert_eq!(checked.projection.revision(), reopened.projection.revision());
        assert_eq!(&reopened.projection.pin().revision_identity(), reopened.projection.revision());
        assert!(reopened.projection.inference().is_none());
        assert!(!reopened.conforms);
        assert!(matches!(reopened.projection, Projection::Saved { .. }));
        assert_eq!(reopened.execution,checked.execution);
        assert!(reopened.execution.as_ref().unwrap().checked.is_some());
    }
    let past = run(Shapes::SelectRevision(id)).unwrap();
    assert_eq!(mode(&past), Least);
    assert!(!past.conforms);
    assert!(run(Shapes::Recursion(Greatest)).is_err());
    assert!(
        run(Shapes::FollowLive)
            .unwrap()
            .execution
            .unwrap()
            .checked
            .is_some()
    );
}
