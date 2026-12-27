//! Follow real Gather output through an invited guest's negotiated projection,
//! chunk transfer, pointing, permission check and reopened private cache.
use super::*;
use chirograph::{
    IntentInvocation, IntentResult, PortableCardV1, ProjectionSession, ResourceRequest,
    ResumeReply, ResumeRequest, document::Query,
};
use eidetic::clip_profile::ClipTagV1;
use gather::portable_clip::{export_reviewed_clip, read_local_clip, retain_clip, validate_package};
use graphshell_endpoint::{IntentSink, PresentationSource, ResumableProjectionSource};
use graphshell_host::{
    coop::{
        Contact, Data, Endpoint, Owner, TERMS, now_ms,
        parts::{
            Action, Anchor, Download, INTENT, Mode, Permissions, Relation, Selection, Terms,
            packets,
        },
    },
    lifecycle::AdmittedEndpointContext,
};
use identity::{IdentityProvider, InMemoryProvider};
use incipit_session::{IncipitSession, IncipitSessions};
use mere::model::author::Author;
use pollster::block_on;
use std::{sync::Mutex, time::SystemTime};

#[test]
fn selected_parts_do_not_disclose_sibling_metadata_in_either_invited_mode() {
    let request = Uuid::new_v4();
    let mut selected = content();
    selected.remove(1); // one edition: highlight, unshared sibling and required figure
    let mut png = std::io::Cursor::new(vec![]);
    let color = image::Rgba([88u8, 111, 44, 255]);
    image::RgbaImage::from_pixel(19, 8, color)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    selected[2].content = png.into_inner();
    selected[2]
        .content
        .extend_from_slice(b"PRIVATE_IMAGE_BACKING");
    selected[2].media_type = "image/png;name=PRIVATE_IMAGE".into();
    let policy = super::super::super::limits().unwrap();
    let mut m = Pull::new(request, selected).unwrap().groups[0]
        .material(request, policy)
        .unwrap();
    m.parts[0].dependencies.push("member-2".into());
    m.clip.title = "PRIVATE_TITLE".into();
    m.clip.tags.push(ClipTagV1 {
        owner: "PRIVATE_OWNER".into(),
        concept: "PRIVATE_TAG".into(),
        label: "PRIVATE_LABEL".into(),
        target: "PRIVATE_ID".into(),
        statement_id: "PRIVATE_ASSERTION".into(),
        asserter: None,
        scope: serde_json::json!("PRIVATE_SCOPE"),
        asserted_at_ms: Some(2),
    });
    m.clip.source_evidence = serde_json::json!({
        "link": {"from":"member-0","to":"member-1","label":"PRIVATE_LINK"},
        "thumbnail":"PRIVATE_THUMBNAIL","form":"PRIVATE_CONTROL","metadata":"PRIVATE_EVIDENCE"
    });
    let backing = PartInput {
        name: "PRIVATE_BACKING".into(),
        role: "original".into(),
        media_type: "text/plain".into(),
        bytes: b"PRIVATE_SOURCE".to_vec(),
        dependencies: vec![],
    };
    let mut db = eidetic::MemoryBackend::new();
    let id = block_on(retain_clip(
        &mut db,
        None,
        m.clip,
        m.parts,
        vec![backing],
        &m.context,
        policy,
    ))
    .unwrap();
    let before = block_on(read_local_clip(&mut db, None, id, policy)).unwrap();
    let approval = Approval {
        roots: vec!["member-0".into()],
        title: "Quotation".into(),
        credit: Some("Approved author".into()),
        links: vec![InternalLink {
            from: "member-0".into(),
            to: "member-2".into(),
        }],
    };
    let package = block_on(export_reviewed_clip(&mut db, None, id, &approval, policy)).unwrap();
    let wire = serde_json::to_vec(&package).unwrap();
    assert!(!String::from_utf8_lossy(&wire).contains("PRIVATE"));
    assert!(
        package
            .payloads
            .iter()
            .all(|p| !String::from_utf8_lossy(&p.bytes).contains("PRIVATE"))
    );
    let selection = disclose(&serde_json::from_slice(&wire).unwrap()).unwrap();
    assert_eq!(selection.credit, "Approved author");
    assert_eq!(selection.reading.parts.len(), 2);
    assert_eq!(selection.reading.roots, ["p0"]);
    assert_eq!(selection.reading.parts[0].text.as_deref(), Some("🎻é"));
    assert_eq!(selection.reading.parts[1].assets, ["p1"]);
    assert_eq!(selection.assets.len(), 1);
    let pixels = image::load_from_memory(&selection.assets["p1"])
        .unwrap()
        .into_rgba8();
    assert_eq!(pixels, image::RgbaImage::from_pixel(19, 8, color));
    let edges: Vec<_> = selection
        .reading
        .edges
        .iter()
        .map(|e| (e.from.as_str(), e.to.as_str(), e.kind.as_str()))
        .collect();
    assert_eq!(edges, [("p0", "p1", "contains"), ("p0", "p1", "link")]);

    for field in [
        "title", "id", "capture", "anchors", "tags", "source", "credit", "metadata",
    ] {
        let mut bad = package.clone();
        let local = &before.clip;
        match field {
            "title" => bad.clip.title = local.title.clone(),
            "id" => bad.clip.clip_id = local.clip_id.clone(),
            "capture" => bad.clip.capture_id = local.capture_id.clone(),
            "anchors" => bad.clip.anchors = local.anchors.clone(),
            "tags" => bad.clip.tags = local.tags.clone(),
            "source" => bad.clip.source = local.source.clone(),
            "credit" => bad.clip.source.owner = None,
            "metadata" => bad.clip.source_evidence = local.source_evidence.clone(),
            _ => unreachable!(),
        }
        assert_eq!(bad.payloads, package.payloads);
        assert_eq!(bad.clip.parts, package.clip.parts);
        validate_package(&bad, policy).unwrap();
        assert!(disclose(&bad).is_err(), "accepted restored {field}");
    }
    both_modes(&selection);
    let after = block_on(read_local_clip(&mut db, None, id, policy)).unwrap();
    assert_eq!(before.clip, after.clip);
    assert_eq!(before.payloads, after.payloads);
}

#[test]
fn invited_audio_is_rebased_and_contains_only_the_selected_samples() {
    let original = include_bytes!("../../../../scenarios/fixtures/retained_clips/voice.wav");
    let mut target = Target::part(
        &Edition::new("owner", "PRIVATE_RECORDING", "r", "audio"),
        "PRIVATE_TRACK",
    );
    target.selectors.push(Selector::Time {
        track: "PRIVATE_TRACK".into(),
        start: 100,
        end: 180,
        rate: 8_000,
    });
    let mut capture = Capture::wav(target, original).unwrap();
    capture.content.extend_from_slice(b"LIST\x08\0\0\0PRIVATE!");
    let len = (capture.content.len() - 8) as u32;
    capture.content[4..8].copy_from_slice(&len.to_le_bytes());
    let request = Uuid::new_v4();
    let policy = super::super::super::limits().unwrap();
    let m = Pull::new(request, vec![capture]).unwrap().groups[0]
        .material(request, policy)
        .unwrap();
    let mut db = eidetic::MemoryBackend::new();
    let id = block_on(retain_clip(
        &mut db,
        None,
        m.clip,
        m.parts,
        vec![],
        &m.context,
        policy,
    ))
    .unwrap();
    let approval = Approval {
        roots: vec!["member-0".into()],
        links: vec![],
        title: "Recording".into(),
        credit: Some("Approved speaker".into()),
    };
    let package = block_on(export_reviewed_clip(&mut db, None, id, &approval, policy)).unwrap();
    let selection = disclose(&package).unwrap();
    assert_eq!(
        selection.reading.parts[0].selectors,
        [Selector::Time {
            track: "p0".into(),
            start: 0,
            end: 80,
            rate: 8_000,
        }]
    );
    let samples = |bytes: &[u8]| {
        hound::WavReader::new(std::io::Cursor::new(bytes))
            .unwrap()
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    assert_eq!(
        samples(&selection.assets["p0"]),
        &samples(original)[100..180]
    );
    both_modes(&selection);
}

fn retain_and_reopen(selection: &Selection, origin: GuestClip) {
    let root = tempfile::tempdir().unwrap();
    let key = sealer();
    let access = || ClipAccess {
        root: root.path().into(),
        sealer: key.clone(),
        epoch: Arc::new(|| Some(4)),
    };
    let limits = StorageLimits::default();
    let worker = Worker::spawn(Arc::new(|| {}));
    let id = output(
        worker
            .retain_deposit(access(), 4, origin, selection.clone(), limits.clone())
            .unwrap(),
    )
    .unwrap();
    retire(&worker);
    let worker = Worker::spawn(Arc::new(|| {}));
    let recovered = output(
        worker
            .read_parts_index(access(), 4, limits.clone())
            .unwrap(),
    )
    .unwrap();
    let recovered_id = recovered.deposits(origin.scope)[&origin.key];
    assert_eq!(recovered_id, id);
    let reopened = output(
        worker
            .read_deposit(access(), 4, origin, recovered_id, limits)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(&reopened, selection);
    retire(&worker);
}

pub(super) fn both_modes(selection: &Selection) {
    exercise(selection, false);
}

pub(super) fn exercise(selection: &Selection, annotate: bool) {
    for mode in [Mode::Live, Mode::Deposit] {
        let backend = muniment::MemoryBackend::new();
        let sessions = pandect::MereSessions::<_, kernel::graph::Graph>::new(backend.clone());
        let mut graph = sessions.begin(Author::person("owner"), None);
        block_on(graph.flush(SystemTime::now())).unwrap();
        let owner_key = InMemoryProvider::from_seed([31; 32]);
        let guest = InMemoryProvider::from_seed([32; 32]);
        let root = owner_key.master_public_key().to_bytes();
        let reader = guest.master_public_key().to_bytes();
        let mut host = block_on(Owner::open(backend, graph.id(), root)).unwrap();
        let invite = block_on(host.invite(
            &owner_key,
            Contact::create(&guest, &TERMS).unwrap(),
            annotate,
            now_ms() + 120_000,
        ))
        .unwrap();
        block_on(host.set_permissions(
            &owner_key,
            reader,
            Permissions {
                retain: true,
                point: true,
                annotate,
                ..Default::default()
            },
        ))
        .unwrap();
        let data = host.owner_data();
        let terms = Terms {
            mode,
            retain: true,
            export: false,
            point: true,
        };
        let preview = data
            .preview(selection.clone(), terms, [root, reader].into(), None)
            .unwrap();
        let key = preview.publication().key;
        assert_eq!(&preview.publication().selection, selection);
        block_on(host.owner_parts(preview.confirm(&data).unwrap())).unwrap();

        let peer = invite.guest.peer();
        let data = host.guest_data(peer).unwrap();
        let shared = Arc::new(Mutex::new(host));
        let session = ProjectionSession("invited-reader".into());
        let mut endpoint = Endpoint::new(
            shared.clone(),
            AdmittedEndpointContext::new(session.clone(), peer),
        )
        .unwrap();
        let intent = |payload| IntentInvocation {
            session: session.clone(),
            target: sceno::InstanceId(0),
            observed_epoch: data.epoch,
            observed_revision: data.revision,
            intent: INTENT.into(),
            payload,
        };
        assert!(matches!(
            endpoint.invoke(intent(vec![])).unwrap(),
            IntentResult::Accepted
        ));
        let ResumeReply::Snapshot(snapshot) = endpoint
            .resume(ResumeRequest::new(
                session.clone(),
                data.epoch,
                data.revision,
            ))
            .unwrap()
        else {
            panic!("guest did not receive the resumed view");
        };
        let manifest = snapshot.presentation.offers.values().next().unwrap();
        let card = endpoint
            .resource(ResourceRequest {
                session: session.clone(),
                resource: manifest[0].resource,
            })
            .unwrap();
        assert!(!String::from_utf8_lossy(&card.bytes).contains("PRIVATE"));
        let card: PortableCardV1 = serde_json::from_slice(&card.bytes).unwrap();
        let resumed: Data = serde_json::from_str(&card.values[0].value).unwrap();
        let view = resumed.parts().unwrap();
        assert_eq!(view.items.len(), 1);
        assert!(view.can_point(key) && view.can_retain(key) && !view.can_export(key));
        let item = view.item(key).unwrap();
        assert_eq!(item.terms, terms);
        assert_eq!(item.credit, selection.credit);
        let mut download = Download::new(session.clone(), item).unwrap();
        let received = loop {
            let chunk = endpoint.resource_chunk(download.next_request()).unwrap();
            assert!(!String::from_utf8_lossy(&chunk.decode().unwrap()).contains("PRIVATE"));
            if let Some(s) = download.accept(&chunk).unwrap() {
                break s;
            }
        };
        assert_eq!(&received, selection);
        let index = chirograph::document::Index::new(&received.reading).unwrap();
        for needle in ["PRIVATE", "🎻é"] {
            let query = Query {
                text: Some(needle.into()),
                all: true,
                ..Default::default()
            };
            let hits = index.page(&query, None, 1, 200).unwrap();
            assert_eq!(
                hits.items.len(),
                usize::from(needle == "🎻é" && received.reading.parts[0].text.is_some())
            );
        }
        let mut send = |action| {
            let command = resumed.part_command(action).unwrap();
            for packet in packets(&command, session.clone()).unwrap() {
                let payload = chirograph::wire::encode(&packet).unwrap();
                if !matches!(
                    endpoint.invoke(intent(payload)).unwrap(),
                    IntentResult::Accepted
                ) {
                    return false;
                }
            }
            true
        };
        let point = |part| Action::Point {
            anchor: Anchor {
                key,
                target: Target::part(&received.reading.edition, part),
            },
            expires: now_ms() + 30_000,
        };
        assert!(!send(point("member-1")));
        assert!(send(point(received.reading.roots[0].as_str())));
        assert!(!send(Action::Authorize { key, export: true }));
        assert!(send(Action::Authorize { key, export: false }));
        if annotate {
            let anchor = Anchor {
                key,
                target: Target::part(&received.reading.edition, &received.reading.roots[1]),
            };
            let note = Relation::Annotation("Compare with the quoted line".into());
            assert!(send(Action::Associate {
                anchors: vec![anchor.clone()],
                kind: note.clone()
            }));
            let snapshot = shared.lock().unwrap().owner_data();
            let records = &snapshot.parts().unwrap().associations;
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].actor, reader);
            assert_eq!(records[0].anchors, [anchor]);
            assert_eq!(records[0].kind, note);
            assert!(received.resolves(&records[0].anchors[0].target));
            assert!(
                !serde_json::to_string(&snapshot)
                    .unwrap()
                    .contains("PRIVATE")
            );
        }
        let host = shared.lock().unwrap().owner_data();
        let points = &host.parts().unwrap().points;
        assert_eq!(points.len(), 1);
        assert!(selection.resolves(&points[0].anchor.target));
        drop(endpoint);
        drop(shared);
        retain_and_reopen(
            &received,
            GuestClip {
                scope: GuestScope {
                    graph: *graph.id().as_uuid(),
                    owner: root,
                    recipient: reader,
                },
                key,
            },
        );
    }
}
