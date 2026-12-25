use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::site_settings::SiteSettings;
use super::web_facets::web_origin;

const OLD_FILE: &str = "browser_nodes.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BrowserNodeState {
    #[serde(default)]
    pub scroll: Option<(f32, f32)>,
    #[serde(default)]
    pub form_draft: Option<String>,
    #[serde(default)]
    pub viewer_override: Option<String>,
    #[serde(default)]
    pub compat_mode: bool,
    #[serde(default)]
    pub content_on: bool,
    #[serde(default)]
    pub page_scale: Option<f32>,
}

impl BrowserNodeState {
    pub fn is_empty(&self) -> bool {
        self.scroll.is_none()
            && self.form_draft.is_none()
            && self.viewer_override.is_none()
            && !self.compat_mode
            && !self.content_on
            && self.page_scale.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BrowserNodeStates {
    #[serde(default)]
    pub nodes: BTreeMap<Uuid, BrowserNodeState>,
    #[serde(default)]
    pub(crate) sites: BTreeMap<String, SiteSettings>,
}

impl BrowserNodeStates {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, node_id: Uuid) -> Option<&BrowserNodeState> {
        self.nodes.get(&node_id)
    }

    pub fn entry(&mut self, node_id: Uuid) -> &mut BrowserNodeState {
        self.nodes.entry(node_id).or_default()
    }

    pub fn remove(&mut self, node_id: Uuid) -> Option<BrowserNodeState> {
        self.nodes.remove(&node_id)
    }

    pub fn site_of(&self, address: &str) -> Option<&SiteSettings> {
        if self.sites.is_empty() {
            return None;
        }
        self.sites.get(&web_origin(address)?)
    }

    pub(crate) fn edit_site(&mut self, origin: &str, edit: impl FnOnce(&mut SiteSettings)) {
        let mut settings = self.sites.remove(origin).unwrap_or_default();
        edit(&mut settings);
        if settings.set() > 0 {
            self.sites.insert(origin.to_owned(), settings);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sites.is_empty() && self.nodes.values().all(BrowserNodeState::is_empty)
    }
}

pub(super) fn refuse_old_file(
    session_dir: &Path,
    facets: Option<&pandect::NodeFacetStore>,
) -> Result<(), String> {
    let path = session_dir.join(OLD_FILE);
    if !path.exists()
        || facets.is_some_and(|facets| !super::web_facets::read_web_states(facets).is_empty())
    {
        return Ok(());
    }
    let empty = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|saved| {
            saved["nodes"]
                .as_object()
                .is_some_and(|nodes| nodes.is_empty())
        });
    if empty {
        return Ok(());
    }
    Err(crate::old_form::refusal(
        &path,
        "browser state outside facets.json",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_node_reads_as_no_state() {
        let mut states = BrowserNodeStates::new();
        states.entry(Uuid::from_u128(0xa)).compat_mode = true;
        assert!(states.get(Uuid::from_u128(0xdead)).is_none());
    }

    #[test]
    fn a_site_is_found_by_any_of_its_addresses_until_nothing_is_set() {
        let mut states = BrowserNodeStates::new();
        states.edit_site("https://example.test", |site| site.zoom = Some(1.5));
        let zoom = |states: &BrowserNodeStates, address| states.site_of(address)?.zoom;
        assert_eq!(zoom(&states, "https://EXAMPLE.test:443/a?b#c"), Some(1.5));
        for other in [
            "http://example.test/",
            "https://www.example.test/",
            "mere://notes/1",
        ] {
            assert_eq!(zoom(&states, other), None);
        }
        states.edit_site("https://example.test", |site| site.zoom = None);
        assert!(states.is_empty());
    }
}
