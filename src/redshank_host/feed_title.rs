use super::*;

pub(super) fn feed_title(item: &LibraryItem) -> Option<String> {
    let LibraryItem::FeedEpisode { feed_url, .. } = item else {
        return None;
    };
    url::Url::parse(feed_url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
}
