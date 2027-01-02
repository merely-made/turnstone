use std::collections::BTreeMap;

use eidetic::pack::{BodyValue, Entail, LensBody, PACK2_FORMAT, PackHeader, PackKind, TypedBody};
use oxrdf::{Graph, Triple};

use super::*;
use crate::swatch_pane::validation::KeptSchema;

const ARTICLE: &str = "<script type='application/ld+json' id='headline'>{\"@id\":\"urn:article\",\"urn:headline\":\"Study\"}</script>";
const SCHEMA: &str = "<script type='application/ld+json' id='schema'>{\"@id\":\"urn:headline\",\"http://www.w3.org/2000/01/rdf-schema#subPropertyOf\":{\"@id\":\"urn:title\"}}</script>";
/// The same as `SCHEMA`, as attributes.
const MARKED_SCHEMA: &str = "<p id='marked' about='urn:headline' rel='http://www.w3.org/2000/01/rdf-schema#subPropertyOf' resource='urn:title'>A headline is a title.</p>";
const CREATOR: &str = "<script type='application/ld+json' id='unrelated'>{\"@id\":\"urn:article\",\"urn:creator\":{\"@id\":\"urn:author\"}}</script>";
const RDF_SCHEMA: &str =
    "<urn:headline> <http://www.w3.org/2000/01/rdf-schema#subPropertyOf> <urn:title> .";
const SHAPE_IRI: &str = "urn:test:kept-rdfs#shape";

fn pack(path: &Path, rdfs: bool) {
    let input = r#"
        @prefix sh: <http://www.w3.org/ns/shacl#> .
        <urn:node-shape> a sh:NodeShape ;
            sh:targetSubjectsOf <urn:title> ;
            sh:property <urn:creator-shape> .
        <urn:creator-shape> sh:path <urn:creator> ; sh:minCount 1 .
    "#;
    let graph: Graph = mere::parse_turtle(input, None)
        .unwrap()
        .quads(View::Live)
        .map(Triple::from)
        .collect();
    let shapes = mere_shacl::canonical_shape_nquads(&graph).unwrap();
    let lens = LensBody {
        shapes: vec![SHAPE_IRI.into()],
        entail: Entail {
            rdfs,
            owl2_rl: false,
        },
        ..Default::default()
    };
    let pack = PackHeader {
        format: PACK2_FORMAT.into(),
        id: "urn:test:kept-rdfs".into(),
        version: "1.0.0".into(),
        kind: vec![PackKind::Lens, PackKind::Shapes],
        licence: "CC0-1.0".into(),
        provides: vec!["urn:test:kept-rdfs#".into()],
        body: BTreeMap::from([
            (PackKind::Lens, lens.to_value().unwrap()),
            (
                PackKind::Shapes,
                BodyValue::Map(BTreeMap::from([(
                    SHAPE_IRI.into(),
                    BodyValue::Text(shapes),
                )])),
            ),
        ]),
        credit: vec![],
        requires: vec![],
        contributes: vec![],
        scopes: vec![],
        parts: vec![],
    };
    std::fs::write(path, pack.to_canonical().unwrap()).unwrap();
}

fn pin(page: &KeptPage) -> KeptSchema {
    KeptSchema {
        source: page.source.clone(),
        capture: page.capture.clone(),
        stored: page.stored.clone(),
    }
}

fn validate(directory: &Path, page: &KeptPage, store: &FjallStore, shapes: Shapes) -> Report {
    let generation = Uuid::new_v4();
    page.request(directory, generation, shapes)
        .run(
            directory,
            generation,
            Some(&page.custody),
            Some(store),
            &Ok(StorageLimits::default()),
        )
        .result
        .unwrap()
}

fn effect(report: &Report) -> Vec<(u64, String, String)> {
    assert!(!report.conforms);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].finding.focus_node, "<urn:article>");
    assert_eq!(
        report.findings[0].finding.path.as_deref(),
        Some("urn:creator")
    );
    let result: Vec<_> = report.findings[0]
        .evidence
        .iter()
        .flat_map(|group| {
            group
                .detail
                .rows
                .iter()
                .map(move |row| (group.id, row.key.clone(), row.value.clone()))
        })
        .collect();
    assert!(
        result
            .iter()
            .any(|(_, key, value)| key == "Inferred" && value.contains("<urn:title>"))
    );
    assert!(
        result
            .iter()
            .any(|(_, key, value)| key == "Rule" && value.ends_with("#rdfs7"))
    );
    result
}

#[test]
fn rdfs_kept_findings_pin_schema_bytes_and_capture_blocks_offline() {
    let root = tempfile::tempdir().unwrap();
    let session_id = SessionId::new();
    let directory =
        super::super::super::memory_dir(&root.path().join(session_id.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let sealed = super::super::super::sealed_memory_dir(&directory);
    let mut store = FjallStore::open(&sealed).unwrap();
    let on = root.path().join("on.pack");
    let off = root.path().join("off.pack");
    let rdf = root.path().join("schema.ttl");
    pack(&on, true);
    pack(&off, false);
    std::fs::write(&rdf, RDF_SCHEMA).unwrap();
    let html = |scripts: &str| {
        format!("<!doctype html><title>Field notes</title><p>Notes from the survey.</p>{scripts}")
    };
    let keep = |store: &mut FjallStore, scripts: &str| {
        keep_page(session_id, store, &html(scripts), fixture_custody())
    };
    let page = keep(&mut store, ARTICLE);
    let schema_page = keep(&mut store, &format!("{SCHEMA}{CREATOR}"));
    let _unrelated = keep(&mut store, CREATOR);
    assert!(validate(&directory, &page, &store, Shapes::Pack(on.clone())).conforms);
    assert!(
        validate(&directory, &page, &store, Shapes::Pack(off.clone()))
            .projection
            .inference()
            .is_none()
    );
    let selected = validate(
        &directory,
        &page,
        &store,
        Shapes::PackWithSchema {
            path: on.clone(),
            files: vec![rdf.clone()],
            kept: vec![pin(&schema_page)],
        },
    );
    let evidence = effect(&selected);
    assert!(
        selected
            .schema_blocks
            .values()
            .any(|block| block.block.place.element_id.as_deref() == Some("schema"))
    );
    assert!(
        !evidence
            .iter()
            .any(|(_, _, value)| value.contains("<urn:author>"))
    );
    let by_file = validate(
        &directory,
        &page,
        &store,
        Shapes::PackWithSchema {
            path: on.clone(),
            files: vec![rdf.clone()],
            kept: vec![],
        },
    );
    let cited: BTreeSet<_> = effect(&by_file).iter().map(|row| row.0).collect();
    assert_eq!(by_file.schema_files.len(), 1);
    assert!(by_file.schema_files.is_subset(&cited) && by_file.schema_blocks.is_empty());
    let marked = keep(&mut store, MARKED_SCHEMA);
    let by_attributes = validate(
        &directory,
        &page,
        &store,
        Shapes::PackWithSchema {
            path: on.clone(),
            files: vec![],
            kept: vec![pin(&marked)],
        },
    );
    let ids: Vec<_> = effect(&by_attributes).iter().map(|row| row.0).collect();
    let (id, block) = by_attributes.schema_blocks.iter().next().unwrap();
    assert_eq!(by_attributes.schema_blocks.len(), 1);
    assert!(ids.contains(id) && by_attributes.schema_files.is_empty());
    assert_eq!(block.block.place.element_id.as_deref(), Some("marked"));
    assert!(block.block.name.starts_with("RDFa at DOM position "));
    // The number is one past those of the page's own parts.
    assert_eq!(*id, order(&html(ARTICLE), "headline") + 1);
    assert_eq!(by_attributes.blocks.len(), 1);

    let selected_id = selected.revisions.last().unwrap().id;
    let revision = selected.projection.revision().clone();
    let scope = selected.projection.inference().unwrap().1;

    let both = format!("{ARTICLE}{SCHEMA}");
    let self_schema = keep(&mut store, &both);
    let own = validate(&directory, &self_schema, &store, Shapes::Pack(on.clone()));
    let own_evidence = effect(&own);
    for id in ["headline", "schema"] {
        assert!(
            own_evidence
                .iter()
                .any(|(block, key, _)| *block == order(&html(&both), id) && key == "Premise")
        );
    }
    assert!(validate(&directory, &self_schema, &store, Shapes::Pack(off)).conforms);

    std::fs::write(&rdf, "<urn:wrong> <urn:p> <urn:o> .").unwrap();
    std::fs::remove_file(&on).unwrap();
    drop(store);
    let store = FjallStore::open(&sealed).unwrap();
    let reopened = validate(
        &directory,
        &page,
        &store,
        Shapes::SelectRevision(selected_id),
    );
    assert_eq!(reopened.projection.revision(), &revision);
    assert_eq!(
        reopened.execution.as_ref().unwrap().rules,
        Some(scope.rule_digest.to_hex())
    );
    assert_eq!(reopened.projection.revision().cursor, scope.cursor);
    assert!(
        reopened.projection.inference().is_none(),
        "viewing a run did not materialize rules"
    );
    assert_eq!(reopened.findings[0].proofs, selected.findings[0].proofs);
    let [chosen] = reopened.findings[0].proofs.as_slice() else {
        panic!("One original explanation")
    };
    // Inspect alternatives only in the original materialization, never on reopen.
    let (dataset, key) = selected.projection.inference().unwrap();
    let view = dataset.derived_view(&key).unwrap();
    let conclusion = view
        .quads()
        .find(|q| q.to_string() == chosen.inferred)
        .unwrap();
    let supports = view.supports(&conclusion);
    let [recorded] = supports.as_slice() else {
        panic!("One proof retained")
    };
    assert_eq!(chosen.method, recorded.method.to_string());
    assert_eq!(
        chosen.premises,
        recorded
            .premises
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    );
    let alternatives = view.routes(&conclusion, 8).unwrap();
    assert!(
        alternatives
            .supports
            .iter()
            .any(|other| other.premises != recorded.premises),
        "the second source also suffices to derive the title"
    );
    assert_eq!(effect(&reopened), evidence);
}

#[test]
fn rdfs_legacy_records_keep_asserted_only_even_when_their_lens_requests_rdfs() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("legacy-shape.pack");
    pack(&file, true);
    let (stored, new) = StoredShapes::read_pack(&file, vec![]).unwrap();
    assert!(new.rules.is_some());
    let mut old = serde_json::to_value(stored).unwrap();
    old.as_object_mut()
        .unwrap()
        .remove("interpretation")
        .unwrap();
    let old: StoredShapes = serde_json::from_value(old).unwrap();
    let asserted = old.check().unwrap();
    assert!(asserted.rules.is_none());
    assert_eq!(asserted.graph, new.graph);
}

#[test]
fn rdfs_schema_files_retain_document_blank_identity() {
    let root = tempfile::tempdir().unwrap();
    let first = root.path().join("first.ttl");
    let other = root.path().join("other.ttl");
    let input = "_:shared a <http://www.w3.org/2000/01/rdf-schema#Class> . <urn:type> <http://www.w3.org/2000/01/rdf-schema#subClassOf> _:shared .";
    std::fs::write(&first, input).unwrap();
    std::fs::write(&other, input).unwrap();
    let files = [&first, &other].map(|path| schema::Stored::from_file(path).unwrap());
    let custody = fixture_custody();
    let context = schema::ReadContext {
        directory: root.path(),
        generation: Uuid::new_v4(),
        custody: &custody,
        store: None,
        limits: &Ok(StorageLimits::default()),
    };
    let labels = |file: &schema::Stored| {
        let checked = file.check(&context).unwrap();
        let scope = mere::acquire::page_claims::KeptPageClaims::new(checked.name, &checked.claims)
            .dataset();
        let type_row = scope
            .quads(View::Live)
            .find(|quad| quad.predicate.as_str().ends_with("#type"))
            .unwrap();
        let class_row = scope
            .quads(View::Live)
            .find(|quad| quad.predicate.as_str().ends_with("#subClassOf"))
            .unwrap();
        assert_eq!(
            oxrdf::Term::from(type_row.subject.clone()),
            class_row.object
        );
        type_row.subject.clone()
    };
    assert_eq!(labels(&files[0]), labels(&files[0]));
    assert_ne!(labels(&files[0]), labels(&files[1]));
}

#[test]
fn implicit_rdfs_reopens_only_with_the_rule_digest_from_its_saved_selection() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use mere::profile::load::{Limits, reopen_local_selection};
    use mere::profile::pack::decode;
    use mere::profile::rdfs::{RDFS_PACK_01, RDFS_PACK_ID, RDFS_RULE_SET};

    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("implicit.pack");
    pack(&file, true);
    let bytes = std::fs::read(&file).unwrap();
    let limits = Limits::default();
    let (stored, current) = StoredShapes::read_pack(&file, vec![]).unwrap();
    let profile = mere_shacl::load_local_shape_pack(&bytes, &limits).unwrap();
    let mut earlier = profile.selection().clone();
    earlier
        .pins
        .iter_mut()
        .find(|p| p.pin.id == RDFS_PACK_ID)
        .unwrap()
        .pin = decode(RDFS_PACK_ID, RDFS_PACK_01, &limits).unwrap().pin;
    let expected = earlier.to_canonical().unwrap();
    let admitted = reopen_local_selection(&bytes, &expected, true, &limits).unwrap();
    let legacy = mere_shacl::RuleShapeProfile::try_from(admitted).unwrap();
    let digest = legacy
        .rules
        .iter()
        .find(|r| r.iri == RDFS_RULE_SET)
        .unwrap()
        .set
        .digest();
    assert_ne!(digest, current.rules.unwrap().digest());

    let mut value = serde_json::to_value(stored).unwrap();
    value["selection"] = STANDARD.encode(expected).into();
    value.as_object_mut().unwrap().remove("greatest");
    let mismatched: StoredShapes = serde_json::from_value(value.clone()).unwrap();
    assert!(mismatched.check().is_err());
    value["interpretation"]["digest"] = STANDARD.encode(digest.0.to_multihash_bytes()).into();
    let saved: StoredShapes = serde_json::from_value(value).unwrap();
    assert_eq!(saved.recursion(), mere_shacl::Recursion::Least);
    assert_eq!(saved.check().unwrap().rules.unwrap().digest(), digest);
}
