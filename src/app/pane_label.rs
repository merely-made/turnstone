use super::*;

pub(super) fn pane_label(content: &PaneContent) -> String {
    crate::panes::pane_definition(content.kind_id().as_str())
        .map(|definition| definition.display_name.to_string())
        .unwrap_or_else(|| content.tag().to_string())
}
