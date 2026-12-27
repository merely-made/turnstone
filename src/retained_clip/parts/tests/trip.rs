//! One interleaved pull from two actual readers, all the way to a guest's
//! annotation, then back to the contributor's exact private return targets.
use super::*;
use crate::document_parts::View;
use chirograph::document::Reading;
use document_readers::Source;

fn source(path: &str, media_type: &str, body: &str) -> Reading {
    Source {
        owner: "PRIVATE_OWNER",
        address: path,
        media_type,
        bytes: body.as_bytes(),
        body,
    }
    .read()
    .unwrap()
}
fn text_target(doc: &Reading, body: &str, kind: Option<&str>) -> Target {
    let part = doc
        .parts
        .iter()
        .find(|p| p.text.as_deref() == Some(body) && kind.is_none_or(|k| p.kind == k))
        .unwrap();
    let mut t = Target::part(&doc.edition, &part.id);
    let mut next = t.part.clone();
    while !doc.roots.contains(&next) {
        let edge = doc
            .edges
            .iter()
            .find(|e| e.structural() && e.to == next)
            .unwrap();
        t.inclusion.push(edge.id.clone());
        next.clone_from(&edge.from);
    }
    t.inclusion.reverse();
    assert!(doc.contains(&t));
    t
}

#[test]
fn private_map_to_invited_annotated_set_and_exact_source_across_formats() {
    let html = source(
        "https://example.org/PRIVATE_ARTICLE",
        "text/html",
        r#"<article><p>PRIVATE_PREFIX🎻éPRIVATE_SUFFIX</p><input value="PRIVATE_CONTROL"><p>Last line</p></article>"#,
    );
    let sheet = source(
        "file:///PRIVATE_TABLE.csv",
        "text/csv",
        "topic,amount\nPRIVATE_SIBLING,7\n",
    );
    let mut passage = text_target(&html, "PRIVATE_PREFIX🎻éPRIVATE_SUFFIX", Some("dom.text"));
    let start = "PRIVATE_PREFIX".encode_utf16().count() as u64;
    passage
        .selectors
        .push(range("utf16", start, start + 3, "🎻é"));
    let cell = text_target(&sheet, "7", None);
    let last = text_target(&html, "Last line", Some("dom.text"));
    let expected = vec![passage, cell, last];
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let mut map = View::default();
    map.install(a, html.clone()).unwrap();
    map.install(b, sheet.clone()).unwrap();
    map.reveal(a, &expected[0]).unwrap();
    for t in &expected[1..] {
        map.add_target(t.clone()).unwrap();
    }
    assert_eq!(map.selected(), expected.as_slice());
    let mut captures = Vec::new();
    for target in map.selected() {
        let source = map.source(target).unwrap();
        let part = map.maps[&source].part(target).unwrap();
        let text = part.text.as_deref().unwrap();
        if target.selectors.is_empty() {
            captures.push(Capture {
                target: target.clone(),
                kind: CaptureKind::Element,
                media_type: "text/plain;charset=utf-8".into(),
                content: text.as_bytes().to_vec(),
            });
        } else {
            captures.extend(Capture::highlight(target.clone(), text).unwrap());
        }
    }
    let root = tempfile::tempdir().unwrap();
    let key = sealer();
    let access = || ClipAccess {
        root: root.path().into(),
        sealer: key.clone(),
        epoch: Arc::new(|| Some(9)),
    };
    let worker = Worker::spawn(Arc::new(|| {}));
    let request = Uuid::new_v4();
    let pull = Pull::new(request, captures).unwrap().for_graph("private");
    let records = output(
        worker
            .retain_parts(
                root.path().into(),
                pull,
                access(),
                9,
                StorageLimits::default(),
            )
            .unwrap(),
    )
    .into_iter()
    .collect::<Result<Vec<_>, _>>()
    .unwrap();
    assert_eq!(records.len(), 2);
    assert_ne!(records[0].id, records[1].id);
    let credit = "Approved quotation and data";
    let mut batch = Vec::new();
    // The shell collects replies in reverse. Preserve original selection order.
    for clip in records.iter().rev() {
        let approval = Approval {
            roots: clip.members.iter().map(|(_, key)| key.clone()).collect(),
            links: vec![],
            title: "Selection".into(),
            credit: Some(credit.into()),
        };
        let data = output(
            worker
                .prepare_selection(access(), 9, clip.id, approval, StorageLimits::default())
                .unwrap(),
        )
        .unwrap();
        batch.push((clip.members.clone(), data));
        output(
            worker
                .parts_attached(
                    access(),
                    9,
                    clip.id,
                    "private".into(),
                    StorageLimits::default(),
                )
                .unwrap(),
        )
        .unwrap();
    }
    let selection = crate::shell::combine_part_selections(batch, credit).unwrap();
    assert_eq!(selection.credit, credit);
    let shown: Vec<_> = selection
        .reading
        .parts
        .iter()
        .map(|p| p.text.as_deref().unwrap())
        .collect();
    assert_eq!(shown, ["🎻é", "7", "Last line"]);
    assert!(
        !serde_json::to_string(&selection)
            .unwrap()
            .contains("PRIVATE")
    );
    drop(map);
    retire(&worker);
    invited::exercise(&selection, true);

    let worker = Worker::spawn(Arc::new(|| {}));
    let index = output(
        worker
            .read_parts_index(access(), 9, StorageLimits::default())
            .unwrap(),
    )
    .unwrap();
    assert!(index.pending("private").is_empty());
    let set = &index.sets()[0];
    assert_eq!(set.id, request);
    assert_eq!(set.members.len(), expected.len());
    let mut returned = View::default();
    returned.install(a, html).unwrap();
    returned.install(b, sheet).unwrap();
    for (position, member) in set.members.iter().enumerate() {
        let target = index.show_in_source(member.id, &member.name).unwrap();
        assert_eq!(target, &expected[position]);
        assert_eq!(member.id, records[usize::from(position == 1)].id);
        let source = returned.source(target).unwrap();
        returned.reveal(source, target).unwrap();
        assert_eq!(returned.selected(), std::slice::from_ref(target));
        assert_eq!(
            index.clips_from_here(&target.edition.resource)[0].id,
            member.id
        );
    }
    retire(&worker);
}
