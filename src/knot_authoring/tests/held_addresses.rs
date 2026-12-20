use super::*;

#[test]
fn a_place_held_address_names_its_holder_and_stays_a_knot_address() {
    let root = [0xab; 32];
    let address = place_held_address(&root, "notes/field.djot");
    assert_eq!(
        address,
        format!("knot://{}/notes/field.djot", "ab".repeat(32))
    );
    assert!(
        is_knot_address(&address),
        "the ordinary open route must still recognize it"
    );
    assert_eq!(
        parse_place_held_address(&address),
        Some((root, "notes/field.djot".to_string()))
    );
}

#[test]
fn a_member_with_no_vault_visits_but_holds_nothing() {
    let engine = KnotAuthoringEngine::visit_only(KnotVisits::default(), None);

    let local = "file:///C:/vault/field.djot";
    assert!(is_knot_address(local));
    let refusal = engine
        .spawn(&SessionSpawnRequest::new(local))
        .err()
        .expect("a local address has no vault to open it");
    assert!(
        matches!(&refusal, SessionError::SpawnFailed(reason)
                if reason.contains("no Knot vault is configured")),
        "a local address is refused by the missing vault, not the route: {refusal:?}"
    );

    let held = place_held_address(&[0x5b; 32], "field.djot");
    let visiting = engine
        .spawn(&SessionSpawnRequest::new(held.clone()))
        .err()
        .expect("no visit is open yet");
    assert!(
        matches!(&visiting, SessionError::SpawnFailed(reason)
                if reason.contains("no visit is open to the mere holding")),
        "a place-held address routes to the visiting path: {visiting:?}"
    );
    assert!(
        !format!("{visiting:?}").contains("no Knot vault is configured"),
        "visiting must not need a vault of one's own"
    );

    assert_eq!(engine.engine_id(), ENGINE_ID);
    assert!(matches!(
        engine.spawn(&SessionSpawnRequest::new("https://example.test/page")),
        Err(SessionError::Unsupported(_))
    ));
}

#[test]
fn a_visit_only_engine_offers_no_clip_target() {
    let engine = KnotAuthoringEngine::visit_only(KnotVisits::default(), Some("field.djot".into()));
    assert!(engine.clip_handle().is_none());
}

#[test]
fn only_a_personae_root_is_read_as_a_holder() {
    for address in [
        "knot://vault/field",
        "knot://abcd/field.djot",
        &format!("knot://{}/field.djot", "zz".repeat(32)),
        &format!("knot://{}", "ab".repeat(32)),
        &format!("knot://{}/", "ab".repeat(32)),
        "file:///C:/vault/field.djot",
    ] {
        assert_eq!(
            parse_place_held_address(address),
            None,
            "{address} must not be read as place-held"
        );
    }
}
