// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn deposit_failure_at_each_real_write_reopens_preserves_and_retries() {
    let baseline = tempfile::tempdir().unwrap();
    let mut baseline_store = FjallStore::open(baseline.path()).unwrap();
    capture_source_document(&mut baseline_store, &document("previous")).unwrap();
    let mut counted = FaultStore::new(baseline_store, None, false);
    let expected = capture_source_document_in(&mut counted, &document("candidate")).unwrap();
    let write_count = counted.writes.load(Ordering::SeqCst);
    assert!(
        write_count >= 5,
        "raw/annotation blobs, manifests and acquisition association"
    );
    drop(counted);

    for (fail_at, after_write) in
        (1..=write_count).flat_map(|write| [(write, false), (write, true)])
    {
        let root = tempfile::tempdir().unwrap();
        let mut seed = FjallStore::open(root.path()).unwrap();
        let previous = capture_source_document(&mut seed, &document("previous")).unwrap();
        let mut failing = FaultStore::new(seed, Some(fail_at), after_write);
        let error = capture_source_document_in(&mut failing, &document("candidate")).unwrap_err();
        assert!(
            error.contains("injected deposit write"),
            "write {fail_at}: {error}"
        );
        drop(failing);

        let mut reopened = FjallStore::open(root.path()).unwrap();
        verify_source_document(&mut reopened, &previous).unwrap();
        let retried = capture_source_document(&mut reopened, &document("candidate")).unwrap();
        assert_eq!(retried, expected, "retry identity after write {fail_at}");
        assert_eq!(
            capture_source_document(&mut reopened, &document("candidate")).unwrap(),
            expected
        );
        verify_source_document(&mut reopened, &previous).unwrap();
        drop(reopened);

        let mut fresh = FjallStore::open(root.path()).unwrap();
        verify_source_document(&mut fresh, &retried).unwrap();
        verify_source_document(&mut fresh, &previous).unwrap();
        let annotations = pollster::block_on(eidetic::typed::list_typed::<
            gather::FleeceAnnotationRecord,
        >(&mut fresh))
        .unwrap();
        assert_eq!(
            annotations.len(),
            2,
            "retry does not invent an artifact after write {fail_at}"
        );
    }
}

#[test]
fn local_integrity_rejects_wrong_bytes_and_substituted_manifest_identity() {
    for annotation in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let mut store = FjallStore::open(root.path()).unwrap();
        let saved = capture_source_document(&mut store, &document("original")).unwrap();
        let target = id(if annotation {
            &saved.annotation_manifest
        } else {
            &saved.raw_manifest
        });
        let key = format!("blob:{}", target.0.to_hex());
        pollster::block_on(store.put(&key, b"wrong bytes under the correct address")).unwrap();
        assert!(
            verify_source_document(&mut store, &saved)
                .unwrap_err()
                .contains("payload integrity")
        );
        drop(store);
        let mut reopened = FjallStore::open(root.path()).unwrap();
        assert!(
            verify_source_document(&mut reopened, &saved).is_err(),
            "reopening cannot conceal corrupt bytes"
        );
    }

    for annotation in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let mut store = FjallStore::open(root.path()).unwrap();
        let saved = capture_source_document(&mut store, &document("original")).unwrap();
        let replacement = capture_source_document(&mut store, &document("replacement")).unwrap();
        let (requested, substitute) = if annotation {
            (
                id(&saved.annotation_manifest),
                id(&replacement.annotation_manifest),
            )
        } else {
            (id(&saved.raw_manifest), id(&replacement.raw_manifest))
        };
        let substitute_bytes = pollster::block_on(store.get(&substitute.store_key()))
            .unwrap()
            .unwrap();
        pollster::block_on(store.put(&requested.store_key(), &substitute_bytes)).unwrap();
        assert!(
            verify_source_document(&mut store, &saved)
                .unwrap_err()
                .contains("manifest identity mismatch")
        );
    }
}

#[test]
fn local_admission_rejects_inconsistent_pair_missing_raw_and_provenance() {
    let root = tempfile::tempdir().unwrap();
    let mut store = FjallStore::open(root.path()).unwrap();
    let saved = capture_source_document(&mut store, &document("original")).unwrap();
    let other = capture_source_document(&mut store, &document("other")).unwrap();
    let mismatched = StoredSourceDocument {
        raw_manifest: other.raw_manifest,
        ..saved.clone()
    };
    assert!(
        verify_source_document(&mut store, &mismatched)
            .unwrap_err()
            .contains("provenance disagree")
    );

    let raw_id = id(&saved.raw_manifest);
    let mut manifest = pollster::block_on(eidetic::manifest::load_manifest(&mut store, raw_id))
        .unwrap()
        .unwrap();
    manifest.provenance.origin = eidetic::ProvenanceOrigin::Derived;
    pollster::block_on(eidetic::manifest::save_manifest(&mut store, &manifest)).unwrap();
    assert!(
        verify_source_document(&mut store, &saved)
            .unwrap_err()
            .contains("provenance disagree")
    );
    pollster::block_on(store.delete(&raw_id.store_key())).unwrap();
    assert!(
        verify_source_document(&mut store, &saved)
            .unwrap_err()
            .contains("is missing")
    );
}

#[test]
fn identical_raw_bytes_from_distinct_acquisitions_preserve_both_annotations() {
    let root = tempfile::tempdir().unwrap();
    let mut store = FjallStore::open(root.path()).unwrap();
    let first_document = document("identical");
    let first = capture_source_document(&mut store, &first_document).unwrap();
    let second_document = crate::content::FetchedDocument {
        effective_url: Some("https://other-origin.test/same-bytes".into()),
        acquired_at_ms: first_document.acquired_at_ms + 1,
        ..first_document
    };
    let second = capture_source_document(&mut store, &second_document).unwrap();
    assert_eq!(first.raw_manifest, second.raw_manifest);
    assert_ne!(first.annotation_manifest, second.annotation_manifest);
    verify_source_document(&mut store, &first).unwrap();
    verify_source_document(&mut store, &second).unwrap();
    drop(store);
    let mut reopened = FjallStore::open(root.path()).unwrap();
    verify_source_document(&mut reopened, &first).unwrap();
    verify_source_document(&mut reopened, &second).unwrap();
}

#[test]
fn rehashed_annotation_cannot_bypass_fleece_fact_validation() {
    for changed_fact in ["canonical text", "raw link", "target"] {
        let root = tempfile::tempdir().unwrap();
        let mut store = FjallStore::open(root.path()).unwrap();
        let saved = capture_source_document(&mut store, &document("original")).unwrap();
        let annotation_id = id(&saved.annotation_manifest);
        let manifest =
            pollster::block_on(eidetic::manifest::load_manifest(&mut store, annotation_id))
                .unwrap()
                .unwrap();
        let mut record =
            pollster::block_on(gather::load_fleece_annotation(&mut store, annotation_id))
                .unwrap()
                .unwrap();
        match changed_fact {
            "canonical text" => record
                .extraction
                .canonical_text_record
                .canonical_text
                .push_str(" fabricated"),
            "raw link" => {
                record
                    .extraction
                    .capture
                    .evidence
                    .as_mut()
                    .unwrap()
                    .raw_manifest = Some(eidetic::ManifestId::of_blob(b"unrelated raw"))
            },
            "target" => record.target.capture_hash = eidetic::Hash::of(b"unrelated target"),
            _ => unreachable!(),
        }
        // Save through the lower typed layer: payload hash and schema are valid,
        // but the higher Fleece facts no longer agree. Admission must reject it.
        let changed_id = pollster::block_on(eidetic::save_typed(
            &mut store,
            &record,
            Vec::new(),
            manifest.privacy,
            manifest.provenance,
            manifest.trust,
            manifest.created_at,
        ))
        .unwrap();
        let changed = StoredSourceDocument {
            annotation_manifest: changed_id.to_string(),
            ..saved.clone()
        };
        assert!(
            verify_source_document(&mut store, &changed)
                .unwrap_err()
                .contains("annotation validation"),
            "{changed_fact}"
        );
        verify_source_document(&mut store, &saved).unwrap();
    }
}
