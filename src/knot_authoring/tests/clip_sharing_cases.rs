use gemot_site::clip_file::{ClipLink, open_clip_file};
use gemot_site::shared_link::{SharedKind, open_shared};

use super::clip_signing_cases::two_signed_clips;
use super::*;

#[test]
fn the_newest_clip_is_written_as_a_file_its_link_opens() {
    let signing = two_signed_clips();
    let newest = signing.newest().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let bare = share_clip(&newest, folder.path()).unwrap();
    assert_eq!(bare.link, newest.address);

    let settings = folder.path().join(clip_sharing::FOLDER_SETTINGS);
    let text = std::fs::read_to_string(&settings).unwrap();
    let page = "https://clips.example/shared/open.html";
    std::fs::write(
        &settings,
        text.replace("page = \"\"", &format!("page = \"{page}\"")),
    )
    .unwrap();
    let shared = share_clip(&newest, folder.path()).unwrap();
    assert_eq!(shared.link, format!("{page}#{}", newest.address));

    let link = ClipLink::parse(&shared.link).unwrap();
    let bytes = std::fs::read(folder.path().join(link.file_name().unwrap())).unwrap();
    let opened = open_clip_file(&link.address, &bytes, None).unwrap();
    assert_eq!(opened.frame.payload.knot_body, "Second.\n");

    let check = |answer: Option<&[u8]>| ClipOnline::check(&shared.file, answer);
    assert_eq!(check(Some(&bytes)), ClipOnline::Online);
    assert_eq!(check(Some(b"Not found")), ClipOnline::SomethingElse);
    assert_eq!(check(None), ClipOnline::NoAnswer);
    let url = "https://clips.example/shared/clip";
    assert_eq!(ClipOnline::Online.advice(url, &shared.file), None);
    let advice = ClipOnline::NoAnswer.advice(url, &shared.file).unwrap();
    assert!(advice.contains(url) && advice.contains(&link.file_name().unwrap()));

    std::fs::write(&settings, "page = \"http://clips.example/open.html\"").unwrap();
    assert!(share_clip(&newest, folder.path()).is_err());
}

#[test]
fn a_folder_is_shared_as_one_signed_file_without_its_hidden_files() {
    let signing = two_signed_clips();
    let (source, online) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let site = source.path().join("Garden");
    std::fs::create_dir_all(site.join("beds")).unwrap();
    std::fs::create_dir_all(site.join(".git")).unwrap();
    for (name, text) in [
        ("index.md", "Mind the **bins**.\n"),
        ("beds/north.md", "Beans.\n"),
        (".env", "secret"),
        (".git/config", "secret"),
    ] {
        std::fs::write(site.join(name), text).unwrap();
    }
    let shared = share_folder(&signing, &site, online.path(), None, 9).unwrap();
    let link = ClipLink::parse(&shared.link).unwrap();
    let opened = open_shared(&link.address, &std::fs::read(&shared.file).unwrap(), None).unwrap();
    assert_eq!(opened.kind, SharedKind::Folder);
    assert_eq!(opened.title.as_deref(), Some("Garden"));
    assert!(opened.markdown.contains("Mind the **bins**.") && opened.markdown.contains("Beans."));
    assert!(!opened.markdown.contains("env") && !opened.markdown.contains("git"));

    assert!(share_folder(&signing, &site, &site.join("beds"), None, 9).is_err());
    let empty = tempfile::tempdir().unwrap();
    assert!(share_folder(&signing, empty.path(), online.path(), None, 9).is_err());
}
