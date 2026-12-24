use serde_json::{Map, json};

use super::*;
use crate::content::FetchedDocument;

const CONTROLLER: &str = "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2";
/// 2026-12-24T12:00:00Z
const NOON: u64 = 1_798_113_600_000;
const YEAR: u64 = 365 * 24 * 60 * 60 * 1000;

fn signed() -> Map<String, Value> {
    serde_json::from_str(include_str!("tests/signed.json")).unwrap()
}

/// Every block in a script of its own.
fn page(blocks: &Map<String, Value>) -> FetchedDocument {
    let scripts: String = blocks
        .iter()
        .map(|(id, block)| {
            format!(r#"<script type="application/ld+json" id="{id}">{block}</script>"#)
        })
        .collect();
    let body = format!("<title>Kept</title>{scripts}");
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
    gather::extract_json_ld_blocks(&dom)
        .into_iter()
        .find(|block| block.element_id.as_deref() == Some(id))
        .unwrap()
        .document_order
}

fn controller(did: &str) -> Controller {
    let document = mere::identity::did_key_document(did).unwrap();
    Controller {
        expected: did.into(),
        json: document.to_string(),
    }
}

fn check_at(page: &FetchedDocument, id: &str, signer: &str, now: u64) -> Result<Report, String> {
    let contexts = ContextSet::bundled().cache();
    check(page, order(page, id), &controller(signer), &contexts, now)
}

fn refusal(result: Result<Report, String>) -> String {
    result.err().expect("the signature should be refused")
}

#[test]
fn published_signatures_are_checked_by_exact_dom_ordinal() {
    let mut blocks = signed();
    let mut unsigned = blocks["alumni"].clone();
    unsigned.as_object_mut().unwrap().remove("proof");
    blocks.insert("unsigned".into(), unsigned);
    let kept = page(&blocks);
    for (id, suite, issuer) in [
        (
            "alumni",
            Suite::EddsaRdfc2022,
            "https://vc.example/issuers/5678",
        ),
        (
            "employment",
            Suite::EddsaRdfc2022,
            "did:key:zDnaegE6RR3atJtHKwTRTWHsJ3kNHqFwv7n9YjTgmU7TyfU76",
        ),
        (
            "canonical-json",
            Suite::EddsaJcs2022,
            "https://vc.example/issuers/5678",
        ),
    ] {
        let report =
            check_at(&kept, id, CONTROLLER, NOON).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(report.controller, CONTROLLER);
        assert!(report.method.starts_with(&format!("{CONTROLLER}#")));
        assert_eq!(report.suite, suite);
        assert_eq!(report.issuer.as_deref(), Some(issuer));
        assert_eq!(report.notes, [""; 0]);
        assert_eq!(report.origin.as_deref(), Some("https://source.example"));
        let other = "did:key:z6MktwupdmLXVVqTzCw4i46r4uGyosGXRnR3XjN4Zq7oMMsw";
        assert!(refusal(check_at(&kept, id, other, NOON)).contains("no proof by"));

        blocks[id]["credentialSubject"]["id"] = json!("did:example:mallory");
        let tampered = refusal(check_at(&page(&blocks), id, CONTROLLER, NOON));
        assert!(tampered.contains("does not verify"), "{id}: {tampered}");
    }
    assert!(refusal(check_at(&kept, "unsigned", CONTROLLER, NOON)).contains("no proof"));
    let contexts = ContextSet::bundled().cache();
    let absent = check(&kept, u64::MAX, &controller(CONTROLLER), &contexts, NOON);
    assert!(refusal(absent).contains("absent"));
}

#[test]
fn the_chosen_controller_document_decides() {
    let kept = page(&signed());
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("controller.json");
    let mut document = mere::identity::did_key_document(CONTROLLER).unwrap();
    std::fs::write(&path, document.to_string()).unwrap();
    let chosen = choose_controller(&path, Some(CONTROLLER)).unwrap();
    let contexts = ContextSet::bundled().cache();
    let alumni = order(&kept, "alumni");
    assert!(check(&kept, alumni, &chosen, &contexts, NOON).is_ok());

    document["verificationMethod"][0]["controller"] = json!("did:example:substitute");
    std::fs::write(&path, document.to_string()).unwrap();
    let chosen = choose_controller(&path, Some(CONTROLLER)).unwrap();
    assert!(check(&kept, alumni, &chosen, &contexts, NOON).is_err());
}

#[test]
fn statements_need_their_contexts_and_canonical_json_does_not() {
    let kept = page(&signed());
    let none = ContextCache::new();
    let check = |id, contexts: &ContextCache| {
        check(
            &kept,
            order(&kept, id),
            &controller(CONTROLLER),
            contexts,
            NOON,
        )
    };
    assert!(refusal(check("alumni", &none)).contains("JSON-LD transformation failed"));
    let report = check("canonical-json", &none).unwrap();
    assert_eq!(report.issuer, None);

    let alias = "https://contexts.example/offline-credential-examples";
    let mut blocks = signed();
    blocks["alumni"]["@context"][1] = json!(alias);
    let aliased = page(&blocks);
    let ordinal = order(&aliased, "alumni");
    let check = |contexts: &ContextCache| {
        super::check(&aliased, ordinal, &controller(CONTROLLER), contexts, NOON)
    };
    assert!(check(&ContextSet::bundled().cache()).is_err());
    let files = tempfile::tempdir().unwrap();
    let local = files.path().join("contexts.json");
    let set = json!({(alias): include_str!("contexts/examples-v2.jsonld")});
    std::fs::write(&local, set.to_string()).unwrap();
    assert!(check(&ContextSet::local(&local).unwrap().cache()).is_ok());
}

/// Data Integrity 2.4.3: a signed document has no base address, whatever page it stands in.
#[test]
fn a_page_lends_its_address_to_no_signature() {
    let mut blocks = signed();
    blocks["alumni"]["issuer"] = json!("/issuers/5678");
    let mut relative = page(&blocks);
    let base = r#"<base href="https://vc.example/"><title>"#;
    relative.body = relative.body.replacen("<title>", base, 1);
    assert!(check_at(&relative, "alumni", CONTROLLER, NOON).is_err());
}

#[test]
fn the_reader_learns_what_a_signature_leaves_open() {
    let kept = page(&signed());
    let blocks = signed();
    let signer = |place: usize| {
        let method = blocks["chain"]["proof"][place]["verificationMethod"].as_str();
        method.unwrap().split_once('#').unwrap().0
    };
    let notes = |id, signer, now| check_at(&kept, id, signer, now).unwrap().notes;
    let earlier = |place| {
        let signer = signer(place);
        format!("Confirms an earlier signature by {signer}, which verified too.")
    };
    assert_eq!(
        notes("chain", signer(3), NOON),
        [earlier(0), earlier(1), earlier(2)]
    );
    assert_eq!(
        notes("chain", signer(0), NOON),
        ["3 other signatures on this block were not checked."]
    );
    assert_eq!(
        notes("employment", CONTROLLER, NOON + 4 * YEAR),
        ["The credential expired on 2029-12-03T00:00:00Z."]
    );
    assert_eq!(
        notes("employment", CONTROLLER, NOON - 8 * YEAR),
        ["The credential is not valid before 2019-12-03T00:00:00Z."]
    );

    let mut credential = blocks["alumni"].clone();
    credential["credentialStatus"] = json!({"type": "BitstringStatusListEntry"});
    assert_eq!(
        claims::credential(&credential, NOON),
        ["Whether the issuer has withdrawn the credential was not checked."]
    );
    credential["validUntil"] = json!("soon");
    let unread = claims::credential(&credential, NOON);
    assert!(unread[0].contains("/validUntil"), "{unread:?}");
    credential["type"] = json!("Note");
    assert!(claims::credential(&credential, NOON).is_empty());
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
