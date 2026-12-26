use super::*;

fn go(
    app: &mut crate::app::App,
    source: uuid::Uuid,
    from_knot: bool,
    url: String,
    cause: pelt_core::PeltNavigationCause,
) -> Option<Action> {
    let link = ContentLink {
        source,
        url,
        asker: Default::default(),
    };
    content_navigation(app, link, from_knot, cause)
}

#[test]
fn knot_saved_passage_opens_existing_reader_while_ordinary_links_peek() {
    let mut app = crate::app::App::test_stub();
    let pane = app.default_graph_pane();
    let reference = "https://reference.test/";
    app.update(Action::OpenAddress("file:///research.djot".into()));
    let note = app.graph_pane_focused_member(pane).unwrap();
    let mut passage = crate::saved_sources::Target {
        key: crate::saved_sources::Key {
            session: app.session_id,
            graph: app.graph_for_pane(pane).unwrap(),
            node: uuid::Uuid::new_v4(),
            annotation_manifest: format!("sealed-v1:{}", eidetic::Hash::of(b"capture")),
        },
        text_hash: eidetic::Hash::of(b"one passage").to_string(),
        selector: Some(crate::saved_sources::Selector { start: 0, end: 3 }),
    };
    let exact = crate::saved_sources::address(&passage).unwrap();
    passage.selector = None;
    let whole = crate::saved_sources::address(&passage).unwrap();
    app.with_graph_pane(pane, |canvas| {
        for address in [exact.as_str(), whole.as_str(), reference] {
            canvas.open_member_as_new_node(Some(note), address);
        }
    })
    .unwrap();

    let link = || pelt_core::PeltNavigationCause::Link {
        modifiers: Default::default(),
    };
    let action = go(&mut app, note, true, exact.clone(), link());
    assert!(matches!(&action, Some(Action::OpenAddress(url)) if url == &exact));
    assert!(app.reading.cards.peek.is_none());
    app.update(action.unwrap());
    assert!(app.take_events().iter().any(|event| matches!(event,
        crate::observe::AppEvent::AffordanceUnavailable { what: "saved-source", target }
        if target == "This saved source is not attached in the current session"
    )));

    for (from_knot, address) in [
        (true, reference),
        (true, whole.as_str()),
        (false, exact.as_str()),
    ] {
        assert!(go(&mut app, note, from_knot, address.into(), link()).is_none());
        assert_eq!(
            app.reading
                .cards
                .peek
                .as_ref()
                .map(|target| target.address.as_str()),
            Some(address)
        );
    }
    let modified = || pelt_core::PeltNavigationCause::Link {
        modifiers: SessionModifiers {
            control: true,
            ..Default::default()
        },
    };
    for address in [&exact, &whole] {
        let action = go(&mut app, note, true, address.clone(), modified());
        assert!(matches!(&action, Some(Action::OpenAddress(url)) if url == address));
        app.update(action.unwrap());
        assert!(app.take_events().iter().any(|event| matches!(
            event,
            crate::observe::AppEvent::AffordanceUnavailable {
                what: "saved-source",
                ..
            }
        )));
    }
    assert!(
        matches!(go(&mut app, note, true, reference.into(), modified()),
        Some(Action::FollowContentLink { source, new_surface: true, .. }) if source == note)
    );
    assert!(
        matches!(go(&mut app, note, true, "https://new.test/".into(), link()),
        Some(Action::FollowContentLink { source, new_surface: false, .. }) if source == note)
    );
    assert!(
        matches!(go(&mut app, note, true, "https://form.test/".into(), pelt_core::PeltNavigationCause::FormGet),
        Some(Action::OpenFormAnswer { url, .. }) if url == "https://form.test/")
    );
}

#[test]
fn modified_web_links_keep_or_open_but_never_launch_privileged_targets() {
    let mut app = crate::app::App::test_stub();
    let source = uuid::Uuid::new_v4();
    let link = |shift, control| pelt_core::PeltNavigationCause::Link {
        modifiers: inker::SessionModifiers {
            shift,
            control,
            ..Default::default()
        },
    };
    let url = "https://example.test/page";
    assert!(
        matches!(go(&mut app, source, false, url.into(), link(true,false)),
        Some(Action::KeepLink { source: node, .. }) if node == source)
    );
    assert!(matches!(
        go(&mut app, source, false, url.into(), link(false, true)),
        Some(Action::FollowContentLink {
            new_surface: true,
            ..
        })
    ));
    for url in [
        "file:///private",
        "javascript:alert(1)",
        "mere://saved-source/x",
        "https://user:pass@test/",
    ] {
        assert!(!crate::shell::hosted::web_link(url));
    }
}
