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
    let internal = address(PAGE, "ab12cd", "notes").unwrap();
    assert!(
        internal.starts_with("mere://kept-copy/ab12cd?address="),
        "{internal}"
    );
    assert!(internal.ends_with("&domain=notes"), "{internal}");
    assert_eq!(
        parse_address(&internal).unwrap(),
        Some(Target {
            address: PAGE.into(),
            version: "ab12cd".into(),
            domain: "notes".into()
        })
    );
    // Another version, page or graph is another address.
    assert_ne!(internal, address(PAGE, "ff00", "notes").unwrap());
    assert_ne!(
        internal,
        address("https://old.example/other", "ab12cd", "notes").unwrap()
    );
    assert_ne!(internal, address(PAGE, "ab12cd", "other").unwrap());
}

#[test]
fn the_old_one_pair_form_a_missing_or_empty_domain_and_pairs_out_of_order_are_refused() {
    let page = "https%3A%2F%2Fa.test";
    for bad in [
        format!("mere://kept-copy/ab12?address={page}"),
        format!("mere://kept-copy/ab12?address={page}&domain="),
        format!("mere://kept-copy/ab12?domain=notes&address={page}"),
        format!("mere://kept-copy/ab12?address={page}&domain=notes&domain=notes"),
        format!("mere://kept-copy/ab12?address={page}&domain=notes&extra=1"),
        "mere://kept-copy/ab12?domain=notes".to_owned(),
    ] {
        assert!(parse_address(&bad).is_err(), "{bad}");
    }
    assert!(address(PAGE, "ab12cd", "").is_err());
    assert!(address(PAGE, "ab12cd", "  ").is_err());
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
        "mere://kept-copy/ab/12?address=https://a.test&domain=notes",
        "mere://kept-copy/ab12?address=https://a.test&domain=notes#frag",
        "mere://kept-copy/ab%2012?address=https://a.test&domain=notes",
    ] {
        assert!(parse_address(bad).is_err(), "{bad}");
    }
    assert!(address("  ", "ab12", "notes").is_err());
    assert!(address(PAGE, "", "notes").is_err());
    assert!(address(PAGE, "not hex!", "notes").is_err());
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
    assert!(held.get("mere://kept-copy/none?address=x&domain=notes").is_none());
    let mut broken = copy("x");
    broken.version = String::new();
    assert!(held.hold(broken).is_err());
}

#[test]
fn a_held_copy_shows_its_title_its_page_address_and_its_text_and_names_no_fetch() {
    let internal = address(PAGE, "ab12cd", "notes").unwrap();
    let doc = document(&internal, Shown::Copy(&copy("The kept words.")));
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
    let doc = document(
        &address(PAGE, "ab12cd", "notes").unwrap(),
        Shown::Copy(&untitled),
    );
    assert_eq!(doc.title.as_deref(), Some(PAGE));
}

fn lines(doc: &inker::EngineDocument) -> Vec<String> {
    doc.blocks
        .iter()
        .filter_map(|block| match block {
            inker::Block::Paragraph { spans } => match spans.as_slice() {
                [inker::InlineSpan::Text(text)] => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn unread_document(unread: &Unread) -> inker::EngineDocument {
    document(
        &address(PAGE, "ab12cd", "notes").unwrap(),
        Shown::Unread(unread),
    )
}

#[test]
fn an_unreached_resident_is_said_with_its_reason_on_its_own_line() {
    let doc = unread_document(&Unread::Unreached("notes: no route".into()));
    assert_eq!(
        lines(&doc),
        vec![
            format!("Kept copy of {PAGE}"),
            "The resident that kept this page could not be reached. Reload to try again.".into(),
            "notes: no route".into(),
        ]
    );
    assert_eq!(doc.title.as_deref(), Some(PAGE));
    assert_eq!(doc.provenance.source_label.as_deref(), Some(PAGE));
    let shown = format!("{:?}", doc.blocks);
    assert!(shown.contains("Open original address"), "{shown}");
    assert!(!shown.contains("not loaded"), "{shown}");
}

#[test]
fn a_version_the_resident_no_longer_holds_is_said_and_the_read_limit_is_added_when_it_cut_the_answer()
{
    let gone = "The resident no longer holds this version of the page. Search kept pages to open what it holds now.";
    let limit = "The resident's read limit excluded some kept material.";
    let plain = lines(&unread_document(&Unread::Missing { partial: false }));
    assert_eq!(plain, vec![format!("Kept copy of {PAGE}"), gone.to_owned()]);
    let cut = lines(&unread_document(&Unread::Missing { partial: true }));
    assert_eq!(
        cut,
        vec![format!("Kept copy of {PAGE}"), gone.to_owned(), limit.to_owned()]
    );
}

#[test]
fn a_read_that_comes_back_is_held_and_one_that_fails_is_remembered() {
    let mut held = KeptCopies::default();
    let internal = address(PAGE, "ab12cd", "notes").unwrap();
    held.settle(&internal, Err(Unread::Missing { partial: false }));
    assert_eq!(held.unread(&internal), Some(&Unread::Missing { partial: false }));
    assert!(held.get(&internal).is_none());
    // A later read that succeeds holds the text and drops the reason.
    held.settle(&internal, Ok(copy("again")));
    assert_eq!(held.get(&internal).unwrap().text, "again");
    assert!(held.unread(&internal).is_none());
}

#[test]
fn a_copy_that_belongs_at_another_address_is_never_held_there() {
    let mut held = KeptCopies::default();
    let internal = address(PAGE, "ab12cd", "notes").unwrap();
    let mut other = copy("words");
    other.domain = "elsewhere".into();
    held.settle(&internal, Ok(other));
    assert!(held.get(&internal).is_none());
    assert!(matches!(held.unread(&internal), Some(Unread::Unreached(_))));
}

#[test]
fn one_read_runs_for_an_address_however_many_tiles_wait_and_a_spawn_after_it_asks_again() {
    let mut held = KeptCopies::default();
    let internal = address(PAGE, "ab12cd", "notes").unwrap();
    let (first, second) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    assert!(held.wait(&internal, first), "the first spawn starts the read");
    assert!(!held.wait(&internal, second), "the second starts none");
    assert!(!held.wait(&internal, first), "nor does the same tile again");
    // The read fails: both tiles are owed the reason once.
    held.settle(&internal, Err(Unread::Missing { partial: true }));
    assert_eq!(held.finish(&internal), vec![first, second]);
    assert_eq!(
        held.serve(&internal, first),
        Some(&Unread::Missing { partial: true })
    );
    assert_eq!(held.serve(&internal, first), None, "shown once");
    assert!(held.serve(&internal, second).is_some());
    // A reload spawns the first tile again: nothing is held and nothing is
    // owed, so it reads again and the old reason goes.
    assert!(held.unread(&internal).is_some());
    assert!(held.wait(&internal, first));
    assert!(held.unread(&internal).is_none());
}

#[test]
fn a_read_that_succeeds_owes_no_reason_and_leaves_the_text_held() {
    let mut held = KeptCopies::default();
    let internal = address(PAGE, "ab12cd", "notes").unwrap();
    let node = uuid::Uuid::new_v4();
    assert!(held.wait(&internal, node));
    held.settle(&internal, Ok(copy("words")));
    assert_eq!(held.finish(&internal), vec![node]);
    assert_eq!(held.serve(&internal, node), None);
    assert_eq!(held.get(&internal).unwrap().text, "words");
}
