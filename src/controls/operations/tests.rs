use super::*;
#[test]
fn distinct_operations_same_typed_role() {
    assert_eq!(SOURCE.readings.len(), 4);
    assert_eq!(
        INVENTORY.catalog.declarations().count(),
        SOURCE.readings.len() + SOURCE.commands.len() + SOURCE.notebook.len()
    );
    let a = definition("knot:clip-to-notebook").unwrap();
    let b = definition("knot:choose-clip-destination").unwrap();
    assert_ne!(a.operation, b.operation);
    assert_eq!(a.signature, b.signature);
    assert_ne!(a.meaning, b.meaning);
    assert!(definition("Clip to notebook").is_none());
    assert!(definition("nav:back").is_some());
    assert!(accepts_offer("node:delete", EffectClass::DomainTruth, true));
    assert!(!accepts_offer(
        "node:delete",
        EffectClass::DomainTruth,
        false
    ));
    assert!(!accepts_offer(
        "page:zoom-in",
        EffectClass::ExternalEffect,
        false
    ));
}

#[test]
fn a_notebook_placement_cannot_cross_hosts_as_a_different_operation() {
    let id = "knot:open";
    let native = Inventory::load(false);
    let web = Inventory::load(true);
    assert_eq!(native.legacy[id].id, "turnstone:knot.choose-file");
    assert_eq!(web.legacy[id].id, "turnstone:knot.show-notebook");
    let other = if cfg!(target_arch = "wasm32") {
        native
    } else {
        web
    };
    let saved = other
        .catalog
        .save(&other.legacy[id], ProviderRule::Follow, true)
        .unwrap();
    let mut lib = Library::default();
    lib.compass.forward.hold = id.into();
    lib.operations.insert(id.into(), saved);
    lib.restore_operations();
    assert!(lib.check_operation(id).is_err());
    let mut p = Program {
        name: "Open".into(),
        ..Default::default()
    };
    p.append(Op::Command(id.into()));
    let root = p.id.clone();
    let local = Library {
        version: 1,
        workflows: vec![p],
        ..Default::default()
    };
    let text = workflows::Package::export(&local, &root).unwrap();
    assert!(workflows::Package::review(&text).is_ok());
    let mut old = text.parse::<toml::Table>().unwrap();
    old.remove("contracts");
    assert!(workflows::Package::review(&toml::to_string(&old).unwrap()).is_err());
}

#[test]
fn workflow_copy_checks_the_saved_meaning_and_scrubs_local_choices() {
    use workflows::Package as Copy;
    let mut p = Program {
        name: "Navigate".into(),
        ..Default::default()
    };
    let id = "nav:back";
    p.append(Op::Command(id.into()));
    let root = p.id.clone();
    let mut lib = Library {
        version: 1,
        workflows: vec![p],
        ..Default::default()
    };
    lib.restore_operations();
    lib.operations.get_mut(id).unwrap().provider = ProviderRule::Pin("turnstone".into());
    let text = Copy::export(&lib, &root).unwrap();
    assert!(!text.contains("explanation") && !text.contains("Pin"));
    let mut dest = Library::default();
    Copy::review(&text).unwrap().copy(&mut dest).unwrap();
    assert_eq!(dest.operations[id].provider, ProviderRule::Follow);
    assert!(Copy::review(&text.replace("turnstone.status/v1", "turnstone.other/v1")).is_err());
    lib.operations.get_mut(id).unwrap().meaning_id[0] ^= 1;
    assert!(Copy::export(&lib, &root).is_err());
}

#[test]
fn restore_preserves_provider_choices_and_refuses_substitution() {
    let id = "page:zoom-in";
    let mut lib = Library::default();
    lib.compass.back.hold = "nav:back".into();
    lib.queries.push(query::Query {
        id: key(),
        pins: vec![id.into(), "unmapped".into()],
        ..Default::default()
    });
    lib.restore_operations();
    assert!(lib.check_operation(id).is_ok());
    assert!(lib.operations.contains_key("nav:back"));
    assert!(!lib.operations.contains_key("unmapped"));
    lib.operations.get_mut(id).unwrap().provider = ProviderRule::Pin("removed".into());
    let mut restored: Library = serde_json::from_slice(&serde_json::to_vec(&lib).unwrap()).unwrap();
    restored.restore_operations();
    assert!(restored.check_operation(id).is_err());
    assert!(restored.operations[id].explanation.is_some());
    assert!(
        restored
            .explain_unavailable(id)
            .unwrap()
            .contains("Increase page zoom")
    );
    let review = restored.review_operation(id, ProviderRule::Follow).unwrap();
    assert_eq!(review.uses.len(), 1);
    restored.revision += 1;
    assert!(restored.accept_review(review).is_err());
    let review = restored.review_operation(id, ProviderRule::Follow).unwrap();
    restored.accept_review(review).unwrap();
    assert!(restored.check_operation(id).is_ok());
    restored.operations.get_mut(id).unwrap().operation =
        definition("page:zoom-out").unwrap().operation.clone();
    restored.restore_operations();
    assert!(restored.check_operation(id).is_err());
    assert!(restored.operations[id].explanation.is_none());
}
