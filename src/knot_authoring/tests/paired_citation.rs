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
    let handle = note.research_clip_handle().unwrap();
    let ticket = Ticket::new(11234, 100);
    let browser = Ticket::parse(&ticket.code(), 101).unwrap();
    let text = "dragonflies Δ 🪶";
    let edition = Edition::new(
        "reading",
        "https://example.test/article",
        "rev2",
        "supplied",
    );
    let mut target = Target::part(&edition, "para3");
    target.inclusion = vec!["second".into()];
    target.selectors.push(Selector::Text {
        unit: "utf16".into(),
        start: 9,
        end: 9 + text.encode_utf16().count() as u64,
        quote: text.into(),
        prefix: String::new(),
        suffix: String::new(),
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
    assert!(handle.same_admission(&note.research_clip_handle().unwrap()));
    handle
        .insert(proposal.into_document_clip().unwrap())
        .unwrap();
    wait_for_clip_status(&handle, KnotClipStatus::Saved);
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains(text));
    let reopened = open();
    assert!(!handle.same_admission(&reopened.research_clip_handle().unwrap()));
    let context = knot::KnotClipCitationIndex::new(&evidence)
        .citations(&address, &saved)
        .unwrap();
    assert_eq!(context.len(), 1);
    let citation = &context[0].citation;
    assert_eq!(citation.source_url, exact.target.edition.resource);
    assert_eq!(citation.evidence.len(), 1);
    assert!(!citation.selectors.is_empty());
}
