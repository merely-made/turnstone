use super::*;
use crate::action::FetchedPage;
use crate::reading_view::ReadingState;

const PAGE: &str = "https://example.test/page";

fn open(address: &str) -> (App, ReadTarget) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress(address.into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(member));
    let target = ReadTarget::primary(app.active_pane.unwrap(), member);
    (app, target)
}

fn view_source(app: &mut App) -> ReadTarget {
    let effects = app.update(Action::ViewSource);
    assert!(effects.contains(&Effect::SaveReadingPreferences));
    app.focused_read_target().unwrap()
}

fn document(text: &str) -> FetchedDocument {
    FetchedDocument {
        bytes: text.as_bytes().to_vec(),
        content_type: Some("text/html".into()),
        body: text.into(),
        effective_url: None,
        http_response: None,
        acquired_at_ms: 1_700_000_000_000,
    }
}

fn hold(app: &mut App, member: Uuid, address: &str, text: &str) {
    app.content
        .note_fetched(member, address.into(), document(text), text.len());
}

fn note(state: SourceState<'_>) -> String {
    match state {
        SourceState::Note(note) => note,
        other => panic!("expected a note, found {other:?}"),
    }
}

#[test]
fn the_source_opens_beside_its_page_and_only_once() {
    let (mut app, page) = open(PAGE);
    app.update(Action::OpenAddress("https://example.test/other".into()));
    let other = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(other));
    app.update(Action::WorkbenchActivate(page.id()));
    let pages = app.graph_runtimes.graph().node_count();

    let source = view_source(&mut app);
    assert!(app.is_source(source));
    assert_eq!((source.pane, source.member), (page.pane, page.member));
    assert_eq!(app.shown_content(source), source.id());
    assert_eq!(app.shown_content(page), page.member);
    let tabs = app.active_workbench().unwrap().open_members();
    let at = |id: Uuid| tabs.iter().position(|tab| *tab == id).unwrap();
    assert_eq!(at(source.id()), at(page.id()) + 1);

    app.update(Action::ViewSource);
    assert_eq!(app.focused_read_target(), Some(source));
    app.update(Action::WorkbenchActivate(page.id()));
    assert_eq!(view_source(&mut app), source);
    assert_eq!(app.active_workbench().unwrap().tile_count(), 3);
    assert_eq!(app.graph_runtimes.graph().node_count(), pages);

    let title = |view| app.reading_title(view, "Example".into());
    assert_eq!(title(source.id()), "Source: Example");
    assert_eq!(title(page.id()), "Example");
}

#[test]
fn opening_a_page_whose_source_is_in_front_shows_the_page() {
    let (mut app, page) = open(PAGE);
    let source = view_source(&mut app);
    app.update(Action::ReadGraphMember(page.member));
    assert_eq!(app.focused_read_target(), Some(page));

    app.update(Action::CloseWorkbenchTile);
    app.update(Action::WorkbenchActivate(source.id()));
    assert_eq!(app.focused_source(), Some(source.id()));
    app.update(Action::ReadGraphMember(page.member));
    assert_eq!(app.focused_source(), None);
    let shown = app.focused_read_target().unwrap();
    assert_eq!(shown.member, page.member);
    assert_ne!(shown.id(), source.id());
}

#[test]
fn an_address_typed_over_a_source_opens_the_page_itself() {
    let (mut app, page) = open(PAGE);
    view_source(&mut app);
    let next = "https://example.test/next";
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarInsert(next.into()));
    app.update(Action::OmnibarCommit);
    assert_eq!(app.page_address(page.member), Some(next));
    assert_eq!(app.focused_read_target(), Some(page));
}

#[test]
fn a_page_made_by_turnstone_has_no_source() {
    for address in ["about:blank", "turnstone:start"] {
        assert!(source_refusal(address).is_some(), "{address}");
    }
    for address in [
        PAGE,
        "gemini://capsule.test/",
        "gopher://hole.test/",
        "file:///home/reader/notes.txt",
        "data:text/plain,hello",
    ] {
        assert_eq!(source_refusal(address), None, "{address}");
    }
}

#[test]
fn a_source_tab_is_still_a_source_after_a_restart() {
    let (mut app, _) = open(PAGE);
    let source = view_source(&mut app);
    let root = tempfile::tempdir().unwrap();
    app.reading.save(root.path()).unwrap();
    let cold = ReadingState::load(root.path());
    assert_eq!(cold.load_error, None);
    assert!(cold.sources.contains(&source.id()));
}

#[test]
fn duplicating_a_source_gives_a_second_source() {
    let (mut app, page) = open(PAGE);
    let first = view_source(&mut app);
    app.update(Action::DuplicateView);
    let second = app.focused_read_target().unwrap();
    assert_ne!(first.id(), second.id());
    assert_eq!(second.member, page.member);
    assert!(app.is_source(first) && app.is_source(second));
}

#[test]
fn the_source_follows_the_bytes_its_page_already_has() {
    let (mut app, page) = open(PAGE);
    let member = page.member;
    if let Some(request) = app.content.active_fetch(member) {
        app.content.stop_fetch(member, request);
    }
    assert_eq!(app.source_state(member, PAGE), SourceState::Wanted);

    let request = fetch::next_fetch_request_id();
    app.content.begin_fetch(member, request);
    assert_eq!(note(app.source_state(member, PAGE)), "The page is still loading.");

    app.content.note_streamed(
        member,
        PAGE.into(),
        PAGE.into(),
        Some("text/html".into()),
        b"<title>Ex",
    );
    let stamp = |app: &App| app.source_state(member, PAGE).stamp(PAGE, SourceView::default());
    let arriving = stamp(&app);
    assert_eq!((arriving.copy, arriving.size), (Some(Copy::Arriving), 0));
    app.content.stop_fetch(member, request);
    let stopped = stamp(&app);
    assert_eq!((stopped.copy, stopped.size), (Some(Copy::Stopped), 9));

    hold(&mut app, member, PAGE, "<title>Example</title>");
    let whole = stamp(&app);
    assert_eq!((whole.copy, whole.size), (Some(Copy::Page), 22));
    assert_eq!(whole.fetched_at_ms, 1_700_000_000_000);
    assert_eq!(whole, stamp(&app));

    assert_eq!(
        app.source_state(member, "file:///home/reader/notes.txt"),
        SourceState::Local
    );
    assert!(note(app.source_state(member, "about:blank")).ends_with("no source to show."));
}

#[test]
fn a_separate_copy_is_taken_only_while_it_is_awaited() {
    let (mut app, page) = open(PAGE);
    let member = page.member;
    let answer = |text: &str| Ok(FetchedPage::text(Some("text/html".into()), text));
    assert!(app.source_fetched(member, PAGE, answer("unasked")).is_empty());
    assert!(app.content.source_copies.is_empty());

    let waiting = || SourceCopy {
        address: PAGE.into(),
        state: CopyState::Waiting,
    };
    app.content.source_copies.insert(member, waiting());
    assert!(
        app.source_fetched(member, "https://example.test/before", answer("late"))
            .is_empty()
    );
    assert_eq!(note(app.source_state(member, PAGE)), "Fetching the page's source.");
    assert_eq!(
        app.source_fetched(member, PAGE, answer("<p>copy</p>")),
        vec![Effect::Redraw]
    );
    match app.source_state(member, PAGE) {
        SourceState::Held { document, copy } => {
            assert_eq!(copy, Copy::Separate);
            assert_eq!(document.bytes, b"<p>copy</p>");
        },
        other => panic!("expected the copy, found {other:?}"),
    }
    assert!(app.source_fetched(member, PAGE, answer("again")).is_empty());

    app.content.source_copies.insert(member, waiting());
    app.source_fetched(member, PAGE, Err("HTTP 500".into()));
    assert_eq!(
        note(app.source_state(member, PAGE)),
        "The source could not be fetched: HTTP 500"
    );

    hold(&mut app, member, PAGE, "<p>page</p>");
    match app.source_state(member, PAGE) {
        SourceState::Held { document, copy } => {
            assert_eq!(copy, Copy::Page);
            assert_eq!(document.bytes, b"<p>page</p>");
        },
        other => panic!("expected the page's own bytes, found {other:?}"),
    }
}

#[test]
fn reloading_a_source_asks_for_the_page_or_for_a_new_copy() {
    let (mut app, page) = open(PAGE);
    let member = page.member;
    let source = view_source(&mut app);
    hold(&mut app, member, PAGE, "<p>page</p>");
    assert!(!app.refresh_source(member, source.id()));
    let effects = app.update(Action::Reload);
    assert!(
        effects.iter().any(
            |effect| matches!(effect, Effect::FetchPage { node, url, .. } if *node == member && url == PAGE)
        ),
        "{effects:?}"
    );

    app.content.forget_node(member);
    assert!(app.refresh_source(member, source.id()));
    assert_eq!(app.source_state(member, PAGE), SourceState::Wanted);
    assert!(app.content.source_copies.contains_key(&member));
}

#[test]
fn the_page_keeps_its_own_session_while_its_source_has_the_focus() {
    let (mut app, page) = open(PAGE);
    let source = view_source(&mut app);
    assert_eq!(app.focused_source(), Some(source.id()));
    assert_eq!(app.focused_surface_session(page.member), source.id());
    assert_eq!(app.focused_page_session(page.member), page.member);
    app.update(Action::WorkbenchActivate(page.id()));
    assert_eq!(app.focused_source(), None);
}
