use std::borrow::Cow;

use super::{
    BUILTIN_PANES, DefinitionRef, PaneContent, PaneDefinition, PaneKindId, PanePaletteEntry,
    PlacementPolicy, runtime,
};

pub fn pane_definition(id: &str) -> Option<DefinitionRef> {
    if let Some(role)=crate::controls::places::Role::parse(id) {
        let mut def=BUILTIN_PANES.iter().find(|d|d.id==super::kind::SETTINGS)?.clone();
        def.id=Cow::Owned(id.into());
        def.display_name=Cow::Borrowed(role.label());
        def.palette=None;
        def.content_factory=None;
        return Some(DefinitionRef::Runtime(std::sync::Arc::new(def)))
    }
    BUILTIN_PANES
        .iter()
        .find(|definition| definition.id == id)
        .map(DefinitionRef::Builtin)
        .or_else(|| runtime::runtime_pane(id))
}

pub fn builtin_palette_entries() -> Vec<(&'static str, PaneKindId)> {
    let mut panes: Vec<_> = BUILTIN_PANES
        .iter()
        .filter_map(|definition| match &definition.palette {
            Some(PanePaletteEntry {
                order,
                label: Cow::Borrowed(label),
            }) => Some((*order, *label, definition.kind_id())),
            _ => None,
        })
        .collect();
    panes.sort_by_key(|(order, _, _)| *order);
    panes
        .into_iter()
        .map(|(_, label, kind)| (label, kind))
        .collect()
}

pub fn pane_palette_entries() -> Vec<(String, PaneKindId)> {
    let mut entries: Vec<_> = builtin_palette_entries()
        .into_iter()
        .map(|(label, kind)| (label.to_string(), kind))
        .collect();
    entries.extend(runtime::runtime_palette_entries());
    entries
}

pub fn legacy_pane_content(id: &PaneKindId) -> Option<PaneContent> {
    if crate::controls::places::Role::parse(id.as_str()).is_some() {
        return Some(PaneContent::Registered(id.clone()));
    }
    pane_definition(id.as_str())?.legacy_content()
}

pub(super) const fn drawer(mut pane: PaneDefinition) -> PaneDefinition {
    pane.default_placement = PlacementPolicy::UtilityDrawer;
    pane
}

pub fn is_utility_drawer_kind(id: &str) -> bool {
    pane_definition(id)
        .is_some_and(|pane| pane.default_placement == PlacementPolicy::UtilityDrawer)
}
