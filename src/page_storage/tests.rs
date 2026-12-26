use genet_page_storage::Kind;

use super::*;
use crate::action::Action;
use crate::app::App;

fn put(store: &PageStore, key: &str, name: &str, value: &str) {
    let areas = store.storage().areas();
    let units = |text: &str| text.encode_utf16().collect::<Vec<_>>();
    let page = areas.enter(key, WindowId::next(), None);
    areas
        .set(page, Kind::Local, &units(name), &units(value), "")
        .unwrap();
    areas.leave(page);
}

fn listed(store: &PageStore) -> Vec<String> {
    store.list().iter().map(ToString::to_string).collect()
}

#[test]
fn nothing_is_opened_until_a_page_stores_something() {
    let root = tempfile::tempdir().unwrap();
    let store = PageStore::at(root.path());
    store.clear();
    store.save();
    assert_eq!((store.changes(), store.list()), (None, Vec::new()));
    assert!(!root.path().join(FOLDER).exists());
    put(&store, "https://a.test", "name", "value");
    assert!(store.changes().is_some_and(|changes| changes > 0));
    store.save();
    drop(store);

    let store = PageStore::at(root.path());
    assert_eq!(listed(&store), ["https://a.test · 1 item, 18 bytes"]);
}

#[test]
fn a_site_is_forgotten_with_its_frames_and_the_frames_inside_it() {
    let root = tempfile::tempdir().unwrap();
    let store = PageStore::at(root.path());
    for key in [
        "https://www.a.test",
        "https://www.a.test^cross",
        "https://ads.test^top=https://a.test",
        "https://a.test^top=https://b.test",
        "https://b.test",
        "file://",
    ] {
        put(&store, key, "a", "1");
    }
    assert_eq!(
        listed(&store),
        [
            "file:// · 1 item, 4 bytes",
            "https://a.test inside https://b.test · 1 item, 4 bytes",
            "https://ads.test inside https://a.test · 1 item, 4 bytes",
            "https://b.test · 1 item, 4 bytes",
            "https://www.a.test · 2 items, 8 bytes",
        ]
    );
    store.forget_site("a.test");
    assert_eq!(
        listed(&store),
        [
            "file:// · 1 item, 4 bytes",
            "https://b.test · 1 item, 4 bytes"
        ]
    );
    store.clear();
    assert!(store.list().is_empty());
}

#[test]
fn a_folder_that_cannot_be_opened_keeps_things_until_turnstone_closes() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join(FOLDER), b"in the way").unwrap();
    let store = PageStore::at(root.path());
    put(&store, "https://a.test", "a", "1");
    assert_eq!(store.list().len(), 1);
}

#[test]
fn sizes_are_short() {
    let sizes = [0, 1_023, 1_536, 5 << 20].map(size);
    assert_eq!(sizes, ["0 bytes", "1023 bytes", "1.5 KB", "5.0 MB"]);
}

#[test]
fn a_tile_stays_one_window_while_its_links_are_followed() {
    let mut app = App::test_stub();
    let _ = app.update(Action::OpenAddress("https://a.test/".into()));
    let first = app.graph_runtimes.focused_member().unwrap();
    let mut follow = |source, url: &str, new_surface| {
        let _ = app.update(Action::FollowContentLink {
            source,
            url: url.into(),
            new_surface,
            asker: Default::default(),
        });
        let mut nodes = app.graph_runtimes.graph().nodes();
        let node = nodes.find(|(_, node)| node.url() == url).unwrap().1.id;
        (node, app.page_windows.of(source), app.page_windows.of(node))
    };
    let (second, before, after) = follow(first, "https://a.test/two", false);
    assert_ne!(first, second);
    assert_eq!(before, after);
    let (_, own, beside) = follow(second, "https://a.test/three", true);
    assert_eq!(own, before);
    assert_ne!(beside, own);
}
