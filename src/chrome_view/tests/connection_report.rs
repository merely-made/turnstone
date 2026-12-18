// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::content::{ContentFacts, ContentLane, FetchedDocument};

#[test]
fn connection_report_follows_the_active_page_and_matches_inspector() {
    let mut app = App::test_stub();
    let url = "https://example.test/article?secret";
    app.update(Action::OpenAddress(url.into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    let request = app.content.active_fetch(member).unwrap();
    assert!(app.content.finish_fetch(member, request));
    let final_url = "https://user:secret@other.test:444/path?secret#secret";
    app.content.note_fetched(
        member,
        url.into(),
        FetchedDocument {
            bytes: vec![42; 10],
            body: "secret".into(),
            content_type: Some("text/html".into()),
            effective_url: Some(final_url.into()),
            acquired_at_ms: 1,
            http_response: Some(document_session_api::HttpDocumentResponse::new(
                final_url,
                [("Content-Security-Policy".into(), "secret".into())],
            )),
        },
        10,
    );
    app.content.note_live(
        member,
        Some(ContentFacts {
            engine: "genet.livery".into(),
            lane: ContentLane::Document,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    );

    let mut chrome = ChromeSurfaces::new();
    let sizes = [(0, 1024.0, 600.0)];
    chrome.sync(&app, &sizes);
    let (x, y) = toolbar_point(&chrome, "Connection report", 1024, 600);
    assert_eq!(
        chrome.click(0, x, y, 1024, 600),
        vec![ChromeIntent::MenuChanged]
    );
    chrome.sync(&app, &sizes);
    let expected = crate::inspector_view::inspector_sections(&app)
        .into_iter()
        .find(|section| section.title == "Connection report")
        .unwrap();
    assert_eq!(chrome.runner.state().connection_report, expected.rows);
    {
        let dom = chrome.dom.borrow();
        let report = dom.all_with_class(dom.document(), "chrome-menu")[0];
        let html = dom.outer_html(report);
        for fact in [
            "https://example.test",
            "https://other.test:444",
            "Origin change",
            "10 bytes",
            "Content-Security-Policy",
            "Page scripts",
            "Disabled",
        ] {
            assert!(html.contains(fact), "missing {fact}");
        }
        assert!(!html.contains("secret"));
    }
    app.update(Action::OpenAddress("https://next.test/".into()));
    chrome.sync(&app, &sizes);
    assert!(!chrome.has_menu());
    assert!(chrome.runner.state().connection_report.is_empty());
}

#[test]
fn connection_report_on_a_narrow_bar_opens_from_panes_and_can_be_dismissed() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/".into()));
    let mut chrome = ChromeSurfaces::new();
    let sizes = [(0, 360.0, 600.0)];
    chrome.sync(&app, &sizes);
    for control in ["Panes", "Connection report"] {
        let (x, y) = toolbar_point(&chrome, control, 360, 600);
        assert_eq!(
            chrome.click(0, x, y, 360, 600),
            vec![ChromeIntent::MenuChanged]
        );
    }
    chrome.sync(&app, &sizes);
    assert_eq!(
        chrome.runner.state().menu,
        Some(ChromeMenu::ConnectionReport)
    );
    assert!(chrome.menu_key("escape").is_some());
    assert!(!chrome.has_menu());
}
