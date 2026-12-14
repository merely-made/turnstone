// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::resident_graph::KeptCopy;

const PAGE: &str = "https://old.example/notes";

fn held() -> (String, EngineDocument) {
    let copy = KeptCopy {
        address: PAGE.into(),
        title: Some("Old notes".into()),
        version: "ab12cd".into(),
        text: "kept words".into(),
        domain: "notes".into(),
    };
    let internal = crate::kept_copies::address(PAGE, "ab12cd", "notes").unwrap();
    let document = crate::kept_copies::document(&internal, crate::kept_copies::Shown::Copy(&copy));
    (internal, document)
}

fn body(document: &EngineDocument) -> String {
    serde_json::to_string(document).unwrap()
}

#[test]
fn only_a_host_built_document_at_the_kept_address_spawns_and_nothing_is_fetched() {
    let (address, document) = held();
    let request = SessionSpawnRequest::new(&address).with_viewport(700, 500);
    assert!(
        KeptCopySessionEngine.spawn(&request).is_err(),
        "no text from the host, no session"
    );
    let request = request.with_body(body(&document));
    let mut session = KeptCopySessionEngine.spawn(&request).unwrap();
    let retained = session
        .as_any()
        .downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
        .expect("the same retained session used for document rendering");
    assert_eq!(retained.document_mut().document(), &document);
    // The page's own address cannot be opened by this engine.
    let live = SessionSpawnRequest::new(PAGE).with_body(body(&document));
    assert!(KeptCopySessionEngine.spawn(&live).is_err());
}

#[test]
fn a_forged_identity_or_another_copys_document_is_refused() {
    let (address, mut document) = held();
    document.provenance.canonical_uri = Some(PAGE.into());
    let request = SessionSpawnRequest::new(&address).with_body(body(&document));
    assert!(KeptCopySessionEngine.spawn(&request).is_err());
    let (_, mut other) = held();
    other.address = crate::kept_copies::address(PAGE, "ff00", "notes").unwrap();
    let request = SessionSpawnRequest::new(&address).with_body(body(&other));
    assert!(KeptCopySessionEngine.spawn(&request).is_err());
}

#[test]
fn a_restored_copy_that_could_not_be_read_spawns_the_lines_that_say_why() {
    let (address, _) = held();
    let unread = crate::resident_graph::Unread::Missing { partial: false };
    let document =
        crate::kept_copies::document(&address, crate::kept_copies::Shown::Unread(&unread));
    let request = SessionSpawnRequest::new(&address).with_body(body(&document));
    assert!(KeptCopySessionEngine.spawn(&request).is_ok());
}
