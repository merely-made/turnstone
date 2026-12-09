// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::saved_sources::{Key, Target};

const HEX: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn saved_target() -> Target {
    Target {
        key: Key {
            session: crate::panes::SessionId::new(),
            graph: crate::panes::GraphId::new(),
            node: uuid::Uuid::new_v4(),
            annotation_manifest: format!("sealed-v1:blake3:{HEX}"),
        },
        text_hash: eidetic::Hash::of(b"retained words").to_string(),
        selector: None,
    }
}

fn pane_for(target: &Target, node_id: uuid::Uuid) -> InspectorPane {
    let stored = crate::saved_sources::address(target).unwrap();
    let chip = crate::provenance_chip::ProvenanceChip::saved(
        "Harbor notes",
        target,
        Some("https://harbor.test/notes"),
        None,
        &jiff::tz::TimeZone::UTC,
    );
    let mut pane = InspectorPane::new();
    pane.runner.update(|state| {
        state.sections = vec![InspectorSection {
            title: "Node".into(),
            rows: vec![
                ("Title".into(), "Harbor notes".into()),
                ("URL".into(), stored.clone()),
                ("Node id".into(), node_id.to_string()),
            ],
        }];
        state.provenance = Some(chip);
        state.viewport_w = 400.0;
        state.viewport_h = 600.0;
    });
    pane
}

fn page(pane: &InspectorPane) -> String {
    let dom = pane.dom.borrow();
    dom.outer_html(dom.document())
}

fn press(pane: &mut InspectorPane, label: &str) -> Vec<InspectorIntent> {
    pane.scene(400, 600, 1.0);
    let (x, y) = pane
        .selector_point(
            &taproot::Selector::role("button")
                .containing(label)
                .on_surface("inspector"),
        )
        .unwrap()
        .unwrap_or_else(|| panic!("{label} must be visible"));
    pane.click(x, y, 400, 600)
}

#[test]
fn ids_and_digests_stay_out_of_the_pane_until_evidence_is_opened() {
    let target = saved_target();
    let node_id = uuid::Uuid::new_v4();
    let stored = crate::saved_sources::address(&target).unwrap();
    let mut pane = pane_for(&target, node_id);
    pane.scene(400, 600, 1.0);
    let closed = page(&pane);
    assert!(closed.contains("Harbor notes · harbor.test"));
    assert!(closed.contains("Sealed"));
    assert!(closed.contains("Evidence &amp; Digests") || closed.contains("Evidence & Digests"));
    for raw in [
        HEX,
        stored.as_str(),
        &node_id.to_string()[..],
        "mere://saved-source",
    ] {
        assert!(!closed.contains(raw), "the closed pane shows {raw}");
    }
    {
        let dom = pane.dom.borrow();
        assert_eq!(
            dom.all_with_class(dom.document(), "detail-row").len(),
            1,
            "only the readable Title row stays in the detail rows"
        );
        assert!(closed.contains("aria-expanded=\"false\""));
    }

    assert!(press(&mut pane, "Evidence & Digests").is_empty());
    let open = page(&pane);
    for raw in [HEX, stored.as_str(), &node_id.to_string()[..]] {
        assert!(open.contains(raw), "the opened disclosure lacks {raw}");
    }
    assert!(open.contains("Node · Node id"));
    assert_eq!(
        open.matches(stored.as_str()).count(),
        1,
        "the saved address is disclosed once, not again as the URL row"
    );

    assert!(press(&mut pane, "Evidence & Digests").is_empty());
    assert!(
        !page(&pane).contains(HEX),
        "closing hides the evidence again"
    );
}

#[test]
fn copy_citation_carries_the_stored_address_unchanged() {
    let target = saved_target();
    let stored = crate::saved_sources::address(&target).unwrap();
    let mut pane = pane_for(&target, uuid::Uuid::new_v4());
    assert_eq!(
        press(&mut pane, "Copy citation"),
        vec![InspectorIntent::CopyCitation { text: stored }]
    );
}

#[test]
fn an_ordinary_page_keeps_its_address_and_only_its_id_is_evidence() {
    let node_id = uuid::Uuid::new_v4();
    let mut pane = InspectorPane::new();
    pane.runner.update(|state| {
        state.sections = vec![InspectorSection {
            title: "Node".into(),
            rows: vec![
                ("URL".into(), "https://example.test/".into()),
                ("Node id".into(), node_id.to_string()),
            ],
        }];
        state.viewport_w = 400.0;
        state.viewport_h = 600.0;
    });
    pane.scene(400, 600, 1.0);
    let closed = page(&pane);
    assert!(closed.contains("https://example.test/"));
    assert!(!closed.contains(&node_id.to_string()));
    assert!(!closed.contains("Copy citation"));
    press(&mut pane, "Evidence & Digests");
    assert!(page(&pane).contains(&node_id.to_string()));
}
