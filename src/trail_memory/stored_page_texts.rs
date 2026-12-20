use super::*;

pub(super) fn stored_page_texts(store: &FjallStore) -> PageTexts {
    let (texts, error) = pollster::block_on(PageTextStore::new(store).load_all_or_empty());
    if let Some(err) = error {
        tracing::warn!(%err, "trail memory: page texts unreadable; recall falls back to titles");
    }
    texts
}
