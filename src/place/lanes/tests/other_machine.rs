//! The transport and signing key change. The holder and its invitation don't.
use super::super::{holder_dial, join_live, present};
use super::*;
use mere_resident::test_custody::PairedApps;

#[test]
fn a_visitor_stops_talking_to_a_removed_holder_even_before_the_holder_hears() {
    let pair = PairedApps::new(49);
    let (first, second) = pair.connect(
        crate::identity::CUSTODY_APP,
        crate::identity::app_declaration(),
    );
    let first = Arc::new(RootIdentity::Custody(first));
    let second = Arc::new(RootIdentity::Custody(second));
    let guest = Arc::new(InMemoryProvider::from_seed([0xb4; 32]));
    let founder = found_and_invite_with::with_host(
        "second-holder",
        second,
        &guest,
        crate::place::PlaceInviteAccess::Writer,
        settings(),
        None,
    );
    crate::place::worker::admit_invitation(&founder.guest, &founder.invite, &guest, &settings())
        .unwrap();
    let bytes = crate::place::rendezvous::load_projection_grant(&founder.guest).unwrap();
    let (open, _) = open_cached_place(
        &founder.guest,
        &founder.binding,
        &shared(&guest),
        &settings(),
    )
    .unwrap();
    let lanes = join_live(
        &open,
        &founder.binding,
        &guest,
        std::slice::from_ref(&founder.ticket),
        None,
        None,
    )
    .unwrap();
    let dial = |nonce| {
        holder_dial(&lanes, &founder.ticket, &bytes, &guest, nonce)
            .unwrap()
            .for_holder(founder.invite.inviter)
            .open()
    };
    let (carrier, _) = dial([1; 32]).unwrap();
    let mut retained = RetainedEndpointSession::over(Box::new(carrier), viewing_profile()).unwrap();
    let session = retained.mount(0).unwrap();
    // A second resolve can use resources already on this machine. Require
    // a new round trip both before and after the holder leaves the list.
    retained.resnapshot(&session).unwrap();
    assert!(!retained.resolve_all(&session).unwrap().is_empty());
    pair.remove_joiner();
    present(&open.moot, &shared(&first)).unwrap();
    assert!(retained.resnapshot(&session).is_err());
    assert_eq!(
        retained.client().mounted(&session).unwrap().status,
        chirograph::SessionStatus::Revoked
    );
    assert!(retained.resolve_all(&session).is_err());
    assert!(matches!(dial([2; 32]), Err(e) if e.contains("listed place machines")));
    drop(retained);
    drop(lanes);
    drop(open);
    release(&founder.worker);
    let _ = std::fs::remove_dir_all(&founder.root);
}

#[test]
fn a_second_listed_machine_uses_the_same_invitation_and_loses_the_live_visit_on_removal() {
    let pair = PairedApps::new(48);
    let (first, second) = pair.connect(
        crate::identity::CUSTODY_APP,
        crate::identity::app_declaration(),
    );
    let first = Arc::new(RootIdentity::Custody(first));
    let second = Arc::new(RootIdentity::Custody(second));
    let founder = found_and_invite_with(
        "second-visit",
        0xb3,
        &first,
        crate::place::PlaceInviteAccess::Writer,
        settings(),
        Some(600_000),
    );
    crate::place::worker::admit_invitation(&founder.guest, &founder.invite, &first, &settings())
        .unwrap();
    use crate::place::{rendezvous, worker};
    rendezvous::save_admitted_rendezvous(&founder.guest, &founder.invite).unwrap();
    let bytes = rendezvous::load_projection_grant(&founder.guest).unwrap();
    let (mut existing, _) = open_cached_place(
        &founder.guest,
        &founder.binding,
        &shared(&first),
        &settings(),
    )
    .unwrap();
    let home = founder.root.join("other");
    std::fs::create_dir_all(&home).unwrap();
    let key = prepare_group_identity(&home, &second, founder.binding.moot.0).unwrap();
    let now = settings().authority_clock.now_ms();
    let forwarded =
        worker::welcome_machine(&mut existing, &first, &key, now + 7, Vec::new()).unwrap();
    assert!(forwarded.projection_grant.is_none());
    let sealed = forwarded
        .private_welcome
        .as_ref()
        .unwrap()
        .verified_bytes("private")
        .unwrap();
    assert!(!sealed.windows(bytes.len()).any(|window| window == bytes));
    assert_eq!(forwarded.not_after_ms, now + 600_000);
    assert_eq!(founder.invite.membership_heads, forwarded.membership_heads);
    // Stickleback adds a seat to the current epoch. Removal rotates it.
    // Check the actual direct recipient and control, not a different epoch.
    assert_eq!(founder.invite.expected_epoch, forwarded.expected_epoch);
    let direct = |invite: &crate::place::invite::PlaceInviteV1| {
        stickleback::GroupDirectFrame::from_bytes(
            invite.key_direct.verified_bytes("recipient").unwrap(),
        )
        .unwrap()
    };
    let original = direct(&founder.invite);
    let other = direct(&forwarded);
    assert_ne!(original.recipient, other.recipient);
    assert_ne!(original.control, other.control);
    assert_eq!(
        other.recipient,
        gemot::moot::directory::offered_prekey(&key).unwrap().recipient
    );
    assert_eq!(forwarded.inviter, first.persona_public_key().to_bytes());
    let mut extended = forwarded.clone();
    extended.not_after_ms += 1;
    assert!(worker::admit_invitation(&home, &extended, &second, &settings()).is_err());
    assert!(rendezvous::load_projection_grant(&home).is_none());
    let admitted = worker::admit_invitation(&home, &forwarded, &second, &settings()).unwrap();
    let tickets = admitted.save_contacts(&home, &forwarded).unwrap();
    assert_eq!(
        tickets,
        rendezvous::load_rendezvous(&home, &founder.binding, now).unwrap()
    );
    assert_eq!(tickets.first(), Some(&founder.ticket));
    assert_eq!(admitted.group_members, 3);
    assert_eq!(admitted.moot.members, 2);
    assert_eq!(rendezvous::load_projection_grant(&home).unwrap(), bytes);
    let (open, _) =
        open_cached_place(&home, &founder.binding, &shared(&second), &settings()).unwrap();
    let original = present(&existing.moot, &shared(&first)).unwrap();
    let other = present(&open.moot, &shared(&second)).unwrap();
    assert_ne!(original.public_key(), other.public_key());
    drop(existing);
    let lanes = join_live(&open, &founder.binding, &second, &tickets, None, None).unwrap();
    let dial = |who: &dyn super::super::PlaceIdentity, nonce| {
        holder_dial(&lanes, &tickets[0], &bytes, who, nonce)
    };
    let stranger = Arc::new(InMemoryProvider::from_seed([0xa1; 32]));
    present(&open.moot, &shared(&stranger)).unwrap();
    assert!(
        dial(&stranger, [1; 32]).is_err(),
        "another listed person has no grant"
    );
    assert!(
        dial(&first, [2; 32]).is_err(),
        "the carrier belongs to the second machine"
    );
    assert!(
        dial(&second, [3; 32])
            .unwrap()
            .for_holder([0; 32])
            .open()
            .is_err()
    );
    let holder = founder.invite.inviter;
    // Directory sync can trail the first dial. A stale host must refuse,
    // then take exactly the same grant once the presentation arrives.
    let deadline = Instant::now() + ANSWER;
    let (carrier, _) = loop {
        let nonce = *uuid::Uuid::new_v4().as_bytes();
        let visit = dial(&second, *blake3::hash(&nonce).as_bytes())
            .unwrap()
            .for_holder(holder);
        match visit.open() {
            Ok(session) => break session,
            Err(e) if Instant::now() < deadline && e.contains("refused") => {
                std::thread::sleep(Duration::from_millis(250));
            },
            Err(e) => panic!("cannot visit from second machine: {e}"),
        }
    };
    let mut retained = RetainedEndpointSession::over(Box::new(carrier), viewing_profile()).unwrap();
    let session = retained.mount(0).unwrap();
    let (target, token, action) = retained
        .resolve_all(&session)
        .unwrap()
        .into_iter()
        .find_map(|(target, p)| match p.content {
            ResolvedContent::EditableText(text) if text.address.ends_with("field.djot") => {
                Some((target, text.base_token, p.semantics.actions[0].clone()))
            },
            _ => None,
        })
        .unwrap();
    pair.remove_joiner();
    present(&open.moot, &shared(&first)).unwrap();
    let result = retained.invoke(
        &session,
        target,
        &action,
        &chirograph::SaveTextV1 {
            base_token: token,
            source: "removed writer".into(),
        },
    );
    assert!(result.is_err(), "a removed machine kept its live session");
    assert_eq!(
        std::fs::read_to_string(&founder.document).unwrap(),
        "# Field\n"
    );
    assert!(dial(&second, [7; 32]).and_then(|d| d.open()).is_err());
    drop(retained);
    drop(lanes);
    drop(open);
    release(&founder.worker);
    let _ = std::fs::remove_dir_all(&founder.root);
}
