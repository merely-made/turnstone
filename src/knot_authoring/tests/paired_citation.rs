use super::*;
use crate::document_parts::citation::{Citation, pairing::Ticket};
use chirograph::document::{Edition, Selector, Target};

#[test]
fn reviewed_browser_quote_uses_the_open_knot_admission_and_reopens_offline() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("notes");
    fs::create_dir(&root).unwrap();
    let evidence = temp.path().join("evidence");
    let path = root.join("observations.djot");
    fs::write(&path, "# Field notes\n").unwrap();
    let address = file_address(&path);
    let (hub, _) = KnotHub::host(
        HostedKnot::Directory { root },
        None,
        Some(HostedEvidence {
            root: evidence.clone(),
            max_artifact_bytes: 65536,
        }),
        65536,
        Arc::new(|| {}),
    )
    .unwrap();
    let open = || {
        KnotDocumentSession::new(
            hub.clone(),
            hub.open(&address).unwrap(),
            (900, 600),
            false,
            false,
            false,
        )
    };
    let note = open();
    let offer = || note.pair_admission(&address).unwrap();
    let ticket = Ticket::new(11234, 100);
    let browser = Ticket::parse(&ticket.code(), 101).unwrap();
    let text = "dragonflies Δ 🪶";
    let mut edition = Edition::new(
        "reading",
        "https://example.test/article",
        "rev2",
        "supplied",
    );
    edition.representation = "observed".into();
    edition.generation = Some(47);
    let mut target = Target::part(&edition, "para3");
    target.inclusion = vec!["embed:second".into(), "transclusion:β".into()];
    target.selectors.push(Selector::Text {
        unit: "utf16".into(),
        start: 9,
        end: 9 + text.encode_utf16().count() as u64,
        quote: text.into(),
        prefix: "morning: ".into(),
        suffix: " at dawn".into(),
    });
    let exact = Citation {
        target,
        text: text.into(),
    };
    let proposal = ticket
        .open(browser.seal(&exact).unwrap().as_bytes(), 102)
        .unwrap();
    assert_eq!(proposal, exact);
    assert_eq!(fs::read_to_string(&path).unwrap(), "# Field notes\n");
    // Reopening the very same note and edition still replaces the editor admission.
    let replacement = open().pair_admission(&address).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    for (expected, current, accepted, ends) in [
        ("Insertion declined", Some(offer()), false, deadline),
        (
            "Pairing expired or note changed",
            Some(offer()),
            true,
            Instant::now(),
        ),
        (
            "Pairing expired or note changed",
            Some(replacement),
            true,
            deadline,
        ),
        ("Pairing expired or note changed", None, true, deadline),
    ] {
        let result = offer().review(current.as_ref(), accepted, ends, proposal.clone());
        assert_eq!(result.err().as_deref(), Some(expected));
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Field notes\n");
    }

    let handle = offer()
        .review(Some(&offer()), true, deadline, proposal)
        .unwrap();
    wait_for_clip_status(&handle, KnotClipStatus::Saved);
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains(text));
    let mut reopened = open();
    assert!(!handle.same_admission(&reopened.research_clip_handle().unwrap()));
    let context = knot::KnotClipCitationIndex::new(&evidence)
        .citations(&address, &saved)
        .unwrap();
    assert_eq!(context.len(), 1);
    let citation = &context[0].citation;
    assert_eq!(citation.source_url, exact.target.edition.resource);
    assert_eq!(citation.evidence.len(), 1);
    assert_eq!(Citation::from_knot(citation).unwrap(), Some(exact.clone()));
    assert!(
        citation.evidence[0]
            .canonical_uri
            .starts_with("urn:turnstone:selection:v1:")
    );
    let viewed = exact.review();
    for expected in [
        "utf16",
        "This use: embed:second",
        "transclusion:β",
        "observation 47",
    ] {
        assert!(viewed.contains(expected));
    }
    use super::research_note_revision_grant_and_citation_control_refuse_cases::click_citation;
    for (class, key) in [
        ("knot-quote-wire", "exact-quote-1"),
        ("knot-quote-reverse", "exact-quote-source"),
    ] {
        let button = taproot::Selector::class(class).with_attr("data-key", key);
        assert!(matches!(
            click_citation(&mut reopened, &button),
            SessionClick::Handled
        ));
    }
    assert_eq!(reopened.take_part_citation(), Some(exact.clone()));
    assert!(reopened.take_part_citation().is_none());

    let mut changed = citation.clone();
    changed.source_url.push_str("/other");
    assert!(Citation::from_knot(&changed).is_err());
    let mut changed = citation.clone();
    changed.evidence[0].canonical_uri.push('a');
    assert!(Citation::from_knot(&changed).is_err());
    let mut changed = citation.clone();
    let chirograph::KnotClipSelectorV1::TextQuote { exact: altered, .. } =
        &mut changed.selectors[1]
    else {
        panic!("missing text quote")
    };
    *altered = altered.replace("dragonflies", "dragonflieS");
    assert!(Citation::from_knot(&changed).is_err());
    let mut changed = citation.clone();
    changed.evidence[0].canonical_uri =
        format!("urn:turnstone:selection:{}", blake3::hash(b"not a target"));
    assert_eq!(Citation::from_knot(&changed).unwrap(), None);
}
