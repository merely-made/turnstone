use gemot_site::clip::{ClipPayloadV1, clip_address, clip_body};
use gemot_site::clip_file::{ClipLink, pack_clip};
use gemot_site::editions::{EditionLimits, EditionWriter, SigningKey, verify_edition_chain};
use gemot_site::folder::{Folder, folder_address, folder_body, pack_folder};

use super::*;

fn signed(title: &str, body: &str) -> (String, Vec<u8>) {
    let key = SigningKey::from_bytes(&[7; 32]);
    let public = *key.verifying_key().as_bytes();
    let clip = ClipPayloadV1::new("https://garden.example/compost", Some(title), None, body);
    let edition = clip_body(&clip, "test", 1).unwrap();
    let operations = [EditionWriter::new(key).append(&edition).unwrap()];
    let chain = verify_edition_chain(&public, &operations, EditionLimits::default()).unwrap();
    let link = ClipLink {
        address: clip_address(public, chain.head().id),
        page: Some("https://clips.example/shared/open.html?from=mail".into()),
    };
    let file = pack_clip(&operations, &clip.encode().unwrap()).unwrap();
    (link.to_string(), file)
}

fn answer(pending: &mut PendingFetches, link: &str, bytes: &[u8]) -> Result<FetchedPage, String> {
    let request = fetch::next_fetch_request_id();
    let fetch = Effect::FetchPage {
        request,
        supersedes: None,
        node: Uuid::new_v4(),
        url: link.into(),
        owner_url: link.into(),
        identity: None,
        visit: fetch::Visit::Open,
        asker: fetch::Asker::default(),
    };
    let [FetchCommand::Page { url, .. }] = &fetch_commands_for(&fetch, pending)[..] else {
        panic!("a clip link asks for one file");
    };
    let pin = link.split('@').next_back().unwrap();
    assert_eq!(url, &format!("https://clips.example/shared/{pin}.drop"));
    let file = pending.clips.open(link, bytes);
    pending.cancel_page(request);
    file
}

#[test]
fn a_clip_link_opens_as_checked_markdown_and_changes_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let open = || PendingFetches::remembering_clips(SeenClips::kept_in(folder.path().into()));
    let (link, file) = signed("Compost *now*", "Mind the **bins**.\n");

    let mut damaged = file.clone();
    let end = damaged.len() - 3;
    damaged[end] ^= 1;
    assert!(answer(&mut open(), &link, &damaged).is_err());
    assert!(answer(&mut open(), &link, b"<html>Not found</html>").is_err());

    let page = answer(&mut open(), &link, &file).unwrap();
    assert_eq!(page.content_type.as_deref(), Some("text/markdown"));
    assert!(page.body.contains("Mind the **bins**."));
    assert_eq!(
        clip_title(&link, &page.body).as_deref(),
        Some("Compost *now*")
    );

    let refused = clip_refusal("It was changed");
    assert!(refused.body.contains("It was changed."));
    assert_eq!(clip_title(&link, &refused.body), None);

    let (rival, rival_file) = signed("Rival", "A second history.\n");
    assert!(answer(&mut open(), &rival, &rival_file).is_err());
    assert!(answer(&mut open(), &link, &file).is_ok());
}

#[test]
fn only_a_safe_web_link_to_a_pinned_clip_is_treated_as_one() {
    let (link, _) = signed("Compost", "Mind the bins.\n");
    let address = link.split_once('#').unwrap().1;
    for other in [
        address.to_string(),
        format!("http://clips.example/open.html#{address}"),
        format!("https://user:word@clips.example/open.html#{address}"),
        format!(
            "https://clips.example/open.html#{}",
            address.split('@').next().unwrap()
        ),
        "https://clips.example/open.html#section".into(),
    ] {
        assert_eq!(clip_file_url(&other), None, "{other}");
    }
}

#[test]
fn a_folder_link_opens_as_one_checked_page() {
    let key = SigningKey::from_bytes(&[9; 32]);
    let public = *key.verifying_key().as_bytes();
    let files = [(
        "index.md".into(),
        "text/markdown".into(),
        b"Mind the **bins**.\n".to_vec(),
    )];
    let folder = Folder::new("Garden", files).unwrap();
    let body = folder_body(&folder, "test", 1).unwrap();
    let operations = [EditionWriter::new(key).append(&body).unwrap()];
    let chain = verify_edition_chain(&public, &operations, EditionLimits::default()).unwrap();
    let link = ClipLink {
        address: folder_address(public, chain.head().id),
        page: Some("https://clips.example/shared/open.html".into()),
    }
    .to_string();
    let file = pack_folder(&operations, &folder).unwrap();
    let page = answer(&mut PendingFetches::default(), &link, &file).unwrap();
    assert!(page.body.contains("This folder is unchanged since key"));
    assert!(page.body.contains("Mind the **bins**.") && !page.body.contains("Clipped from"));
    assert_eq!(clip_title(&link, &page.body).as_deref(), Some("Garden"));
}

#[test]
fn an_opened_clip_still_opens_when_its_site_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let open = || PendingFetches::remembering_clips(SeenClips::kept_in(folder.path().into()));
    let (link, file) = signed("Compost", "Mind the **bins**.\n");
    let gone = |mut pending: PendingFetches| {
        pending.note_page(5, &link, Uuid::new_v4(), &link, false);
        let outcome = fetch::FetchOutcome {
            request: 5,
            url: link.clone(),
            result: Err(fetch::FetchFailure::Failed("offline".into())),
        };
        let update = update_from_fetch(FetchUpdate::Page(outcome), &mut pending);
        let Some(Update::PageFetched { result, .. }) = update else {
            panic!("a failed page load answers its page");
        };
        result
    };
    assert_eq!(gone(open()).err().as_deref(), Some("offline"));

    answer(&mut open(), &link, &file).unwrap();
    let kept = gone(open()).unwrap();
    assert!(kept.body.contains("Mind the **bins**."));
    assert!(
        kept.body
            .contains("Its site did not answer, so this is the copy kept")
    );
    let kept = answer(&mut open(), &link, b"<html>Not found</html>").unwrap();
    assert!(
        kept.body
            .contains("Its site gave something else, so this is the copy kept")
    );

    super::clip_link::drop_oldest(folder.path(), 0).unwrap();
    assert!(gone(open()).is_err());
}
