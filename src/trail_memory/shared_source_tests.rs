use super::custody_test_fixture::custody;
use super::*;
use crate::content::FetchedDocument;
use eidetic::MemoryBackend;
use std::collections::BTreeMap;

fn captured(
    store: &mut dyn Store,
    url: &str,
    edition: Option<&PeerAssets>,
) -> (CaptureRequest, StoredSourceDocument) {
    let body = "<html><main><h1>Kestrel</h1><p>A small falcon.</p></main></html>";
    let document = FetchedDocument {
        bytes: body.as_bytes().to_vec(),
        body: body.into(),
        content_type: Some("text/html; charset=utf-8".into()),
        effective_url: Some(url.into()),
        http_response: None,
        acquired_at_ms: 1_700_000_123_456,
    };
    let request = CaptureRequest {
        id: Uuid::new_v4(),
        session: SessionId::new(),
        graph: GraphId::new(),
        node: Uuid::new_v4(),
        url: url.into(),
        source: Some(SourceIdentity::of(&document)),
        keep: true,
    };
    let sealer = custody().sealer;
    if edition.is_some() {
        peer_edition::keep(store, sealer.as_ref(), &request, edition).unwrap();
    }
    let stored =
        sealed_capture::capture_request(store, sealer.as_ref(), &request, Some(&document)).unwrap();
    (request, stored)
}

#[test]
fn a_saved_source_reads_the_same_on_another_device() {
    let sealer = custody().sealer;
    let (mut here, mut there) = (MemoryBackend::new(), MemoryBackend::new());
    let (request, stored) = captured(&mut here, "https://saved.test/kestrel", None);
    let annotation = &stored.annotation_manifest;
    let packed = pack(&mut here, sealer.as_ref(), &request, &stored).unwrap();
    let (session, page) = (SessionId::new(), (GraphId::new(), request.node));
    let mut accept = |annotation: &str, packed: &[u8]| {
        keep(
            &mut there,
            sealer.as_ref(),
            session,
            annotation,
            packed,
            &[page],
        )
    };
    let other = eidetic::ManifestId::of_blob(b"another");
    accept(&format!("{}{other}", sealed::SEALED_TAG), &packed).unwrap_err();
    accept(annotation, &packed[..packed.len() - 1]).unwrap_err();
    let mut altered = packed.clone();
    *altered.last_mut().unwrap() ^= 1;
    accept(annotation, &altered).unwrap_err();

    let arrived = accept(annotation, &packed).unwrap();
    assert!(accept(annotation, &packed).unwrap().is_empty());
    let [(accepted, held)] = arrived.as_slice() else {
        panic!("one page names it")
    };
    assert_eq!(*held, stored);
    assert_eq!(accepted.id, arrival_id(session, request.node, annotation));
    assert_eq!((accepted.session, accepted.graph), (session, page.0));
    let receipts = sealed_capture::receipts(&mut there, sealer.as_ref()).unwrap();
    assert!(matches!(&receipts[..], [receipt] if receipt.saved && receipt.request == *accepted));
    let admission = |request: &CaptureRequest| crate::saved_sources::Admission {
        key: crate::saved_sources::Key {
            session: request.session,
            graph: request.graph,
            node: request.node,
            annotation_manifest: annotation.clone(),
        },
        occurrence: 0,
        title: "Kestrel".into(),
        url: request.url.clone(),
        error: None,
    };
    let ours = sealed_capture::content(&mut here, sealer.as_ref(), &admission(&request)).unwrap();
    let theirs =
        sealed_capture::content(&mut there, sealer.as_ref(), &admission(accepted)).unwrap();
    assert!(theirs.text.contains("A small falcon."));
    assert_eq!((ours.text, ours.origin), (theirs.text, theirs.origin));

    let again = pack(&mut there, sealer.as_ref(), accepted, held).unwrap();
    assert_eq!(again, packed, "either device can hand it on");
}

#[test]
fn a_kept_edition_brings_its_pictures_along() {
    let sealer = custody().sealer;
    let (mut here, mut there) = (MemoryBackend::new(), MemoryBackend::new());
    let url = "ipfs://bafkreigh2akiscaildcqabsyg3dfr6chu3fgpregiymsck7e7aqa4s52zy/kestrel";
    let edition = PeerAssets {
        document_url: url.into(),
        resources: BTreeMap::from([
            (format!("{url}/one.png"), vec![1; 300]),
            (format!("{url}/two.png"), Vec::new()),
        ]),
    };
    assert!(fetch::peer::is_address(url));
    let (request, stored) = captured(&mut here, url, Some(&edition));
    let packed = pack(&mut here, sealer.as_ref(), &request, &stored).unwrap();
    let pages = [(GraphId::new(), request.node)];
    let annotation = &stored.annotation_manifest;
    keep(
        &mut there,
        sealer.as_ref(),
        SessionId::new(),
        annotation,
        &packed,
        &pages,
    )
    .unwrap();
    let source = request.source.unwrap();
    let raw = pollster::block_on(sealed::load::<OpaqueBlob>(
        &mut there,
        sealer.as_ref(),
        sealed::parse_id(&source.hash).unwrap(),
    ))
    .unwrap();
    let replay = peer_edition::read(
        &mut there,
        sealer.as_ref(),
        &source.hash,
        url,
        source.acquired_at_ms,
        raw.0,
    )
    .unwrap();
    assert_eq!(*replay.assets, edition);
}
