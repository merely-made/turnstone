use super::*;
use crate::document_parts::media::{Crop, Frame, crop_viewport, return_target};
use chirograph::document::{Part, Reading};

#[test]
fn presented_crop_shares_selected_text_or_links_only_after_explicit_review() {
    let mut doc = Reading::new(Edition::new(
        "PRIVATE_OWNER",
        "PRIVATE_PATH",
        "PRIVATE_EDITION",
        "dom",
    ));
    for (id, text) in [
        ("PRIVATE_A", "First passage"),
        ("PRIVATE_B", "Second passage"),
        ("PRIVATE_C", "PRIVATE_HIDDEN"),
    ] {
        let mut p = Part::new(id, "dom.p", "PRIVATE_LABEL");
        p.text = Some(text.into());
        p.selectors.push(Selector::Region {
            space: "document-css-px".into(),
            x: 12,
            y: 12,
            width: 100,
            height: 100,
        });
        doc.push(None, p);
    }
    doc.connect("PRIVATE_A", "PRIVATE_B", "link");
    doc.connect("PRIVATE_B", "PRIVATE_C", "link");
    let selected = ["PRIVATE_A", "PRIVATE_B"].map(|id| Target::part(&doc.edition, id));
    let mut pixels = image::RgbaImage::from_pixel(3000, 10, image::Rgba([249, 0, 0, 255]));
    for y in 2..6 {
        for x in 300..2700 {
            pixels.put_pixel(x, y, image::Rgba([0, 75, 123, 255]));
        }
    }
    let expected = image::Rgba([0, 75, 123, 255]);
    let policy = crate::retained_clip::limits().unwrap();
    for (action, extras, links) in [
        ("Share crop", 0, 0),
        ("Crop + text", 1, 0),
        ("Crop + parts", 2, 3),
    ] {
        let crop = Crop::parse(action, "100 1 2400 4 | Author", &selected).unwrap();
        let frame = Frame {
            origin: [10., 12.],
            scale: [2., 2.],
            space: "document-css-px",
            stamp: "PRIVATE_STAMP".into(),
        };
        let (target, png) = crop_viewport(
            &crop,
            &doc,
            frame,
            pixels.as_raw(),
            pixels.dimensions(),
            [200, 1, 2600, 8],
            policy.max_bytes,
        )
        .unwrap();
        assert_eq!(return_target(target.clone()), selected[1]);
        let mut captures = vec![Capture {
            target,
            kind: CaptureKind::Crop,
            content: png.clone(),
            media_type: "image/png".into(),
        }];
        for (target, text) in crop.companions(&doc).unwrap() {
            captures.push(Capture {
                target,
                kind: CaptureKind::Element,
                content: text.into_bytes(),
                media_type: "text/plain".into(),
            });
        }
        let request = Uuid::new_v4();
        let material = Pull::new(request, captures).unwrap().groups[0]
            .material(request, policy)
            .unwrap();
        let approved = Approval {
            title: "Crop".into(),
            credit: crop.credit.clone(),
            roots: material
                .members
                .iter()
                .map(|(_, name)| name.clone())
                .collect(),
            links: crop
                .links(&doc)
                .into_iter()
                .map(|(a, b)| InternalLink {
                    from: format!("member-{a}"),
                    to: format!("member-{b}"),
                })
                .collect(),
        };
        let mut store = eidetic::MemoryBackend::new();
        let id = pollster::block_on(gather::portable_clip::retain_clip(
            &mut store,
            None,
            material.clip,
            material.parts,
            vec![],
            &material.context,
            policy,
        ))
        .unwrap();
        let local = pollster::block_on(gather::portable_clip::read_local_clip(
            &mut store, None, id, policy,
        ))
        .unwrap();
        let reopened = crate::document_parts::retention::retained_reading(
            &local,
            &crate::retained_clip::address(id),
        )
        .unwrap();
        assert_eq!(reopened.doc.parts.len(), 1 + extras);
        assert_eq!(
            image::load_from_memory(&reopened.media["member-0"])
                .unwrap()
                .width(),
            2400
        );
        assert!(
            serde_json::to_string(&reopened.origins)
                .unwrap()
                .contains("PRIVATE_C")
        );
        let package = pollster::block_on(gather::portable_clip::export_reviewed_clip(
            &mut store, None, id, &approved, policy,
        ))
        .unwrap();
        let outward = disclose(&package).unwrap();
        assert_eq!(outward.credit, "Author");
        assert_eq!(outward.reading.parts.len(), 1 + extras);
        assert_eq!(outward.reading.edges.len(), links);
        assert_eq!(outward.assets.len(), 1);
        let view = serde_json::to_string(&outward).unwrap();
        assert!(!view.contains("PRIVATE"));
        assert_eq!(view.contains("First passage"), extras == 2);
        assert_eq!(view.contains("Second passage"), extras != 0);
        let bitmap = image::load_from_memory(&outward.assets["p0"])
            .unwrap()
            .into_rgba8();
        assert_eq!(bitmap.dimensions(), (2400, 4));
        assert!(bitmap.pixels().all(|p| *p == expected));
    }
}

#[test]
fn approved_video_rebases_the_track_and_omits_other_streams_in_both_modes() {
    if document_readers::ffmpeg().is_none() {
        return;
    }
    let original = include_bytes!("../../../../scenarios/fixtures/practice_audio/video-tone.mp4");
    let source = Edition::new("PRIVATE_OWNER", "PRIVATE_MOVIE", "PRIVATE_REVISION", "mp4");
    let mut target = Target::part(&source, "track:1");
    target.selectors = vec![Selector::Time {
        track: "track:1".into(),
        start: 40,
        end: 80,
        rate: 1000,
    }];
    let policy = crate::retained_clip::limits().unwrap();
    let video = Capture::video(target, original, 1, policy.max_bytes).unwrap();
    let request = Uuid::new_v4();
    let material = Pull::new(request, vec![video]).unwrap().groups[0]
        .material(request, policy)
        .unwrap();
    let mut store = eidetic::MemoryBackend::new();
    let id = pollster::block_on(gather::portable_clip::retain_clip(
        &mut store,
        None,
        material.clip,
        material.parts,
        vec![],
        &material.context,
        policy,
    ))
    .unwrap();
    let approval = Approval {
        title: "Selected video".into(),
        credit: Some("Reviewed clip".into()),
        roots: vec!["member-0".into()],
        links: vec![],
    };
    let package = pollster::block_on(gather::portable_clip::export_reviewed_clip(
        &mut store, None, id, &approval, policy,
    ))
    .unwrap();
    let approved = disclose(&package).unwrap();
    assert_eq!(approved.reading.parts.len(), 1);
    assert_eq!(approved.reading.parts[0].kind, "video/webm");
    assert_eq!(
        approved.reading.parts[0].selectors,
        [Selector::Time {
            track: "p0".into(),
            start: 0,
            end: 40,
            rate: 1000
        }]
    );
    assert!(
        !serde_json::to_string(&approved)
            .unwrap()
            .contains("PRIVATE")
    );
    assert!(approved.assets["p0"].starts_with(b"\x1a\x45\xdf\xa3"));
    assert!(!approved.assets["p0"].windows(4).any(|w| w == b"ftyp"));
    super::invited::both_modes(&approved);
}
