// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::path::PathBuf;

use super::*;
use crate::content::FetchedDocument;

const CONTROLLER: &str = "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2";

fn document(body: String) -> FetchedDocument {
    FetchedDocument {
        bytes: body.as_bytes().to_vec(),
        body,
        effective_url: Some("https://source.example/kept.html".into()),
        content_type: Some("text/html".into()),
        http_response: None,
        acquired_at_ms: 1,
    }
}

fn order(document: &FetchedDocument, id: &str) -> u64 {
    let dom = genet_static_dom::StaticDocument::parse(&document.body);
    extract_json_ld_blocks(&dom, &JsonLdScriptSelection::All)
        .unwrap()
        .into_iter()
        .find(|block| block.element_id.as_deref() == Some(id))
        .unwrap()
        .document_order
}

#[test]
#[ignore = "requires the adoption fixtures at TURNSTONE_SIGNATURE_FIXTURES"]
fn published_signatures_are_checked_by_exact_dom_ordinal() {
    let path = PathBuf::from(std::env::var_os("TURNSTONE_SIGNATURE_FIXTURES").unwrap());
    let page = document(std::fs::read_to_string(path.join("kept.html")).unwrap());
    let tampered = document(std::fs::read_to_string(path.join("tampered.html")).unwrap());
    let controller = choose_controller(&path.join("controller.json"), Some(CONTROLLER)).unwrap();
    let wrong = choose_controller(&path.join("wrong-controller.json"), Some(CONTROLLER)).unwrap();
    let different = choose_controller(&path.join("did-web.json"), None).unwrap();
    let contexts = ContextSet::bundled().cache();
    for (id, issuer) in [
        ("appendix-b1", "https://vc.example/issuers/5678"),
        (
            "appendix-b2",
            "did:key:zDnaegE6RR3atJtHKwTRTWHsJ3kNHqFwv7n9YjTgmU7TyfU76",
        ),
    ] {
        let ordinal = order(&page, id);
        let report = check(&page, ordinal, &controller, &contexts)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(report.controller, CONTROLLER);
        assert!(report.method.starts_with(&format!("{CONTROLLER}#")));
        assert_eq!(report.issuer.as_deref(), Some(issuer));
        assert_eq!(report.origin.as_deref(), Some("https://source.example"));
        assert!(check(&page, ordinal, &wrong, &contexts).is_err());
        assert!(check(&page, ordinal, &different, &contexts).is_err());
        assert!(
            check(&page, ordinal, &controller, &ContextCache::new())
                .err()
                .unwrap()
                .contains("JSON-LD transformation failed")
        );
    }
    assert!(
        check(
            &page,
            order(&page, "unsigned-neighbor"),
            &controller,
            &contexts
        )
        .err()
        .unwrap()
        .contains("DataIntegrityProof")
    );
    assert!(
        check(
            &tampered,
            order(&tampered, "appendix-b1"),
            &controller,
            &contexts
        )
        .err()
        .unwrap()
        .contains("signature does not verify")
    );
    assert!(check(&page, u64::MAX, &controller, &contexts).is_err());

    // An alternate context URL with the same context bytes leaves the
    // authenticated RDF unchanged and exercises a genuinely local input.
    let alias = "https://contexts.example/offline-credential-examples";
    let aliased = document(page.body.replacen(
        "https://www.w3.org/ns/credentials/examples/v2",
        alias,
        1,
    ));
    let ordinal = order(&aliased, "appendix-b1");
    assert!(check(&aliased, ordinal, &controller, &contexts).is_err());
    let files = tempfile::tempdir().unwrap();
    let local = files.path().join("contexts.json");
    std::fs::write(
        &local,
        serde_json::to_vec(&serde_json::json!({
            (alias): include_str!("contexts/examples-v2.jsonld"),
        }))
        .unwrap(),
    )
    .unwrap();
    let local = ContextSet::local(&local).unwrap().cache();
    assert!(check(&aliased, ordinal, &controller, &local).is_ok());

    // Use the HTML base to resolve the signed issuer, while keeping the
    // controller preference scoped to the actual kept response origin.
    let relative = document(
        page.body
            .replacen("<title>", r#"<base href="https://vc.example/"><title>"#, 1)
            .replacen("https://vc.example/issuers/5678", "/issuers/5678", 1),
    );
    let report = check(
        &relative,
        order(&relative, "appendix-b1"),
        &controller,
        &contexts,
    )
    .unwrap();
    assert_eq!(
        report.issuer.as_deref(),
        Some("https://vc.example/issuers/5678")
    );
    assert_eq!(report.origin.as_deref(), Some("https://source.example"));
}

#[test]
fn offline_context_revision_reopens_after_a_local_set_changes() {
    use crate::panes::{GraphId, SessionId};
    use crate::saved_sources::Key;

    let profile = tempfile::tempdir().unwrap();
    let local = profile.path().join("local.json");
    let target = Target {
        source: KeptSource {
            key: Key {
                session: SessionId::new(),
                graph: GraphId::from_uuid(Uuid::new_v4()),
                node: Uuid::new_v4(),
                annotation_manifest: "fixture-manifest".into(),
            },
            request: Uuid::new_v4(),
            capture_hash: "fixture-hash".into(),
        },
        order: 17,
    };
    let context = "https://example.test/private-context";
    let write = |value| {
        let data = serde_json::json!({(context): value});
        std::fs::write(&local, serde_json::to_vec(&data).unwrap()).unwrap();
    };
    write("{\"@context\":{\"name\":\"https://example.test/name\"}}");
    let first = ContextSet::local(&local).unwrap();
    let revision = first.cache().revision().to_hex();
    let custody = fixture_custody(b"first profile");
    let vault = Vault::open(profile.path(), &custody, 1024 * 1024).unwrap();
    vault.retain_contexts(&revision, &first).unwrap();
    let controller = Controller {
        expected: CONTROLLER.into(),
        json: " { \"id\" : \"fixture\" } ".into(),
    };
    vault
        .retain_selected(
            &target,
            &SelectedInputs {
                controller: controller.clone(),
                context_revision: revision.clone(),
            },
        )
        .unwrap();
    assert!(
        vault
            .remembered("https://source.example")
            .unwrap()
            .is_none()
    );
    drop(vault);
    write("{\"@context\":{\"name\":\"https://example.test/new-name\"}}");
    let current = ContextSet::local(&local).unwrap().cache();
    assert_ne!(revision, current.revision().to_hex());
    std::fs::remove_file(local).unwrap();
    let vault = Vault::open(profile.path(), &custody, 1024 * 1024).unwrap();
    let reopened = vault.selected(&target).unwrap().unwrap();
    assert_eq!(reopened.controller.json, controller.json);
    assert_eq!(reopened.context_revision, revision);
    assert_eq!(
        vault.contexts(&revision).unwrap().cache().revision(),
        first.cache().revision()
    );
    let another = Target {
        order: 18,
        ..target.clone()
    };
    assert!(vault.selected(&another).unwrap().is_none());
    drop(vault);
    let unrelated = fixture_custody(b"other profile");
    let other_vault = Vault::open(profile.path(), &unrelated, 1024 * 1024).unwrap();
    assert!(other_vault.selected(&target).is_err());
}

#[test]
fn controllers_reopen_only_under_the_chosen_origin_and_profile() {
    let first = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let origin = source_origin(&Url::parse("https://source.example:443/a").unwrap()).unwrap();
    assert_eq!(
        source_origin(&Url::parse("https://source.example/b").unwrap()).as_deref(),
        Some(origin.as_str())
    );
    let custody = fixture_custody(b"first profile");
    let first = Vault::open(first.path(), &custody, 1024).unwrap();
    let other = Vault::open(other.path(), &custody, 1024).unwrap();
    let controller = Controller {
        expected: CONTROLLER.into(),
        json: "{}".into(),
    };
    assert!(first.remembered(&origin).unwrap().is_none());
    first.remember(&origin, &controller).unwrap();
    assert_eq!(
        first.remembered(&origin).unwrap().unwrap().expected,
        CONTROLLER
    );
    assert!(other.remembered(&origin).unwrap().is_none());
    assert!(
        first
            .remembered("https://source.example:8443")
            .unwrap()
            .is_none()
    );
    assert!(source_origin(&Url::parse("data:text/html,example").unwrap()).is_none());
}

fn fixture_custody(secret: &[u8]) -> SourceCustody {
    use std::sync::Arc;
    SourceCustody {
        sealer: Arc::new(sporran::WalletEpochSealer::from_epoch(
            pandect::PersonaId(Uuid::from_u128(17)),
            sporran::KeyEpochId(Uuid::from_u128(19)),
            secret,
        )),
        epoch: Arc::new(|| Some(1)),
    }
}
