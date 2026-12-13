// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::place::version::{
    KeptVersionAction, KeptVersionResult, KeptVersionScope, review_destination,
};
use crate::place::worker::version_store::StoredVersion;
use crate::place::worker::version_transfer::Transfer;
use crate::place::worker::version_wire::{self, Delivery};
use knot_document::{
    DocumentCheckpointHooks, KnotCheckpointEffectPartV1, KnotCheckpointInterpretationV1,
    KnotDocumentCheckpointBaselineV1, KnotDocumentCheckpointSourceV1,
};
use std::collections::BTreeMap;

#[test]
fn kept_version_exchange_uses_current_signed_moot_and_holds_only_scoped_epochs() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("publisher");
    let settings = PlaceWorkerSettings::default();
    let now_ms = settings.authority_clock.now_ms();
    let publisher = Arc::new(RootIdentity::from_seed([0xc0; 32]));
    let removed = Arc::new(RootIdentity::from_seed([0xc1; 32]));
    let survivor = Arc::new(RootIdentity::from_seed([0xc2; 32]));
    let removed_root = removed.master_public_key().to_bytes();
    let survivor_root = survivor.master_public_key().to_bytes();
    let publisher_root = publisher.master_public_key().to_bytes();
    let place = found_place(&home, &shared(&publisher), "Kept copies", &settings).unwrap();
    let (mut host, _) = open_cached_place(&home, &place, &shared(&publisher), &settings).unwrap();
    let (mut removed_open, ordinary_prekey) = admit_reader(
        &mut host,
        &publisher,
        &removed,
        &scratch.path().join("removed"),
        &settings,
    );
    let (mut survivor_open, _) = admit_reader(
        &mut host,
        &publisher,
        &survivor,
        &scratch.path().join("survivor"),
        &settings,
    );
    let ordinary_group = host.group.session.to_bytes().unwrap();
    connect_authority(
        &mut host,
        &publisher,
        [
            (&mut removed_open, removed.as_ref()),
            (&mut survivor_open, survivor.as_ref()),
        ],
    );
    let bridge = crate::document_versions::recovery_tests::connected_bridge(&home);
    let file = home.join("private-field-notes.djot");
    std::fs::write(&file, b"accepted base").unwrap();
    let mut source = KnotDocumentCheckpointSourceV1 {
        address: url::Url::from_file_path(&file).unwrap().into(),
        format: knot_document::DocumentFormat::Djot,
        working: b"# Kept source\r\n".to_vec(),
        baseline: KnotDocumentCheckpointBaselineV1::Distinct(b"accepted base".to_vec()),
        draft_facets: None,
        saved_facets: None,
        draft_facets_dirty: false,
        effects: Default::default(),
    };
    let interpretation_part = |bytes: Vec<u8>| KnotCheckpointEffectPartV1 {
        schema: "text/plain".into(),
        bytes,
    };
    source.effects.computed = Some(Ok(KnotCheckpointInterpretationV1 {
        extractor: "knot-fixture".into(),
        version: "1".into(),
        settings: vec![],
        inputs: BTreeMap::from([(
            "input/0".into(),
            interpretation_part(source.working.clone()),
        )]),
        output: interpretation_part(b"retained result".to_vec()),
    }));
    bridge.keep(&file, source.clone(), "manual").unwrap();
    let deadline = std::time::Instant::now() + ANSWER;
    let selected = loop {
        assert!(
            std::time::Instant::now() < deadline,
            "{:?}",
            bridge.version_status(&file)
        );
        if let Some((id, _)) = bridge.versions(&file).unwrap().into_iter().next() {
            break id;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let destination = review_destination(place.moot, survivor_root);
    let (_, guard) = bridge.preview_group(&selected, &destination).unwrap();
    let (version, capture, archive) = bridge.group_copy(&selected, &destination, &guard).unwrap();
    let removed_destination = review_destination(place.moot, removed_root);
    assert!(
        bridge
            .group_copy(&selected, &removed_destination, &guard)
            .is_err()
    );
    let (_, removed_guard) = bridge
        .preview_group(&selected, &removed_destination)
        .unwrap();
    let reviewed_removed = bridge
        .group_copy(&selected, &removed_destination, &removed_guard)
        .unwrap();
    assert_eq!((reviewed_removed.0, reviewed_removed.1), (version, capture));
    let scope = KeptVersionScope {
        moot: place.moot,
        version,
        capture,
    };
    assert_ne!(scope.group_id(), place.moot.0);

    let publisher = Transfer {
        open: &host,
        identity: publisher.as_ref(),
        now_ms,
    };
    let removed = Transfer {
        open: &removed_open,
        identity: removed.as_ref(),
        now_ms,
    };
    let survivor = Transfer {
        open: &survivor_open,
        identity: survivor.as_ref(),
        now_ms,
    };
    let never = scratch.path().join("not-written");
    assert!(publisher.offer(scope, survivor_root, &never).is_err());
    assert!(
        !never.exists(),
        "ordinary membership is not a version grant"
    );
    for person in [publisher_root, removed_root, survivor_root] {
        let expected = publisher.snapshot(scope).unwrap().governance.revision;
        publisher
            .execute(KeptVersionAction::Grant {
                scope,
                person,
                expected,
                lifetime_ms: None,
            })
            .unwrap();
        await_authority(&host, [&removed_open, &survivor_open]);
    }
    assert!(
        publisher
            .offer(
                KeptVersionScope {
                    version: uuid::Uuid::new_v4(),
                    ..scope
                },
                survivor_root,
                &never
            )
            .is_err()
    );
    let ordinary = scratch.path().join("ordinary-prekey");
    std::fs::write(&ordinary, ordinary_prekey).unwrap();
    assert!(
        publisher
            .share(scope, removed_root, &archive, &ordinary, &never)
            .is_err()
    );

    // Seat the surviving reader first. Their replacement must process the
    // later reader's intervening Add as well as the Remove/Update controls.
    let (survivor_prekey, survivor_delivery) = exchange(
        &publisher,
        &survivor,
        scope,
        &archive,
        &scratch.path().join("first"),
    );
    let (_, _, historical) = survivor.receive(&survivor_delivery, None).unwrap();
    assert_eq!(
        historical.working.parts[&historical.working.entry].bytes,
        source.working
    );
    assert_eq!(
        historical.evidence["knot.run"].output.bytes,
        b"retained result"
    );
    let (removed_prekey, removed_delivery) = exchange(
        &publisher,
        &removed,
        scope,
        &reviewed_removed.2,
        &scratch.path().join("second"),
    );
    assert!(survivor.receive(&removed_delivery, None).is_err());
    assert!(
        publisher
            .share(scope, removed_root, &archive, &survivor_prekey, &never)
            .is_err()
    );
    let old_receipt = scratch.path().join("old-receipt");
    let (_, old_digest, _) = survivor
        .receive(&survivor_delivery, Some(&old_receipt))
        .unwrap();
    let (_, _, removed_copy) = removed.receive(&removed_delivery, None).unwrap();
    assert_eq!(removed_copy, historical);
    survivor.validate_open(scope, old_digest).unwrap();
    let held_before = |actor: &Transfer<'_>| {
        StoredVersion::load(&actor.open.directory, actor.identity, scope)
            .unwrap()
            .unwrap()
    };
    let removed_session = held_before(&removed).session().unwrap();
    let original = held_before(&publisher).ciphertext.unwrap();
    assert!(host.group.session.open(&original).is_err());

    bridge.release_version(&selected).unwrap();
    assert!(
        bridge
            .preview_group(&selected, &removed_destination)
            .is_err()
    );
    let offer = removed_prekey.with_extension("offer");
    assert!(
        publisher
            .review_offered_withdrawal(&offer, survivor_root)
            .is_err()
    );
    assert!(
        removed
            .review_offered_withdrawal(&offer, removed_root)
            .is_err()
    );
    let tampered = scratch.path().join("tampered-offer");
    let mut bytes = std::fs::read(&offer).unwrap();
    let last = bytes.last_mut().unwrap();
    *last ^= 1;
    std::fs::write(&tampered, bytes).unwrap();
    assert!(
        publisher
            .review_offered_withdrawal(&tampered, removed_root)
            .is_err()
    );
    let KeptVersionResult::WithdrawalReview {
        scope: reviewed,
        person: reviewed_person,
        expected,
    } = publisher
        .execute(KeptVersionAction::ReviewOfferedWithdrawal {
            offer,
            person: removed_root,
        })
        .unwrap()
    else {
        panic!("a locally issued offer locates the released version for withdrawal");
    };
    assert_eq!((reviewed, reviewed_person), (scope, removed_root));
    let replacement_dir = scratch.path().join("replacement");
    publisher
        .execute(KeptVersionAction::Revoke {
            scope,
            person: removed_root,
            expected,
            destination: replacement_dir.clone(),
        })
        .unwrap();
    let held = held_before(&publisher);
    assert_eq!(held.awaiting.len(), 1);
    assert_eq!(held.retired.len(), 1);
    assert_eq!(held.session().unwrap().open(&original).unwrap(), archive);
    assert_eq!(host.group.session.to_bytes().unwrap(), ordinary_group);
    assert!(
        publisher
            .snapshot(scope)
            .unwrap()
            .membership
            .members
            .iter()
            .any(|member| member.member == removed_root)
    );

    await_authority(&host, [&removed_open, &survivor_open]);
    assert!(survivor.validate_open(scope, old_digest).is_err());
    assert!(removed.receive(&removed_delivery, None).is_err());
    assert!(
        publisher
            .share(scope, removed_root, &archive, &removed_prekey, &never)
            .is_err()
    );
    assert!(publisher.acknowledge(&old_receipt).is_err());
    let mut replacement_files = std::fs::read_dir(replacement_dir).unwrap();
    let replacement_file = replacement_files.next().unwrap().unwrap().path();
    assert!(replacement_files.next().is_none());
    let (_, replacement) = version_wire::read::<Delivery>(&replacement_file).unwrap();
    assert_ne!(replacement.ciphertext.epoch, original.epoch);
    assert!(removed_session.open(&replacement.ciphertext).is_err());
    assert!(removed.receive(&replacement_file, None).is_err());
    let receipt = scratch.path().join("verified-replacement");
    let (_, digest, recovered) = survivor.receive(&replacement_file, Some(&receipt)).unwrap();
    assert_eq!(recovered, historical);
    survivor.validate_open(scope, digest).unwrap();
    publisher.acknowledge(&receipt).unwrap();
    let retired = held_before(&publisher);
    assert!(retired.retired.is_empty() && retired.awaiting.is_empty());
    assert!(retired.session().unwrap().open(&original).is_err());
    assert_eq!(retired.session().unwrap().epoch_count(), 1);
}

fn admit_reader(
    host: &mut OpenPlace,
    publisher: &RootIdentity,
    reader: &Arc<RootIdentity>,
    directory: &Path,
    settings: &PlaceWorkerSettings,
) -> (OpenPlace, Vec<u8>) {
    let now_ms = settings.authority_clock.now_ms();
    std::fs::create_dir_all(directory).unwrap();
    let prekey = prepare_group_identity(directory, reader.as_ref(), host.binding.moot.0).unwrap();
    admit_member(
        &host.moot,
        &host.binding,
        publisher,
        reader.master_public_key().to_bytes(),
        Reader,
        now_ms,
        None,
        false,
    )
    .unwrap();
    let (invitation, _) = author_invitation_with(
        &host.moot,
        &mut host.group,
        &host.directory,
        &host.binding,
        publisher,
        &prekey,
        now_ms + 60_000,
        Vec::new(),
        None,
    )
    .unwrap();
    admit_invitation(directory, &invitation, reader.as_ref(), settings).unwrap();
    let (open, _) = open_cached_place(directory, &host.binding, &shared(reader), settings).unwrap();
    (open, prekey)
}

fn connect_authority<'a>(
    publisher: &mut OpenPlace,
    identity: &RootIdentity,
    readers: impl IntoIterator<Item = (&'a mut OpenPlace, &'a RootIdentity)>,
) {
    let lanes =
        crate::place::lanes::join_live(publisher, &publisher.binding, identity, &[], None, None)
            .unwrap();
    let (tickets, _) = lanes.rendezvous();
    assert!(!tickets.is_empty());
    publisher.lanes = Some(lanes);
    for (reader, identity) in readers {
        let lanes =
            crate::place::lanes::join_live(reader, &reader.binding, identity, &tickets, None, None)
                .unwrap();
        reader.lanes = Some(lanes);
        await_authority(publisher, [reader as &OpenPlace]);
    }
}

fn await_authority<'a>(publisher: &OpenPlace, readers: impl IntoIterator<Item = &'a OpenPlace>) {
    // Wait for the ordinary live Gemot lane, with no fresh invitation, store
    // copy, or manual transfer of the grant or withdrawal.
    let expected = pollster::block_on(publisher.moot.snapshot()).unwrap();
    let deadline = std::time::Instant::now() + ANSWER;
    for reader in readers {
        loop {
            let lanes = reader.lanes.as_ref().unwrap().sync_snapshot();
            let snapshot = pollster::block_on(reader.moot.snapshot()).unwrap();
            if lanes
                .iter()
                .all(|lane| lane.sync_rounds > 0 && !lane.syncing)
                && snapshot.membership.auth_heads == expected.membership.auth_heads
                && snapshot.governance.revision == expected.governance.revision
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "signed authority has not arrived: {lanes:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

fn exchange(
    publisher: &Transfer<'_>,
    reader: &Transfer<'_>,
    scope: KeptVersionScope,
    archive: &[u8],
    prefix: &Path,
) -> (PathBuf, PathBuf) {
    let offer = prefix.with_extension("offer");
    let prekey = prefix.with_extension("prekey");
    let delivery = prefix.with_extension("delivery");
    publisher.offer(scope, reader.local(), &offer).unwrap();
    reader.prepare_reader(&offer, &prekey).unwrap();
    publisher
        .share(scope, reader.local(), archive, &prekey, &delivery)
        .unwrap();
    (prekey, delivery)
}
