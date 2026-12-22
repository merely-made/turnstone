use gemot_site::clip_file::{ClipLink, open_clip_file};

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

    std::fs::write(&settings, "page = \"http://clips.example/open.html\"").unwrap();
    assert!(share_clip(&newest, folder.path()).is_err());
}
