use super::*;
use crate::action::{FetchedPage, StoredDownload};
use crate::content::NodeContent;

const PAGE: &str = "https://tree.example/a";
const FILE: &str = "https://tree.example/leaf.bin";
const NEXT: &str = "https://tree.example/b";

fn answer(app: &mut App, node: Uuid, url: &str, kind: &str) -> Vec<Effect> {
    let request = app.content.active_fetch(node).unwrap();
    app.apply_update(Update::PageFetched {
        request,
        node,
        url: url.into(),
        result: Ok(FetchedPage {
            status: None,
            content_type: Some(kind.into()),
            http_response: None,
            content_disposition: None,
            bytes: b"\0leaf".to_vec(),
            body: String::new(),
        }),
    })
}

fn stored(app: &mut App, node: Uuid, result: Result<StoredDownload, String>) {
    app.apply_update(Update::DownloadStored {
        node,
        url: FILE.into(),
        content_type: Some("application/octet-stream".into()),
        content_disposition: None,
        received_at_ms: 1,
        byte_size: 5,
        result,
    });
}

fn kept() -> StoredDownload {
    StoredDownload {
        content: kernel::graph::ContentHash::of(b"\0leaf"),
        destination: "/files/leaf.bin".into(),
        byte_size: 5,
    }
}

fn read(app: &mut App, address: &str) -> Uuid {
    app.update(Action::OpenAddress(address.into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.read_graph_member(node);
    node
}

fn typed(app: &mut App, address: &str) -> Vec<Effect> {
    let (node, _) = app.browser_command_target().unwrap();
    let page = crate::ui::AddressPage {
        node,
        focus: app.focus,
    };
    app.open_omnibar_address(address.into(), false, Some(page))
}

fn file_in(effects: &[Effect]) -> Uuid {
    let mut stored = effects.iter().filter_map(|effect| match effect {
        Effect::StoreDownload { node, .. } => Some(*node),
        _ => None,
    });
    stored.next().unwrap()
}

fn spawned(effects: &[Effect], address: &str) -> Option<Uuid> {
    effects.iter().find_map(|effect| match effect {
        Effect::SpawnContent { node, url } if url == address => Some(*node),
        _ => None,
    })
}

#[test]
fn a_file_typed_over_a_page_gets_a_place_of_its_own_and_the_page_stays() {
    let mut app = App::test_stub();
    let page = read(&mut app, PAGE);
    answer(&mut app, page, PAGE, "text/html");
    typed(&mut app, FILE);
    let effects = answer(&mut app, page, FILE, "application/octet-stream");
    let file = file_in(&effects);
    assert_ne!(file, page);
    assert_eq!(spawned(&effects, PAGE), Some(page), "{effects:?}");
    assert_eq!(app.content_address(page), Some(PAGE));
    assert_eq!(app.content_address(file), Some(FILE));
    assert!(app.file_record(file).is_some() && app.file_record(page).is_none());
    let notice = app.reading.workbench_notice.clone().unwrap();
    assert!(notice.contains("leaf.bin"), "{notice}");
    assert_eq!(app.browser_command_target().unwrap().0, page);

    let effects = typed(&mut app, NEXT);
    assert_eq!(spawned(&effects, NEXT), Some(page), "{effects:?}");
    assert_eq!(app.reading.workbench_notice, None);
    stored(&mut app, file, Ok(kept()));
    let record = app.file_record(file).unwrap();
    assert_eq!(record["status"], "completed");
}

#[test]
fn a_file_with_a_tile_of_its_own_says_what_became_of_it() {
    let mut app = App::test_stub();
    let file = read(&mut app, FILE);
    let effects = answer(&mut app, file, FILE, "application/octet-stream");
    assert_eq!(file_in(&effects), file);
    let shown = app.not_shown(file).unwrap();
    assert!(shown.heading.contains("being downloaded"));
    assert_eq!(shown.facts, [format!("Address: {FILE}")]);
    stored(&mut app, file, Ok(kept()));
    let shown = app.not_shown(file).unwrap();
    assert!(shown.heading.contains("in your downloads"));
    assert_eq!(shown.facts[1], "Saved as: /files/leaf.bin");
    assert_eq!(shown.ways[0], ("Downloads", Action::ShowDownloads));
    stored(&mut app, file, Err("the disk is full".into()));
    let shown = app.not_shown(file).unwrap();
    assert_eq!(shown.facts[1], "Reason: the disk is full");
}

#[test]
fn an_address_typed_over_a_file_leaves_the_file_its_place() {
    let mut app = App::test_stub();
    let file = read(&mut app, FILE);
    answer(&mut app, file, FILE, "application/octet-stream");
    stored(&mut app, file, Ok(kept()));
    let effects = typed(&mut app, NEXT);
    let page = spawned(&effects, NEXT).unwrap();
    assert_ne!(page, file);
    assert_eq!(app.content_address(file), Some(FILE));
    assert!(app.file_record(file).is_some());
    assert_eq!(app.browser_command_target().unwrap().0, page);
}

#[test]
fn an_address_typed_over_a_page_whose_content_is_off_shows_the_new_page() {
    let mut app = App::test_stub();
    let page = read(&mut app, PAGE);
    answer(&mut app, page, PAGE, "text/html");
    app.content.note_closed(page);
    let effects = typed(&mut app, NEXT);
    assert_eq!(spawned(&effects, NEXT), Some(page), "{effects:?}");
    assert_eq!(app.content.get(page), Some(&NodeContent::Requested));
}
