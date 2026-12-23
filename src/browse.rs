use std::collections::HashMap;

use fetch::{FetchCommand, FetchUpdate};
use layout_dom_api::LayoutDom;
use cartography::canvas::Canvas;
use uuid::Uuid;

use crate::action::{Effect, FetchedPage, Update};

pub(crate) struct DecodedImage {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct PendingFetches {
    pages: HashMap<fetch::FetchRequestId, PendingPage>,
    favicons: HashMap<fetch::FetchRequestId, PendingFavicon>,
    subresources: HashMap<String, Vec<Uuid>>,
    submissions: HashMap<u64, Option<Uuid>>,
    clips: SeenClips,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingPage {
    node: Uuid,
    fetch_url: String,
    owner_url: String,
    identity_used: bool,
    kind: PendingPageKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingFavicon {
    node: Uuid,
    owner_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingPageKind {
    Page,
    Feed,
    Source,
}

#[cfg(test)]
#[path = "browse/tests.rs"]
mod tests;

#[cfg(all(test, feature = "authoring"))]
#[path = "browse/clip_link_tests.rs"]
mod clip_link_tests;

#[cfg_attr(feature = "authoring", path = "browse/clip_link.rs")]
#[cfg_attr(not(feature = "authoring"), path = "browse/clip_link_disabled.rs")]
mod clip_link;
pub use clip_link::SeenClips;
pub(crate) use clip_link::{clip_file_url, clip_refusal, clip_title};
#[cfg(feature = "authoring")]
pub(crate) use clip_link::safe_to_ask;
#[path = "browse/is_fetchable.rs"]
mod is_fetchable;
pub(crate) use is_fetchable::{is_fetchable, is_http_address};
pub(crate) use crate::browser::TrustMark;
#[path = "browse/decode_image_bytes.rs"]
mod decode_image_bytes;
pub(crate) use decode_image_bytes::decode_image_bytes;
#[path = "browse/pending_fetches_note_page.rs"]
mod pending_fetches_note_page;
#[path = "browse/update_from_fetch.rs"]
mod update_from_fetch;
pub use update_from_fetch::update_from_fetch;
#[path = "browse/fetch_commands_for.rs"]
mod fetch_commands_for;
pub use fetch_commands_for::fetch_commands_for;
#[path = "browse/still_current.rs"]
mod still_current;
pub(crate) use still_current::still_current;
#[path = "browse/apply_page.rs"]
mod apply_page;
pub use apply_page::apply_page;
#[cfg(test)]
#[path = "browse/page_answer_tests.rs"]
mod page_answer_tests;
#[path = "browse/apply_favicon.rs"]
mod apply_favicon;
pub use apply_favicon::apply_favicon;
#[path = "browse/favicon_url_for.rs"]
mod favicon_url_for;
use favicon_url_for::favicon_url_for;
#[path = "browse/linked_icon_href.rs"]
mod linked_icon_href;
use linked_icon_href::linked_icon_href;
