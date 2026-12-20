use super::Suggestion;
use crate::shell_services::OmnibarConfig;
pub use pandect::OmnibarEnter;

pub const ENTER_FROM_PAGE: OmnibarEnter = OmnibarEnter::Web;
pub const ENTER_FROM_MAP: OmnibarEnter = OmnibarEnter::Graph;

pub const CUSTOM_PROVIDER: &str = "custom";
pub const QUERY_SLOT: &str = "%s";

pub struct SearchPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub template: &'static str,
}

pub const SEARCH_PRESETS: &[SearchPreset] = &[
    SearchPreset {
        id: "duckduckgo",
        label: "DuckDuckGo",
        template: "https://duckduckgo.com/?q=%s",
    },
    SearchPreset {
        id: "duckduckgo-html",
        label: "DuckDuckGo HTML (no JavaScript)",
        template: "https://html.duckduckgo.com/html/?q=%s",
    },
    SearchPreset {
        id: "brave",
        label: "Brave",
        template: "https://search.brave.com/search?q=%s",
    },
    SearchPreset {
        id: "kagi",
        label: "Kagi",
        template: "https://kagi.com/search?q=%s",
    },
    SearchPreset {
        id: "startpage",
        label: "Startpage",
        template: "https://www.startpage.com/sp/search?query=%s",
    },
    SearchPreset {
        id: "wikipedia",
        label: "Wikipedia",
        template: "https://en.wikipedia.org/w/index.php?search=%s",
    },
];

pub fn is_search_template(template: &str) -> bool {
    template.contains(QUERY_SLOT)
        && crate::browse::is_http_address(&template.replace(QUERY_SLOT, "q"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchProvider {
    pub label: String,
    pub template: String,
}

impl SearchProvider {
    pub fn resolve(id: Option<&str>, custom: Option<&str>) -> Option<Self> {
        let id = id?;
        if id == CUSTOM_PROVIDER {
            return custom
                .filter(|template| is_search_template(template))
                .map(|template| Self {
                    label: "your search address".into(),
                    template: template.to_string(),
                });
        }
        SEARCH_PRESETS
            .iter()
            .find(|preset| preset.id == id)
            .map(|preset| Self {
                label: preset.label.into(),
                template: preset.template.into(),
            })
    }

    pub fn url(&self, query: &str) -> String {
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        self.template.replace(QUERY_SLOT, &encoded)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebTarget {
    pub provider: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebLane {
    pub leads: bool,
    pub provider: Option<SearchProvider>,
}

impl WebLane {
    pub fn resolve(config: &OmnibarConfig, from_page: bool) -> Self {
        let enter = if from_page {
            config.enter_page
        } else {
            config.enter_map
        };
        Self {
            leads: enter == OmnibarEnter::Web,
            provider: SearchProvider::resolve(
                config.search.as_deref(),
                config.search_template.as_deref(),
            ),
        }
    }

    pub fn row(&self, query: &str) -> Suggestion {
        Suggestion::Web {
            query: query.to_string(),
            target: self.provider.as_ref().map(|provider| WebTarget {
                provider: provider.label.clone(),
                url: provider.url(query),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_resolves_from_a_preset_or_a_valid_custom_template() {
        assert_eq!(SearchProvider::resolve(None, None), None);
        assert_eq!(SearchProvider::resolve(Some("unknown"), None), None);
        let kagi = SearchProvider::resolve(Some("kagi"), None).unwrap();
        assert_eq!(kagi.url("rust traits & more"), "https://kagi.com/search?q=rust+traits+%26+more");
        let custom = Some("https://search.example/?q=%s");
        assert_eq!(
            SearchProvider::resolve(Some(CUSTOM_PROVIDER), custom).unwrap().url("a b"),
            "https://search.example/?q=a+b"
        );
        for bad in ["https://search.example/", "javascript:alert(%s)", "%s"] {
            assert_eq!(SearchProvider::resolve(Some(CUSTOM_PROVIDER), Some(bad)), None, "{bad}");
        }
        assert!(SEARCH_PRESETS.iter().all(|preset| is_search_template(preset.template)));
    }

    #[test]
    fn html_search_is_opt_in_and_encodes_a_single_query() {
        let query = "C++ & café #1";
        let provider = SearchProvider::resolve(Some("duckduckgo-html"), None).unwrap();
        assert_eq!(provider.url(query), "https://html.duckduckgo.com/html/?q=C%2B%2B+%26+caf%C3%A9+%231");
        let standard = SearchProvider::resolve(Some("duckduckgo"), None).unwrap();
        assert_eq!(standard.url("rust"), "https://duckduckgo.com/?q=rust");
        assert!(WebLane::resolve(&OmnibarConfig::default(), true).provider.is_none());
    }

    #[test]
    fn the_lane_follows_the_focus_the_line_opened_from() {
        let config = OmnibarConfig {
            search: Some("brave".into()),
            ..OmnibarConfig::default()
        };
        assert!(WebLane::resolve(&config, true).leads);
        assert!(!WebLane::resolve(&config, false).leads);
        let Suggestion::Web { target, .. } = WebLane::resolve(&config, true).row("owls") else {
            panic!("a web row");
        };
        assert_eq!(target.unwrap().url, "https://search.brave.com/search?q=owls");
        let Suggestion::Web { target, .. } = WebLane::default().row("owls") else {
            panic!("a web row");
        };
        assert_eq!(target, None);
    }
}
