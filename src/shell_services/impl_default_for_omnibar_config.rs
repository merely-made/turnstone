use super::*;

impl Default for OmnibarConfig {
    fn default() -> Self {
        Self {
            placement: ChromePlacement::Overlay,
            row_limit: 10,
            default_scope: OmnibarScope::Address,
            enter_page: crate::ui::web_search::ENTER_FROM_PAGE,
            enter_map: crate::ui::web_search::ENTER_FROM_MAP,
            search: None,
            search_template: None,
            context_width: 320,
            context_rows: 9,
        }
    }
}
