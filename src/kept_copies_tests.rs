// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

const PAGE: &str = "https://old.example/notes?x=1&y=2";

fn copy(text: &str) -> KeptCopy {
    KeptCopy {
        address: PAGE.into(),
        title: Some("Old notes".into()),
        version: "ab12cd".into(),
        text: text.into(),
        domain: "notes".into(),
    }
}

#[test]
fn a_kept_copy_address_names_the_page_and_version_and_round_trips() {
    let internal = address(PAGE, "ab12cd").unwrap();
    assert!(
        internal.starts_with("mere://kept-copy/ab12cd?address="),
        "{internal}"
    );
    assert_eq!(
        parse_address(&internal).unwrap(),
        Some(Target {
            address: PAGE.into(),
            version: "ab12cd".into()
        })
    );
    // Another version or another page is another address.
    assert_ne!(internal, address(PAGE, "ff00").unwrap());
    assert_ne!(
        internal,
        address("https://old.example/other", "ab12cd").unwrap()
    );
}

#[test]
fn other_addresses_are_not_kept_copies_and_malformed_ones_are_refused() {
    assert_eq!(parse_address(PAGE).unwrap(), None);
    assert_eq!(parse_address("mere://saved-source/x").unwrap(), None);
    for bad in [
        "mere://kept-copy",
        "mere://kept-copy/",
        "mere://kept-copy/ab12",
        "mere://kept-copy/ab12?other=1",
        "mere://kept-copy/ab12?address=https://a.test&address=https://b.test",
        "mere://kept-copy/ab/12?address=https://a.test",
        "mere://kept-copy/ab12?address=https://a.test#frag",
        "mere://kept-copy/ab%2012?address=https://a.test",
    ] {
        assert!(parse_address(bad).is_err(), "{bad}");
    }
    assert!(address("  ", "ab12").is_err());
    assert!(address(PAGE, "").is_err());
    assert!(address(PAGE, "not hex!").is_err());
}

#[test]
fn the_same_page_and_version_is_held_once_and_found_by_its_address() {
    let mut held = KeptCopies::default();
    let first = held.hold(copy("one")).unwrap();
    let second = held.hold(copy("one")).unwrap();
    assert_eq!(first, second);
    assert_eq!(held.get(&first).unwrap().text, "one");
    let mut other = copy("two");
    other.version = "ff00".into();
    let third = held.hold(other).unwrap();
    assert_ne!(first, third);
    assert!(held.get(&first).is_some() && held.get(&third).is_some());
    assert!(held.get("mere://kept-copy/none?address=x").is_none());
    let mut broken = copy("x");
    broken.version = String::new();
    assert!(held.hold(broken).is_err());
}

#[test]
fn a_held_copy_shows_its_title_its_page_address_and_its_text_and_names_no_fetch() {
    let internal = address(PAGE, "ab12cd").unwrap();
    let doc = document(&internal, Some(&copy("The kept words.")));
    assert_eq!(doc.address, internal);
    assert_eq!(doc.title.as_deref(), Some("Old notes"));
    assert_eq!(doc.provenance.source_kind.as_deref(), Some(ENGINE_ID));
    assert_eq!(
        doc.provenance.canonical_uri.as_deref(),
        Some(internal.as_str())
    );
    assert_eq!(doc.provenance.fetched_at, None);
    let shown = format!("{:?}", doc.blocks);
    for part in ["Old notes", PAGE, "The kept words."] {
        assert!(shown.contains(part), "{part}: {shown}");
    }
}

#[test]
fn a_copy_without_a_title_is_headed_by_its_page_address() {
    let mut untitled = copy("words");
    untitled.title = None;
    let doc = document(&address(PAGE, "ab12cd").unwrap(), Some(&untitled));
    assert_eq!(doc.title.as_deref(), Some(PAGE));
}

#[test]
fn a_copy_that_is_not_held_is_one_plain_line() {
    let internal = address(PAGE, "ab12cd").unwrap();
    let doc = document(&internal, None);
    assert_eq!(
        doc.blocks,
        vec![inker::Block::Paragraph {
            spans: vec![inker::InlineSpan::Text(
                "This kept copy is not loaded. Search kept pages to open it again.".into()
            )]
        }]
    );
    assert_eq!(doc.title, None);
    assert_eq!(doc.provenance.source_label, None);
}
