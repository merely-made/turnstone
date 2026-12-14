// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::BTreeMap;

use graphshell_host::goal_surface::Origin;

use super::*;

const PAGE: &str = "https://old.example/notes";

fn page(url: &str, current: &str, versions: &[(&str, &str)]) -> RetainedPage {
    RetainedPage {
        origin: Origin::PageText,
        url: url.into(),
        title: Some("Old notes".into()),
        current: current.into(),
        versions: versions
            .iter()
            .map(|(version, text)| ((*version).to_owned(), (*text).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn held() -> Vec<RetainedPage> {
    vec![
        page("https://other.example/", "ff", &[("ff", "other words")]),
        page(PAGE, "cd34", &[("ab12", "older words"), ("cd34", "newer words")]),
    ]
}

#[test]
fn the_current_version_of_the_page_is_found() {
    let copy = pick(&held(), false, PAGE, "cd34", "notes").unwrap();
    assert_eq!(
        copy,
        KeptCopy {
            address: PAGE.into(),
            title: Some("Old notes".into()),
            version: "cd34".into(),
            text: "newer words".into(),
            domain: "notes".into(),
        }
    );
}

#[test]
fn an_older_held_version_is_found_with_its_own_text() {
    let copy = pick(&held(), false, PAGE, "ab12", "notes").unwrap();
    assert_eq!(copy.version, "ab12");
    assert_eq!(copy.text, "older words");
}

#[test]
fn a_page_the_resident_does_not_hold_is_missing() {
    assert_eq!(
        pick(&held(), false, "https://gone.example/", "ab12", "notes"),
        Err(Unread::Missing { partial: false })
    );
    assert_eq!(
        pick(&Vec::<RetainedPage>::new(), false, PAGE, "ab12", "notes"),
        Err(Unread::Missing { partial: false })
    );
}

#[test]
fn a_version_the_page_no_longer_holds_is_missing() {
    assert_eq!(
        pick(&held(), false, PAGE, "ee99", "notes"),
        Err(Unread::Missing { partial: false })
    );
    // Another page's version does not count for this page.
    assert_eq!(
        pick(&held(), false, PAGE, "ff", "notes"),
        Err(Unread::Missing { partial: false })
    );
}

#[test]
fn the_read_limit_flag_rides_on_a_missing_answer_and_not_on_a_found_one() {
    assert_eq!(
        pick(&held(), true, PAGE, "ee99", "notes"),
        Err(Unread::Missing { partial: true })
    );
    assert!(pick(&held(), true, PAGE, "ab12", "notes").is_ok());
}

#[test]
fn a_reply_with_no_pages_holds_nothing_for_the_page() {
    let reply = kept::reply_of(chirograph::RetainedKeeping::On, None);
    // Keeping on, but no pages in the reply.
    assert_eq!(
        settle(&reply, PAGE, "ab12", "notes"),
        Err(Unread::Missing { partial: false })
    );
}
