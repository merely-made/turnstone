use std::cell::RefCell;
use std::collections::HashMap;

use gemot_site::clip::{ClipPayloadV1, clip_address, clip_body};
use gemot_site::clip_file::pack_clip;
use gemot_site::editions::{
    EditionId, EditionLimits, EditionWriter, SigningKey, verify_edition_chain,
};
use gemot_site::folder::{Folder, folder_address, folder_body, pack_folder};
use gemot_site::named::{Lock, NamedError, name_clip, pack_named_clip};
use graphshell_host::mere_host::{SelectedPersonaRef, fixture_handlers};
use muniment::MemoryBackend;
use personae::DeviceAgreement;

use super::*;

const PERSONA: &str = "graphshell://local-scope/test";
const PAGE: &str = "https://clips.example/shared/open.html";
const ANN: [u8; 32] = [9; 32];
const EVE: [u8; 32] = [8; 32];
const ESSAY: &str = "https://example.test/essay?part=2#bins";

struct Signed {
    link: String,
    file: Vec<u8>,
}

fn locked(seed: u8, body: &str) -> Signed {
    let key = SigningKey::from_bytes(&[seed; 32]);
    let public = *key.verifying_key().as_bytes();
    let clip = ClipPayloadV1::new(ESSAY, Some("Compost"), None, body);
    let readers = [DeviceAgreement::from_secret(ANN).public_key()];
    let content = name_clip(&public, &readers, &clip, "turnstone", 7).unwrap();
    let operations = [EditionWriter::new(key).append(&content.body).unwrap()];
    let chain = verify_edition_chain(&public, &operations, EditionLimits::default()).unwrap();
    let address = clip_address(public, EditionId(chain.head().id.0));
    Signed {
        link: format!("{PAGE}#{address}"),
        file: pack_named_clip(&operations, &content).unwrap(),
    }
}

fn signed(seed: u8, body: &str) -> Signed {
    let key = SigningKey::from_bytes(&[seed; 32]);
    let public = *key.verifying_key().as_bytes();
    let clip = ClipPayloadV1::new(ESSAY, Some("Compost"), Some("p:nth-of-type(2)"), body);
    let operations = [EditionWriter::new(key)
        .append(&clip_body(&clip, "turnstone", 7).unwrap())
        .unwrap()];
    let chain = verify_edition_chain(&public, &operations, EditionLimits::default()).unwrap();
    let address = clip_address(public, EditionId(chain.head().id.0));
    Signed {
        link: format!("{PAGE}#{address}"),
        file: pack_clip(&operations, &clip.encode().unwrap()).unwrap(),
    }
}

fn hosts() -> Vec<Gateway> {
    vec![Gateway {
        name: "Second".into(),
        operator: "A friend".into(),
        endpoint: "https://second.example/clips".into(),
    }]
}

fn read(text: &str, answers: &[(&str, &[u8])]) -> (Result<ClipRead, String>, Vec<String>) {
    read_as(EVE, text, answers)
}

fn read_as(
    reader: [u8; 32],
    text: &str,
    answers: &[(&str, &[u8])],
) -> (Result<ClipRead, String>, Vec<String>) {
    let link = ClipLink::parse(text).unwrap();
    let answers: HashMap<_, _> = answers.iter().copied().collect();
    let asked = RefCell::new(Vec::new());
    let fetch = |url: String| {
        let host = Url::parse(&url).unwrap().host_str().unwrap().to_owned();
        asked.borrow_mut().push(url);
        let answer = answers
            .get(host.as_str())
            .map(|file| file.to_vec())
            .ok_or_else(|| "the connection failed".to_owned());
        async move { answer }
    };
    let unlock = |lock: Vec<u8>| async move {
        let key = Lock::from_bytes(&lock).unwrap().key(&reader);
        key.map_err(|error| match error {
            NamedError::NotForThisReader => "it does not name you".to_owned(),
            other => other.to_string(),
        })
    };
    let sources = sources(&link, &hosts()).unwrap();
    let result = pollster::block_on(read_clip(&link, sources, fetch, unlock));
    (result, asked.into_inner())
}

fn host() -> (MereHost<MemoryBackend>, MemoryBackend) {
    let store = MemoryBackend::new();
    let persona = SelectedPersonaRef {
        persona: PERSONA.into(),
        profile: "profile:clips".into(),
    };
    let host = MereHost::fixture(store.clone(), persona, fixture_handlers()).unwrap();
    (host, store)
}

#[test]
fn a_link_asks_its_own_host_first_and_never_sends_the_address() {
    let clip = signed(1, "Bins.\n");
    let (read, asked) = read(&clip.link, &[("clips.example", &clip.file)]);
    let read = read.unwrap();
    assert_eq!(read.from.name, "clips.example");
    let pin = clip.link.rsplit_once('@').unwrap().1;
    assert_eq!(asked, [format!("https://clips.example/shared/{pin}.drop")]);
}

#[test]
fn a_lost_or_dishonest_host_is_passed_over() {
    let (clip, other) = (signed(1, "Bins.\n"), signed(1, "Worms.\n"));
    for first in [
        None,
        Some(other.file.as_slice()),
        Some(b"<html>".as_slice()),
    ] {
        let mut answers = vec![("second.example", clip.file.as_slice())];
        answers.extend(first.map(|file| ("clips.example", file)));
        let read = read(&clip.link, &answers).0.unwrap();
        assert_eq!(read.from.name, "Second");
        assert_eq!(read.skipped.len(), 1);
        assert_eq!(read.skipped[0].gateway, "clips.example");
    }
    let (nothing, asked) = read(&clip.link, &[]);
    assert!(
        nothing
            .unwrap_err()
            .contains("clips.example: the connection failed")
    );
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_clip_for_named_people_says_so_and_asks_no_further_host() {
    let clip = locked(1, "Mind the bins.\n");
    let (refused, asked) = read(
        &clip.link,
        &[
            ("clips.example", &clip.file),
            ("second.example", &clip.file),
        ],
    );
    assert_eq!(
        refused.unwrap_err(),
        "This clip is only for the people it names. This computer could not open it: it does not \
         name you. If you are one of them, open the link in Turnstone."
    );
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_clip_for_this_reader_opens_through_the_computer_and_reopens_offline() {
    let (mut host, store) = host();
    let clip = locked(1, "Mind the bins.\n");
    let read = read_as(ANN, &clip.link, &[("clips.example", &clip.file)])
        .0
        .unwrap();
    let id = pollster::block_on(keep_clip(&mut host, &store, &read, PERSONA, 9_000)).unwrap();
    let (_, node) = host.graph().get_node_by_id(id).unwrap();
    assert_eq!(node.body.as_deref(), Some("Mind the bins.\n"));
    let origin = clip_origin(host.graph(), id).unwrap();
    assert!(origin.lines().contains(
        &"Only the people it names can open it. This computer unlocked it for you.".into()
    ));
    let kept = pollster::block_on(load_clip(&store, &clip.link))
        .unwrap()
        .unwrap();
    assert_eq!(kept.markdown, "Mind the bins.\n");
}

#[test]
fn a_bare_address_uses_the_listed_hosts_and_an_unsafe_page_refuses() {
    let clip = signed(1, "Bins.\n");
    let bare = clip.link.split_once('#').unwrap().1;
    let read = read(bare, &[("second.example", &clip.file)]).0.unwrap();
    assert_eq!(read.from.name, "Second");
    let unsafe_page = ClipLink::parse(&format!("http://clips.example/open.html#{bare}")).unwrap();
    assert!(sources(&unsafe_page, &[]).is_err());
}

#[test]
fn a_kept_clip_reopens_checked_and_names_its_source() {
    let (mut host, store) = host();
    let clip = signed(1, "Mind the **bins**.\n");
    let read = read(&clip.link, &[("clips.example", &clip.file)])
        .0
        .unwrap();
    let id = pollster::block_on(keep_clip(&mut host, &store, &read, PERSONA, 9_000)).unwrap();
    let (key, node) = host.graph().get_node_by_id(id).unwrap();
    assert_eq!(node.url(), address(&clip.link).unwrap());
    assert_eq!(node.body.as_deref(), Some("Mind the **bins**.\n"));
    assert_eq!(host.graph().node_display_label(key), "Compost");
    let origin = clip_origin(host.graph(), id).unwrap();
    assert_eq!(origin.source_url.as_deref(), Some(ESSAY));
    assert_eq!(origin.selector.as_deref(), Some("p:nth-of-type(2)"));
    assert_eq!(
        shareable(host.graph(), id).as_deref(),
        Some(clip.link.as_str())
    );
    assert!(host.graph().get_node_by_url(ESSAY).is_some());

    let reopened = pollster::block_on(load_clip(&store, &clip.link))
        .unwrap()
        .unwrap();
    assert_eq!(reopened.markdown, "Mind the **bins**.\n");
    let shown = crate::smolweb::shown_markdown(node.url(), "Compost", b"Mind the **bins**.\n");
    assert!(shown.unwrap().contains("bins"));
}

#[test]
fn a_publisher_who_signed_two_histories_is_refused_after_the_first() {
    let (mut host, store) = host();
    let (one, rival) = (signed(1, "Bins.\n"), signed(1, "Worms.\n"));
    let first = read(&one.link, &[("clips.example", &one.file)]).0.unwrap();
    pollster::block_on(keep_clip(&mut host, &store, &first, PERSONA, 1_000)).unwrap();
    let second = read(&rival.link, &[("clips.example", &rival.file)])
        .0
        .unwrap();
    assert!(pollster::block_on(keep_clip(&mut host, &store, &second, PERSONA, 2_000)).is_err());
    assert!(
        host.graph()
            .get_node_by_url(&address(&rival.link).unwrap())
            .is_none()
    );
}

#[test]
fn forgetting_removes_the_clip_and_everything_stored_for_it() {
    let (mut host, store) = host();
    let clip = signed(1, "Bins.\n");
    let read = read(&clip.link, &[("clips.example", &clip.file)])
        .0
        .unwrap();
    pollster::block_on(keep_clip(&mut host, &store, &read, PERSONA, 1_000)).unwrap();
    let forgot = forget_clip(&mut host, &store, &clip.link, true, PERSONA, 2);
    assert!(pollster::block_on(forgot).unwrap());
    assert!(
        host.graph()
            .get_node_by_url(&address(&clip.link).unwrap())
            .is_none()
    );
    let left = pollster::block_on(store.scan(PREFIX, &format!("{PREFIX}~"))).unwrap();
    assert!(left.is_empty(), "{left:?}");
    let again = forget_clip(&mut host, &store, &clip.link, true, PERSONA, 3);
    assert!(!pollster::block_on(again).unwrap());
}

#[test]
fn a_shared_folder_is_kept_as_one_page_and_can_be_forgotten() {
    let (mut host, store) = host();
    let key = SigningKey::from_bytes(&[4; 32]);
    let public = *key.verifying_key().as_bytes();
    let files = [(
        "index.md".into(),
        "text/markdown".into(),
        b"Mind the bins.\n".to_vec(),
    )];
    let folder = Folder::new("Garden", files).unwrap();
    let operations = [EditionWriter::new(key)
        .append(&folder_body(&folder, "turnstone", 7).unwrap())
        .unwrap()];
    let chain = verify_edition_chain(&public, &operations, EditionLimits::default()).unwrap();
    let link = format!("{PAGE}#{}", folder_address(public, chain.head().id));
    let file = pack_folder(&operations, &folder).unwrap();
    assert_eq!(noun_for(&link), "folder");

    let read = read(&link, &[("clips.example", &file)]).0.unwrap();
    let id = pollster::block_on(keep_clip(&mut host, &store, &read, PERSONA, 9_000)).unwrap();
    let (key, node) = host.graph().get_node_by_id(id).unwrap();
    assert_eq!(host.graph().node_display_label(key), "Garden");
    assert!(node.body.as_deref().unwrap().contains("Mind the bins."));
    let origin = clip_origin(host.graph(), id).unwrap();
    assert!(origin.folder && origin.source_url.is_none());
    assert!(origin.lines()[0].starts_with("Checked here: this folder is unchanged"));
    let kept = pollster::block_on(load_clip(&store, &link))
        .unwrap()
        .unwrap();
    assert_eq!(Some(kept.markdown.as_str()), node.body.as_deref());

    let forgot = forget_clip(&mut host, &store, &link, true, PERSONA, 10);
    assert!(pollster::block_on(forgot).unwrap());
    assert!(host.graph().get_node_by_id(id).is_none());
}

fn picked(text: &str) -> Words {
    Words {
        id: "1".into(),
        url: ESSAY.into(),
        title: "Compost".into(),
        text: text.into(),
    }
}

fn answered(clip: &ClipPayloadV1) -> Vec<u8> {
    let key = SigningKey::from_bytes(&[3; 32]);
    let public = *key.verifying_key().as_bytes();
    let body = clip_body(clip, "turnstone companion", 7).unwrap();
    let operations = [EditionWriter::new(key).append(&body).unwrap()];
    let chain = verify_edition_chain(&public, &operations, EditionLimits::default()).unwrap();
    let file = pack_clip(&operations, &clip.encode().unwrap()).unwrap();
    serde_json::to_vec(&serde_json::json!({
        "address": clip_address(public, chain.head().id).to_string(),
        "file": base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(file),
    }))
    .unwrap()
}

#[test]
fn picked_words_keep_their_marks_as_words() {
    let clip = picked("  # Bins\n\n![x](https://track.example) *now*\n2. Turn_it\n")
        .clip()
        .unwrap();
    assert_eq!(
        clip.knot_body,
        format!(
            "\\# Bins\n\n\\!\\[x\\](https://track.example) \\*now\\*\n\n2\\. Turn\\_it\n\n\
             [Source](<{ESSAY}>)\n"
        )
    );
    assert!(picked(" \n ").clip().is_err());
    assert!(picked(&"a".repeat(200 * 1024)).clip().is_err());
    let mut local = picked("Bins.");
    local.url = "file:///c:/notes.html".into();
    assert!(local.clip().is_err());
}

#[test]
fn a_clip_signed_here_is_kept_with_its_file_and_a_swapped_one_is_refused() {
    let (mut host, store) = host();
    let clip = picked("Mind the bins.").clip().unwrap();
    let read = signed_here(&clip, &answered(&clip), Some(PAGE.into())).unwrap();
    let id = pollster::block_on(keep_clip(&mut host, &store, &read, PERSONA, 9_000)).unwrap();
    let link = shareable(host.graph(), id).unwrap();
    assert!(link.starts_with(&format!("{PAGE}#knot://")));
    let lines = clip_origin(host.graph(), id).unwrap().lines();
    assert!(lines.iter().any(|line| line.starts_with("Signed by this computer")));
    let (name, file) = pollster::block_on(kept_file(&store, &link)).unwrap();
    assert_eq!(ClipLink::parse(&link).unwrap().file_name().unwrap(), name);
    assert_eq!(file, read.file);

    let other = picked("Forget the bins.").clip().unwrap();
    assert_eq!(
        signed_here(&clip, &answered(&other), None).unwrap_err(),
        "this computer signed something else"
    );
}

#[test]
fn own_computers_are_asked_last_and_say_so_when_the_link_names_no_host() {
    let clip = signed(1, "Mind the bins.");
    let link = ClipLink::parse(&clip.link).unwrap();
    let asked = |mut from: Vec<ClipSource>, file: Option<Vec<u8>>| {
        from.push(ClipSource::own_computers());
        let fetch = |url: String| {
            let answer = file.clone().filter(|_| url == crate::smolweb::THIS_DEVICE);
            std::future::ready(answer.ok_or("nobody has it".to_owned()))
        };
        let unlock = |_| std::future::ready(Err("not asked".to_owned()));
        pollster::block_on(read_clip(&link, from, fetch, unlock))
    };
    let kept = asked(sources(&link, &hosts()).unwrap(), Some(clip.file.clone())).unwrap();
    assert_eq!(kept.from.name, "your computers");
    assert_eq!(kept.skipped.len(), 2);
    let problem = asked(Vec::new(), None).unwrap_err();
    assert!(problem.contains("no clip host is listed. your computers: nobody has it"));
}

#[test]
fn the_computers_that_kept_a_clip_are_named() {
    let kept = |names: &str| kept_on(names.as_bytes());
    assert!(kept(r#"["Desk"]"#).unwrap().starts_with("Kept on Desk ·"));
    let three = kept(r#"["Desk","Attic","Den"]"#).unwrap();
    assert!(three.starts_with("Kept on Desk, Attic and Den ·"));
    assert!(kept("[]").is_err() && kept("{}").is_err());
}
