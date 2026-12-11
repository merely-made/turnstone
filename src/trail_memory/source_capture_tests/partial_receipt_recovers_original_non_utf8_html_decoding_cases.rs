// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn raw_response_cannot_replace_existing_typed_annotation_at_identical_bytes() {
    let root = tempfile::tempdir().unwrap();
    let mut store = FjallStore::open(root.path()).unwrap();
    let previous = capture_source_document(&mut store, &document("existing-annotation")).unwrap();
    let before = manifest_bytes(&mut store, &previous.annotation_manifest);
    let annotation_id = id(&previous.annotation_manifest);
    let json_bytes = pollster::block_on(store.get(&format!("blob:{}", annotation_id.0.to_hex())))
        .unwrap()
        .unwrap();
    let response = html_bytes(json_bytes, "annotation-json-served-as-html");
    let error = capture_source_document(&mut store, &response).unwrap_err();
    assert!(
        error.contains("incompatible existing manifest role"),
        "{error}"
    );
    assert_eq!(
        manifest_bytes(&mut store, &previous.annotation_manifest),
        before
    );
    verify_source_document(&mut store, &previous).unwrap();
    drop(store);
    let mut reopened = FjallStore::open(root.path()).unwrap();
    assert_eq!(
        manifest_bytes(&mut reopened, &previous.annotation_manifest),
        before
    );
    verify_source_document(&mut reopened, &previous).unwrap();
}

#[test]
fn annotation_deposit_cannot_replace_an_existing_captured_raw_payload() {
    let original_document = document("planned-annotation");
    let plan_root = tempfile::tempdir().unwrap();
    let mut plan = FjallStore::open(plan_root.path()).unwrap();
    let planned = capture_source_document(&mut plan, &original_document).unwrap();
    let planned_id = id(&planned.annotation_manifest);
    let planned_bytes = pollster::block_on(plan.get(&format!("blob:{}", planned_id.0.to_hex())))
        .unwrap()
        .unwrap();
    drop(plan);

    let root = tempfile::tempdir().unwrap();
    let mut store = FjallStore::open(root.path()).unwrap();
    let previous = capture_source_document(
        &mut store,
        &html_bytes(planned_bytes, "existing-json-response"),
    )
    .unwrap();
    assert_eq!(previous.raw_manifest, planned.annotation_manifest);
    let before = manifest_bytes(&mut store, &previous.raw_manifest);
    let error = capture_source_document(&mut store, &original_document).unwrap_err();
    assert!(
        error.contains("incompatible existing manifest role"),
        "{error}"
    );
    assert_eq!(manifest_bytes(&mut store, &previous.raw_manifest), before);
    assert!(
        pollster::block_on(store.get(&id(&planned.raw_manifest).store_key()))
            .unwrap()
            .is_none(),
        "all roles must be checked before the new raw manifest is deposited"
    );
    verify_source_document(&mut store, &previous).unwrap();
    drop(store);
    let mut reopened = FjallStore::open(root.path()).unwrap();
    verify_source_document(&mut reopened, &previous).unwrap();
}

#[test]
fn schema_role_collision_refuses_in_fresh_and_existing_stores_without_replacement() {
    let schema_fixture = tempfile::tempdir().unwrap();
    let mut fixture = FjallStore::open(schema_fixture.path()).unwrap();
    pollster::block_on(gather::bootstrap_fleece_annotation_schema(&mut fixture)).unwrap();
    let schema_id = gather::FLEECE_ANNOTATION_SCHEMA_REF.0;
    let schema_before = manifest_bytes(&mut fixture, &schema_id.to_string());
    let schema_bytes = pollster::block_on(fixture.get(&format!("blob:{}", schema_id.0.to_hex())))
        .unwrap()
        .unwrap();
    let response = html_bytes(schema_bytes, "schema-json-served-as-html");
    let error = capture_source_document(&mut fixture, &response).unwrap_err();
    assert!(error.contains("incompatible typed roles"), "{error}");
    assert_eq!(
        manifest_bytes(&mut fixture, &schema_id.to_string()),
        schema_before
    );
    let schema = pollster::block_on(eidetic::load_typed::<eidetic::SchemaDefinition>(
        &mut fixture,
        &mut eidetic::NoFetcher,
        schema_id,
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        schema.schema_id,
        gather::eidetic_bridge::FLEECE_ANNOTATION_SCHEMA_ID
    );

    let fresh_root = tempfile::tempdir().unwrap();
    let mut fresh = FjallStore::open(fresh_root.path()).unwrap();
    assert!(
        capture_source_document(&mut fresh, &response)
            .unwrap_err()
            .contains("incompatible typed roles")
    );
    assert!(
        pollster::block_on(fresh.list("manifest:"))
            .unwrap()
            .is_empty()
    );
    assert!(pollster::block_on(fresh.list("blob:")).unwrap().is_empty());
}

#[test]
fn incompatible_existing_schema_role_is_preserved_and_refused_before_deposit() {
    let fixture_root = tempfile::tempdir().unwrap();
    let mut fixture = FjallStore::open(fixture_root.path()).unwrap();
    pollster::block_on(gather::bootstrap_fleece_annotation_schema(&mut fixture)).unwrap();
    let schema_id = gather::FLEECE_ANNOTATION_SCHEMA_REF.0;
    let schema_bytes = pollster::block_on(fixture.get(&format!("blob:{}", schema_id.0.to_hex())))
        .unwrap()
        .unwrap();
    let valid_manifest =
        pollster::block_on(eidetic::manifest::load_manifest(&mut fixture, schema_id))
            .unwrap()
            .unwrap();
    let root = tempfile::tempdir().unwrap();
    let mut store = FjallStore::open(root.path()).unwrap();
    let opaque_id = pollster::block_on(eidetic::save_typed(
        &mut store,
        &eidetic::models::OpaqueBlob(schema_bytes),
        Vec::new(),
        eidetic::PrivacyClass::LocalOnly,
        valid_manifest.provenance,
        valid_manifest.trust,
        valid_manifest.created_at,
    ))
    .unwrap();
    assert_eq!(opaque_id, schema_id);
    let before = manifest_bytes(&mut store, &opaque_id.to_string());
    let error = capture_source_document(&mut store, &document("ordinary-candidate")).unwrap_err();
    assert!(
        error.contains("incompatible existing manifest role"),
        "{error}"
    );
    assert_eq!(manifest_bytes(&mut store, &opaque_id.to_string()), before);
    pollster::block_on(eidetic::load_typed::<eidetic::models::OpaqueBlob>(
        &mut store,
        &mut eidetic::NoFetcher,
        opaque_id,
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        pollster::block_on(store.list("manifest:")).unwrap().len(),
        1
    );
}

#[test]
fn compatible_reuse_preserves_exact_manifest_metadata_and_refuses_corruption() {
    let root = tempfile::tempdir().unwrap();
    let mut store = FjallStore::open(root.path()).unwrap();
    let first_document = document("same-response");
    let first = capture_source_document(&mut store, &first_document).unwrap();
    let raw_before = manifest_bytes(&mut store, &first.raw_manifest);
    let annotation_before = manifest_bytes(&mut store, &first.annotation_manifest);
    assert_eq!(
        capture_source_document(&mut store, &first_document).unwrap(),
        first
    );
    assert_eq!(manifest_bytes(&mut store, &first.raw_manifest), raw_before);
    assert_eq!(
        manifest_bytes(&mut store, &first.annotation_manifest),
        annotation_before
    );
    let second_document = crate::content::FetchedDocument {
        effective_url: Some("https://another.test/identical-response".into()),
        acquired_at_ms: first_document.acquired_at_ms + 1,
        ..first_document.clone()
    };
    let second = capture_source_document(&mut store, &second_document).unwrap();
    assert_eq!(first.raw_manifest, second.raw_manifest);
    assert_eq!(manifest_bytes(&mut store, &first.raw_manifest), raw_before);
    verify_source_document(&mut store, &first).unwrap();
    verify_source_document(&mut store, &second).unwrap();
    let raw_id = id(&first.raw_manifest);
    pollster::block_on(store.put(
        &format!("blob:{}", raw_id.0.to_hex()),
        b"damaged retained payload",
    ))
    .unwrap();
    let error = capture_source_document(&mut store, &first_document).unwrap_err();
    assert!(
        error.contains("preflight: payload integrity mismatch"),
        "{error}"
    );
    assert_eq!(manifest_bytes(&mut store, &first.raw_manifest), raw_before);
}
