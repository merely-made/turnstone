use std::collections::HashMap;

use fetch::Asker;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct ContentLink {
    pub source: Uuid,
    pub url: String,
    pub asker: Asker,
}

#[derive(Default)]
struct Visited {
    opener: Option<Uuid>,
    askers: HashMap<String, Asker>,
}

#[derive(Default)]
pub struct PageAskers(HashMap<Uuid, Visited>);

impl PageAskers {
    pub fn note(&mut self, node: Uuid, url: &str, asker: Asker) {
        let visited = self.0.entry(node).or_default();
        visited.askers.insert(url.to_owned(), asker);
    }

    pub fn opened(&mut self, node: Uuid, opener: Uuid) {
        self.0.entry(node).or_insert_with(|| Visited {
            opener: Some(opener),
            ..Visited::default()
        });
    }

    pub fn of(&self, node: Uuid, url: &str) -> Asker {
        let first = self.0.get(&node);
        std::iter::successors(first, |visited| self.0.get(&visited.opener?))
            .take(self.0.len())
            .find_map(|visited| visited.askers.get(url))
            .cloned()
            .unwrap_or_default()
    }
}

impl crate::app::App {
    pub(crate) fn page_opened(
        &mut self,
        node: Uuid,
        url: &str,
        link: Option<(Uuid, bool)>,
        asker: Asker,
    ) {
        if let Some((source, new_surface)) = link {
            self.page_askers.opened(node, source);
            if !new_surface {
                self.page_windows.follow(source, node);
            }
        }
        self.page_askers.note(node, url, asker);
    }

    pub(crate) fn asker_in(&self, node: Uuid, told: Option<Asker>) -> Asker {
        told.filter(|asker| !asker.origin.is_empty())
            .unwrap_or_else(|| {
                let page = self.page_address(node).unwrap_or_default();
                Asker::page_without_referrer(page)
            })
    }
}

#[cfg(test)]
#[path = "page_askers/tests.rs"]
mod tests;
