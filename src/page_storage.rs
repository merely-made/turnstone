use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use document_session_api::WindowId;
use genet_page_storage::{Limits, PageStorage, StorageKey};
use uuid::Uuid;

use crate::sites::domain_of;

const FOLDER: &str = "page-storage";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub origin: String,
    pub inside: Option<String>,
    pub items: usize,
    pub text: u64,
    pub databases: u64,
}

impl Stored {
    pub fn bytes(&self) -> u64 {
        self.text + self.databases
    }

    pub fn belongs_to(&self, domain: &str) -> bool {
        let top = self.inside.as_deref();
        [Some(self.origin.as_str()), top]
            .into_iter()
            .flatten()
            .any(|site| domain_of(site) == domain)
    }
}

impl std::fmt::Display for Stored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.origin)?;
        if let Some(top) = &self.inside {
            write!(f, " inside {top}")?;
        }
        if self.items > 0 {
            let plural = if self.items == 1 { "" } else { "s" };
            write!(f, " · {} item{plural}, {}", self.items, size(self.text))?;
        }
        if self.databases > 0 {
            write!(f, " · databases, {}", size(self.databases))?;
        }
        Ok(())
    }
}

pub fn size(bytes: u64) -> String {
    match bytes {
        0..1_024 => format!("{bytes} bytes"),
        1_024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1_024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

#[derive(Clone)]
pub struct PageStore {
    folder: Arc<Path>,
    opened: Arc<OnceLock<PageStorage>>,
}

impl PageStore {
    pub fn at(data_root: &Path) -> Self {
        Self {
            folder: data_root.join(FOLDER).into(),
            opened: Arc::default(),
        }
    }

    pub fn storage(&self) -> &PageStorage {
        self.opened.get_or_init(|| {
            let limits = Limits::default();
            PageStorage::open(&self.folder, limits).unwrap_or_else(|error| {
                tracing::warn!(%error, "what pages store will be gone when Turnstone closes");
                PageStorage::in_memory(limits)
            })
        })
    }

    fn found(&self) -> Option<&PageStorage> {
        let exists = self.opened.get().is_some() || self.folder.is_dir();
        exists.then(|| self.storage())
    }

    pub fn changes(&self) -> Option<u64> {
        self.found().map(PageStorage::changes)
    }

    pub fn list(&self) -> Vec<Stored> {
        let held = self.found().map(PageStorage::held).transpose();
        let held = held.unwrap_or_else(|error| {
            tracing::warn!(%error, "what pages store could not be listed");
            None
        });
        let mut list = BTreeMap::new();
        for (key, held) in held.unwrap_or_default() {
            let StorageKey { origin, inside } = StorageKey::read(&key);
            let place = (origin.to_owned(), inside.map(str::to_owned));
            let sum: &mut (usize, u64, u64) = list.entry(place).or_default();
            sum.0 += held.local.items;
            sum.1 += held.bytes() - held.databases;
            sum.2 += held.databases;
        }
        let stored = list.into_iter().map(|((origin, inside), sum)| Stored {
            origin,
            inside,
            items: sum.0,
            text: sum.1,
            databases: sum.2,
        });
        stored.filter(|stored| stored.bytes() > 0).collect()
    }

    pub fn forget_site(&self, domain: &str) {
        self.forget(|key| {
            domain_of(key.origin) == domain
                || key.inside.is_some_and(|top| domain_of(top) == domain)
        });
    }

    pub fn clear(&self) {
        self.forget(|_| true);
    }

    fn forget(&self, wanted: impl Fn(StorageKey<'_>) -> bool) {
        let gone = self.found().map(|storage| storage.forget(wanted));
        if let Some(Err(error)) = gone {
            tracing::warn!(%error, "some of what pages store could not be removed");
        }
    }

    pub fn save(&self) {
        if let Some(storage) = self.opened.get() {
            storage.flush();
        }
    }
}

#[derive(Default)]
pub struct PageWindows(HashMap<Uuid, WindowId>);

impl PageWindows {
    pub fn of(&mut self, node: Uuid) -> WindowId {
        *self.0.entry(node).or_default()
    }

    #[cfg(feature = "scripted-webgl")]
    pub(crate) fn attach(&mut self, node: Uuid, window: WindowId) {
        self.0.insert(node, window);
    }

    pub fn follow(&mut self, source: Uuid, node: Uuid) {
        let window = self.of(source);
        self.0.insert(node, window);
    }
}

#[cfg(test)]
#[path = "page_storage/tests.rs"]
mod tests;
