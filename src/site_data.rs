use std::path::Path;
use std::sync::Arc;

use fetch::{ListFilter, Network, NetworkWatch, PageCache, Stores};
use pandect::NetworkSettings;

use crate::filter_lists::{Choices, Listing, Lists};
use crate::network::Reach;
use crate::page_storage::{PageStore, Stored, size};

const FOLDER: &str = "page-cache";
const LISTS: &str = "filter-lists";
const MB: u64 = 1 << 20;

pub const DEFAULT_MB: u32 = (PageCache::DEFAULT_LIMIT / MB) as u32;
pub const MOST_MB: u32 = 2_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub cookies: usize,
    pub cache: CacheUse,
    pub stored: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CacheUse {
    #[default]
    Unavailable,
    Off,
    On {
        used_mb: u64,
        limit_mb: u32,
    },
}

impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cookies: {}. ", self.cookies)?;
        match self.cache {
            CacheUse::Unavailable => f.write_str("Page cache: unavailable."),
            CacheUse::Off => f.write_str("Page cache: off."),
            CacheUse::On { used_mb, limit_mb } => {
                write!(f, "Page cache: {used_mb} MB of {limit_mb} MB used.")
            },
        }?;
        match self.stored {
            0 => f.write_str(" Stored by pages: nothing."),
            bytes => write!(f, " Stored by pages: {}.", size(bytes)),
        }
    }
}

pub struct SiteData {
    cache: Option<PageCache>,
    lists: Option<Lists>,
    stores: Stores,
    limit_mb: u32,
    reach: Reach,
    pages: PageStore,
    seen: Option<u64>,
    stored: Arc<Vec<Stored>>,
    _watch: Option<NetworkWatch>,
}

impl SiteData {
    pub fn open(
        data_root: &Path,
        limit_mb: u32,
        choices: &Arc<Choices>,
        network: &NetworkSettings,
        wake: armillary::Wake,
    ) -> Self {
        let cache = PageCache::open(&data_root.join(FOLDER), u64::from(limit_mb) * MB)
            .inspect_err(|error| tracing::warn!(%error, "the page cache could not be opened"))
            .ok();
        let mut stores = cache
            .as_ref()
            .map_or_else(|| fetch::session_stores().clone(), PageCache::stores);
        let reach = Reach::open(stores.network(), network);
        let lists = Lists::open(&data_root.join(LISTS), &stores, choices.clone(), wake)
            .inspect_err(|error| tracing::warn!(%error, "filter lists are unavailable"))
            .ok();
        if let Some(lists) = &lists {
            stores.filter = lists.filter().clone();
        }
        let followed = stores.clone();
        let watch = NetworkWatch::start(move || followed.network_changed())
            .inspect_err(|error| tracing::warn!(%error, "network changes go unnoticed"))
            .ok();
        Self {
            cache,
            lists,
            stores,
            limit_mb,
            reach,
            pages: PageStore::at(data_root),
            seen: None,
            stored: Arc::default(),
            _watch: watch,
        }
    }

    pub fn network(&self) -> &Arc<Network> {
        self.reach.network()
    }

    pub fn follow_network(&mut self, chosen: &NetworkSettings) -> bool {
        self.reach.follow(chosen)
    }

    pub fn network_listing(&mut self) -> crate::network::Listing {
        self.reach.listing()
    }

    pub fn stores(&self) -> &Stores {
        &self.stores
    }

    pub fn page_store(&self) -> &PageStore {
        &self.pages
    }

    pub fn stored(&mut self) -> &Arc<Vec<Stored>> {
        let changes = self.pages.changes();
        if self.seen != changes {
            self.seen = changes;
            self.stored = Arc::new(self.pages.list());
        }
        &self.stored
    }

    pub fn forget_site(&self, domain: &str) {
        self.stores.forget_site(domain);
        self.pages.forget_site(domain);
    }

    pub fn set_limit_mb(&mut self, limit_mb: u32) {
        if limit_mb == self.limit_mb {
            return;
        }
        self.limit_mb = limit_mb;
        if let Some(cache) = &self.cache {
            cache.set_limit(u64::from(limit_mb) * MB);
        }
    }

    pub fn filter(&self) -> Arc<ListFilter> {
        let lists = self.lists.as_ref();
        lists.map_or_else(Default::default, |lists| lists.filter().clone())
    }

    pub fn follow_lists(&mut self, choices: &Arc<Choices>) {
        if let Some(lists) = &mut self.lists {
            lists.follow(choices);
        }
    }

    pub fn check_lists(&self) {
        if let Some(lists) = &self.lists {
            lists.check_now();
        }
    }

    pub fn list_news(&self) -> Option<Listing> {
        self.lists.as_ref()?.news()
    }

    pub fn held(&self) -> Held {
        Held {
            cookies: fetch::session_jar().len(),
            cache: match &self.cache {
                None => CacheUse::Unavailable,
                Some(_) if self.limit_mb == 0 => CacheUse::Off,
                Some(cache) => CacheUse::On {
                    used_mb: cache.bytes().div_ceil(MB),
                    limit_mb: self.limit_mb,
                },
            },
            stored: self.stored.iter().map(Stored::bytes).sum(),
        }
    }

    pub fn clear(&self) {
        self.stores.clear();
        self.pages.clear();
    }

    pub fn save(&self) {
        if let Some(Err(error)) = self.cache.as_ref().map(PageCache::save) {
            tracing::warn!(%error, "the page cache could not be saved");
        }
        self.pages.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(root: &Path) -> SiteData {
        let network = NetworkSettings::default();
        SiteData::open(root, DEFAULT_MB, &Arc::default(), &network, Arc::new(|| {}))
    }

    #[test]
    fn the_size_follows_the_setting_and_zero_turns_the_cache_off() {
        let root = tempfile::tempdir().unwrap();
        let mut data = open(root.path());
        assert_eq!(
            data.held().cache,
            CacheUse::On {
                used_mb: 0,
                limit_mb: 320
            }
        );
        assert!(data.stores().cache.enabled());
        data.set_limit_mb(0);
        assert_eq!(data.held().cache, CacheUse::Off);
        assert!(!data.stores().cache.enabled());
        data.set_limit_mb(40);
        assert!(data.stores().cache.enabled());
        assert!(
            data.held()
                .to_string()
                .ends_with("Page cache: 0 MB of 40 MB used. Stored by pages: nothing.")
        );
    }

    #[test]
    fn a_folder_that_cannot_be_opened_leaves_browsing_without_a_cache() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join(FOLDER), b"in the way").unwrap();
        std::fs::write(root.path().join(LISTS), b"in the way").unwrap();
        let data = open(root.path());
        assert_eq!(data.held().cache, CacheUse::Unavailable);
        assert!(!data.stores().cache.enabled());
        assert_eq!(data.list_news(), None);
        data.save();
    }

    #[test]
    fn the_listing_is_handed_out_when_something_changed() {
        let root = tempfile::tempdir().unwrap();
        let mut data = open(root.path());
        assert!(data.list_news().is_some());
        let choices = Arc::new(Choices {
            update: true,
            ..Default::default()
        });
        data.follow_lists(&choices);
        assert_eq!(data.list_news().unwrap().choices, choices);
        data.follow_lists(&Arc::new(Choices::clone(&choices)));
        assert_eq!(data.list_news(), None);
    }
}
