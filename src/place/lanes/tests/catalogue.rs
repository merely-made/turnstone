use super::*;
use crate::place::{OfflinePlaceSnapshot, catalogue::CatalogueSiteDraft};

#[test]
fn catalogue_advertisement_reaches_later_invitee_then_withdraws_over_live_lanes() {
    exercise_catalogue(crate::place::catalogue::CatalogueVisibility::Public);
}
#[test]
fn protected_catalogue_reaches_later_invitee_across_key_rotation_then_withdraws() {
    exercise_catalogue(crate::place::catalogue::CatalogueVisibility::Members);
}
fn exercise_catalogue(visibility: crate::place::catalogue::CatalogueVisibility) {
    let root = tempfile::tempdir().unwrap();
    let host = root.path().join("host");
    let guest = root.path().join("guest");
    let (founder, session, binding) = found_live(&host, 71);
    let draft = CatalogueSiteDraft {
        visibility,
        address: "scroll://garden.test/".into(),
        title: "Garden".into(),
        abstract_text: "Painting and music".into(),
        scroll_subject: Some(7),
    };
    founder.0.command(PlaceWorkerCommand::Author {
        session,
        generation: 99,
        request: 1,
        command: PlaceCommand::AdvertiseSite(draft.clone()),
    });
    assert!(authored(&founder.1, 1).unwrap_err().contains("departed"));
    founder.0.command(PlaceWorkerCommand::Author {
        session,
        generation: 1,
        request: 2,
        command: PlaceCommand::AdvertiseSite(draft),
    });
    let published = authored(&founder.1, 2).unwrap();
    assert_eq!(published.catalogues.len(), 1, "{published:?}");
    let site = published.catalogues[0].clone();
    let invite = invite_writer(&founder, session, &host, &guest, 72, binding.moot.0);
    let (member, updates, member_session) = join_member(&guest, 72, invite);
    let received = until_catalogue(
        &founder.0,
        session,
        &member,
        &updates,
        member_session,
        |snapshot| {
            snapshot
                .catalogues
                .iter()
                .any(|row| row.digest == site.digest)
        },
    );
    assert_eq!(received.catalogues[0].scroll_subject, Some(7));
    assert_eq!(received.catalogues[0].visibility, visibility);
    if visibility == crate::place::catalogue::CatalogueVisibility::Members {
        let bytes = std::fs::read(guest.join("protected-catalogue-hints.cbor")).unwrap();
        assert!(
            !bytes
                .windows(b"garden.test".len())
                .any(|w| w == b"garden.test")
        );
        assert!(!guest.join("catalogue-hints.cbor").exists());
    }

    member.command(PlaceWorkerCommand::Author {
        session: member_session,
        generation: 1,
        request: 3,
        command: PlaceCommand::OpenCatalogue {
            digest: site.digest,
        },
    });
    assert_eq!(
        authored(&updates, 3)
            .unwrap()
            .catalogue_navigation
            .as_deref(),
        Some("scroll://garden.test/")
    );
    founder.0.command(PlaceWorkerCommand::Author {
        session,
        generation: 1,
        request: 4,
        command: PlaceCommand::WithdrawSite {
            collection: site.collection,
        },
    });
    assert!(authored(&founder.1, 4).unwrap().catalogues.is_empty());
    until_catalogue(
        &founder.0,
        session,
        &member,
        &updates,
        member_session,
        |snapshot| snapshot.catalogues.is_empty(),
    );
    member.command(PlaceWorkerCommand::Author {
        session: member_session,
        generation: 1,
        request: 5,
        command: PlaceCommand::OpenCatalogue {
            digest: site.digest,
        },
    });
    assert!(
        authored(&updates, 5).is_err(),
        "withdrawn URL must not navigate"
    );
    release(&member);
    release(&founder.0);
}
fn until_catalogue(
    founder: &armillary::ActorHandle<PlaceWorkerCommand>,
    founder_session: SessionId,
    member: &armillary::ActorHandle<PlaceWorkerCommand>,
    updates: &std::sync::mpsc::Receiver<Update>,
    session: SessionId,
    done: impl Fn(&OfflinePlaceSnapshot) -> bool,
) -> OfflinePlaceSnapshot {
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut last = None;
    loop {
        assert!(
            Instant::now() < deadline,
            "catalogue failed to converge: {last:?}"
        );
        founder.command(PlaceWorkerCommand::Resync {
            session: founder_session,
            generation: 1,
        });
        member.command(PlaceWorkerCommand::Resync {
            session,
            generation: 1,
        });
        // A resync materializes the signed directory and every lane. Wait
        // for the member's reply before queuing another round, or our own
        // resync backlog can starve the subsequent OpenCatalogue command.
        loop {
            let time = deadline.saturating_duration_since(Instant::now());
            match updates.recv_timeout(time) {
                Ok(Update::PlaceOpened { session: got, generation: 1, result }) if got == session => {
                    let snapshot = result.expect("member resync");
                    if done(&snapshot) {
                        return snapshot;
                    }
                    last = Some(snapshot);
                    break;
                }
                Ok(_) if Instant::now() < deadline => continue,
                _ => panic!("member stopped answering catalogue resync: {last:?}"),
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
