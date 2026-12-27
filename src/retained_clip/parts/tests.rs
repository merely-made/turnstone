use super::*;
use crate::research::ClipAccess;
use gather::portable_clip::{Approval, InternalLink};
use std::{sync::Arc, time::Duration};

mod invited;
mod trip;
mod visual;

fn capture(edition: &Edition, part: &str, text: &str) -> Capture {
    Capture {
        target: Target::part(edition, part),
        kind: CaptureKind::Element,
        content: text.as_bytes().to_vec(),
        media_type: "text/plain".into(),
    }
}
fn range(unit: &str, start: u64, end: u64, quote: &str) -> Selector {
    Selector::Text {
        unit: unit.into(),
        start,
        end,
        quote: quote.into(),
        prefix: "PRIVATE_PREFIX".into(),
        suffix: "PRIVATE_SUFFIX".into(),
    }
}
fn content() -> Vec<Capture> {
    let a = Edition::new("reader", "file:///PRIVATE_PATH", "1", "text");
    let b = Edition::new("reader", "file:///PRIVATE_PATH", "2", "text");
    let mut target = Target::part(&a, "first");
    target.inclusion = vec!["section:2".into()];
    target.selectors = vec![range("utf16", 0, 3, "🎻é")];
    let mut selected = Capture::highlight(target, "🎻é PRIVATE_TEXT").unwrap();
    selected.push(capture(&b, "other", "Another edition"));
    selected.push(capture(&a, "sibling", "PRIVATE_TEXT"));
    selected.push(capture(&a, "last", "Last passage"));
    selected
}

#[test]
fn fixed_highlights_are_exact_and_disjoint_ranges_remain_distinct() {
    let mut t = Target::part(&Edition::new("owner", "resource", "1", "text"), "p");
    t.selectors = vec![range("utf8", 0, 4, "🎻"), range("scalar", 2, 3, "é")];
    let captures = Capture::highlight(t.clone(), "🎻 é").unwrap();
    assert_eq!(captures.len(), 2);
    assert_eq!(captures[1].content, "é".as_bytes());
    t.selectors = vec![range("utf16", 1, 2, "")];
    assert!(Capture::highlight(t.clone(), "🎻").is_err());
    t.selectors = vec![range("utf8", 0, 4, "text")];
    assert!(Capture::highlight(t, "🎻").is_err());
}

#[test]
fn edition_groups_reattach_idempotently_and_sets_preserve_order() {
    let captures = content();
    let request = Uuid::new_v4();
    let pull = Pull::new(request, captures.clone()).unwrap();
    assert_eq!(pull.groups.len(), 2);
    let retained: Vec<_> = pull
        .groups
        .iter()
        .map(|g| {
            let m = g
                .material(request, super::super::limits().unwrap())
                .unwrap();
            Retained {
                id: ManifestId::of_blob(m.context.capture_id.as_bytes()),
                members: m.members,
            }
        })
        .collect();
    let mut index = Index::default();
    index
        .record(request, "graph", &captures, &retained[0])
        .unwrap();
    assert!(index.complete_set(request, captures.len()).is_err());
    let mut index: Index = serde_json::from_slice(&serde_json::to_vec(&index).unwrap()).unwrap();
    assert_eq!(index.pending("graph").len(), 1);
    assert!(index.attached(retained[0].id, "different").is_err());
    index.attached(retained[0].id, "graph").unwrap();
    index
        .record(request, "graph", &captures, &retained[0])
        .unwrap();
    assert!(index.pending("graph").is_empty());
    assert!(
        index
            .record(request, "different", &captures, &retained[1])
            .is_err()
    );
    index
        .record(request, "graph", &captures, &retained[1])
        .unwrap();
    let set = index.complete_set(request, captures.len()).unwrap().clone();
    assert_eq!(set.members.len(), 4);
    assert_eq!(set.members[0].id, set.members[2].id);
    assert_ne!(set.members[0].id, set.members[1].id);
    let order = vec![set.members[2].clone(), set.members[0].clone()];
    assert_eq!(
        index.group(Uuid::new_v4(), order.clone()).unwrap().members,
        order
    );
    index.ungroup(request);
    assert_eq!(index.sets().len(), 1);
    assert_eq!(index.clips_from_here("file:///PRIVATE_PATH").len(), 2);
    assert_eq!(
        index.show_in_source(retained[0].id, "member-0"),
        Some(&captures[0].target)
    );
}

fn sealer() -> Arc<sporran::WalletEpochSealer> {
    Arc::new(sporran::WalletEpochSealer::from_epoch(
        pandect::PersonaId::new(),
        sporran::KeyEpochId::new(),
        b"clip-edition-test",
    ))
}

fn output<T>(pending: Pending<T>) -> T {
    pending
        .recv_timeout(Duration::from_secs(30))
        .unwrap()
        .into_inner()
}

// Worker::close signals shutdown asynchronously. Release the store on its
// owning thread before opening the same directory under a new worker.
fn retire(worker: &Worker) {
    output(
        worker
            .submit(
                (&StorageLimits::default().clip_queue).into(),
                0,
                |owner, _| {
                    drop(std::mem::take(owner));
                },
            )
            .unwrap(),
    );
    worker.close();
}

#[test]
fn reviewed_selection_survives_owner_restart_without_private_sibling_or_return_metadata() {
    let root = tempfile::tempdir().unwrap();
    let guest = tempfile::tempdir().unwrap();
    let owner_key = sealer();
    let guest_key = sealer();
    let owner = || ClipAccess {
        root: root.path().into(),
        sealer: owner_key.clone(),
        epoch: Arc::new(|| Some(4)),
    };
    let receiver = || ClipAccess {
        root: guest.path().into(),
        sealer: guest_key.clone(),
        epoch: Arc::new(|| Some(9)),
    };
    let worker = Worker::spawn(Arc::new(|| {}));
    let request = Uuid::new_v4();
    let pull = || Pull::new(request, content()).unwrap().for_graph("private");
    let limits = StorageLimits::default();
    assert!(
        worker
            .retain_parts(root.path().into(), pull(), owner(), 3, limits.clone())
            .is_err()
    );
    let retain = || {
        output(
            worker
                .retain_parts(root.path().into(), pull(), owner(), 4, limits.clone())
                .unwrap(),
        )
    };
    let result = retain();
    assert_eq!(result.len(), 2);
    let clip = result[0].as_ref().unwrap();
    assert_eq!(retain(), result);
    let journal = output(worker.read_parts_index(owner(), 4, limits.clone()).unwrap()).unwrap();
    assert_eq!(journal.sets().len(), 1);
    assert_eq!(journal.sets()[0].members.len(), 4);
    assert_eq!(journal.pending("private").len(), 2);
    assert!(
        output(
            worker
                .parts_attached(owner(), 4, clip.id, "changed".into(), limits.clone())
                .unwrap()
        )
        .is_err()
    );
    output(
        worker
            .parts_attached(owner(), 4, clip.id, "private".into(), limits.clone())
            .unwrap(),
    )
    .unwrap();
    let regrouped = Set {
        id: Uuid::new_v4(),
        members: journal.sets()[0].members[..2].to_vec(),
    };
    output(
        worker
            .group_parts(owner(), 4, regrouped.clone(), limits.clone())
            .unwrap(),
    )
    .unwrap();
    let approved = Approval {
        roots: vec!["member-0".into(), "member-2".into()],
        title: "Review".into(),
        credit: Some("Approved".into()),
        links: vec![InternalLink {
            from: "member-0".into(),
            to: "member-2".into(),
        }],
    };
    let selection = output(
        worker
            .prepare_selection(owner(), 4, clip.id, approved.clone(), limits.clone())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(selection.credit, "Approved");
    assert_eq!(selection.reading.parts.len(), 2);
    assert_eq!(selection.reading.parts[0].text.as_deref(), Some("🎻é"));
    assert_eq!(selection.reading.edges.len(), 1);
    assert!(
        !serde_json::to_string(&selection)
            .unwrap()
            .contains("PRIVATE")
    );
    let origin = GuestClip {
        scope: GuestScope {
            graph: Uuid::new_v4(),
            owner: [1; 32],
            recipient: [2; 32],
        },
        key: graphshell_host::coop::parts::Key {
            item: Uuid::new_v4(),
            revision: Uuid::new_v4(),
        },
    };
    let id = output(
        worker
            .retain_deposit(receiver(), 9, origin, selection.clone(), limits.clone())
            .unwrap(),
    )
    .unwrap();
    // The already-retained member inventory has no private pull journal.
    // Grouping it must reuse the exact same manifests, including after restart.
    let members = output(
        worker
            .group_clip_nodes(receiver(), 9, "guest".into(), vec![id], limits.clone())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(members.members.len(), 2);
    assert!(members.members.iter().all(|m| m.id == id));
    assert!(
        output(
            worker
                .group_clip_nodes(receiver(), 9, "other".into(), vec![id], limits.clone())
                .unwrap()
        )
        .is_err()
    );
    retire(&worker);
    let worker = Worker::spawn(Arc::new(|| {}));
    let guest_index = output(
        worker
            .read_parts_index(receiver(), 9, limits.clone())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(guest_index.sets(), &[members]);
    assert_eq!(
        guest_index.deposits(origin.scope),
        BTreeMap::from([(origin.key, id)])
    );
    for scope in [
        GuestScope {
            recipient: [3; 32],
            ..origin.scope
        },
        GuestScope {
            owner: [3; 32],
            ..origin.scope
        },
        GuestScope {
            graph: Uuid::new_v4(),
            ..origin.scope
        },
    ] {
        assert!(guest_index.deposits(scope).is_empty());
        assert!(
            output(
                worker
                    .read_deposit(
                        receiver(),
                        9,
                        GuestClip { scope, ..origin },
                        id,
                        limits.clone()
                    )
                    .unwrap()
            )
            .is_err()
        );
    }
    let mut wrong_revision = origin;
    wrong_revision.key.revision = Uuid::new_v4();
    assert!(
        output(
            worker
                .read_deposit(receiver(), 9, wrong_revision, id, limits.clone())
                .unwrap()
        )
        .is_err()
    );
    assert!(guest_index.pending("guest").is_empty());
    let journal = output(worker.read_parts_index(owner(), 4, limits.clone()).unwrap()).unwrap();
    assert_eq!(journal.pending("private").len(), 1);
    assert_eq!(journal.sets().len(), 2);
    let original = output(
        worker
            .read_part_members(owner(), 4, clip.id, limits.clone())
            .unwrap(),
    )
    .unwrap();
    assert!(!original.invited);
    assert_eq!(original.doc.parts.len(), 3);
    assert_eq!(original.origins[0].as_ref(), Some(&content()[0].target));
    assert_eq!(original.doc.parts[0].text.as_deref(), Some("🎻é"));
    // A retained contribution's legitimate offline read must not become
    // a private subclip/export capability.
    assert!(
        output(
            worker
                .read_part_members(receiver(), 9, id, limits.clone())
                .unwrap()
        )
        .is_err()
    );
    let target = Target::part(&original.doc.edition, &original.doc.parts[0].id);
    let subclip = capture(&target.edition, &target.part, "🎻é");
    let request = Uuid::new_v4();
    let pull = || {
        Pull::new(request, vec![subclip.clone()])
            .unwrap()
            .for_graph("private")
    };
    let retain = || {
        output(
            worker
                .retain_parts(root.path().into(), pull(), owner(), 4, limits.clone())
                .unwrap(),
        )
    };
    let sub_id = retain()[0].as_ref().unwrap().id;
    assert_ne!(sub_id, clip.id);
    assert_eq!(retain()[0].as_ref().unwrap().id, sub_id);
    let lineage = output(worker.read_parts_index(owner(), 4, limits.clone()).unwrap()).unwrap();
    assert_eq!(lineage.show_in_source(sub_id, "member-0"), Some(&target));
    assert_eq!(
        lineage.clips_from_here(&target.edition.resource)[0].id,
        sub_id
    );
    assert_eq!(lineage.sets(), journal.sets());
    assert_eq!(
        journal.show_in_source(clip.id, "member-0"),
        Some(&content()[0].target)
    );
    output(
        worker
            .ungroup_parts(owner(), 4, regrouped.id, limits.clone())
            .unwrap(),
    )
    .unwrap();
    let reopened = output(
        worker
            .read_deposit(receiver(), 9, origin, id, limits.clone())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(reopened, selection);
    let export = output(
        worker
            .prepare_selection(
                receiver(),
                9,
                id,
                Approval {
                    roots: vec!["disclosed-0".into()],
                    links: vec![],
                    ..approved
                },
                limits.clone(),
            )
            .unwrap(),
    );
    assert!(export.is_err());
    assert!(
        output(
            worker
                .read_deposit(receiver(), 10, origin, id, limits)
                .unwrap()
        )
        .is_err()
    );
    retire(&worker);
}

#[test]
fn crop_roundtrip_retains_only_local_overlap_geometry() {
    let a = Edition::new("reader", "origin", "1", "image");
    let mut png = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_pixel(2500, 6, image::Rgba([44, 55, 66, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let pixels = gather::clip::capture_pixels(
        png.get_ref(),
        (1250, 3),
        &gather::clip::ClipRect {
            x: 1.,
            y: 1.,
            width: 1200.,
            height: 1.,
        },
    )
    .unwrap();
    let mut reading = chirograph::document::Reading::new(a.clone());
    for (id, x, space) in [
        ("crop", 1, "viewport"),
        ("PRIVATE_REGION", 0, "viewport"),
        ("PRIVATE_OVERLAY", 1, "viewport"),
        ("PRIVATE_OUTSIDE", 1202, "viewport"),
        ("PRIVATE_OTHER_FRAME", 1, "unknown"),
    ] {
        let mut p = chirograph::document::Part::new(id, "text", id);
        p.text = Some("PRIVATE_HIDDEN_TEXT".into());
        p.selectors.push(Selector::Region {
            space: space.into(),
            x,
            y: 1,
            width: 2,
            height: 1,
        });
        reading.push(None, p);
    }
    let capture =
        Capture::crop_reading(Target::part(&a, "crop"), pixels, &reading, "viewport").unwrap();
    let request = Uuid::new_v4();
    let material = Pull::new(request, vec![capture]).unwrap().groups[0]
        .material(request, super::super::limits().unwrap())
        .unwrap();
    let local = serde_json::to_string(&material.clip).unwrap();
    assert!(local.contains("PRIVATE_REGION") && local.contains("PRIVATE_OVERLAY"));
    assert!(!local.contains("PRIVATE_OUTSIDE"));
    assert!(!local.contains("PRIVATE_OTHER_FRAME"));
    assert!(!local.contains("PRIVATE_HIDDEN_TEXT"));
    let mut db = eidetic::MemoryBackend::new();
    let policy = super::super::limits().unwrap();
    let id = pollster::block_on(gather::portable_clip::retain_clip(
        &mut db,
        None,
        material.clip,
        material.parts,
        vec![],
        &material.context,
        policy,
    ))
    .unwrap();
    let package = pollster::block_on(gather::portable_clip::export_reviewed_clip(
        &mut db,
        None,
        id,
        &Approval {
            roots: vec!["member-0".into()],
            links: vec![],
            credit: Some("Artist".into()),
            title: "Cropped".into(),
        },
        policy,
    ))
    .unwrap();
    let selection = disclose(&package).unwrap();
    assert!(
        !serde_json::to_string(&selection)
            .unwrap()
            .contains("PRIVATE")
    );
    assert_eq!(selection.assets.len(), 1);
    let bitmap = image::load_from_memory(&selection.assets["p0"]).unwrap();
    assert_eq!((bitmap.width(), bitmap.height()), (2400, 2));
    assert!(selection.reading.parts[0].text.is_none());
    assert!(selection.reading.edges.is_empty());
    invited::both_modes(&selection);
}
