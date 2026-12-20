use std::{cell::RefCell, ops::Deref, sync::Arc};

use super::{PaneDefinition, PaneKindId};

#[derive(Clone, Debug)]
pub enum DefinitionRef {
    Builtin(&'static PaneDefinition),
    Runtime(Arc<PaneDefinition>),
}

impl Deref for DefinitionRef {
    type Target = PaneDefinition;
    fn deref(&self) -> &PaneDefinition {
        match self {
            Self::Builtin(definition) => definition,
            Self::Runtime(definition) => definition,
        }
    }
}

const RUNTIME_ORDER: u16 = 100;

thread_local! {
    static RUNTIME: RefCell<Vec<Arc<PaneDefinition>>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn runtime_pane(id: &str) -> Option<DefinitionRef> {
    RUNTIME.with_borrow(|table| {
        table
            .iter()
            .find(|definition| definition.id == id)
            .cloned()
            .map(DefinitionRef::Runtime)
    })
}

pub fn define_runtime_pane(definition: PaneDefinition) {
    RUNTIME.with_borrow_mut(|table| {
        let definition = Arc::new(definition);
        match table.iter().position(|d| d.id == definition.id) {
            Some(at) => table[at] = definition,
            None => table.push(definition),
        }
    });
}

pub fn remove_runtime_pane(id: &str) -> bool {
    RUNTIME.with_borrow_mut(|table| {
        let before = table.len();
        table.retain(|definition| definition.id != id);
        table.len() != before
    })
}

pub fn runtime_pane_ids() -> Vec<String> {
    RUNTIME.with_borrow(|table| table.iter().map(|d| d.id.to_string()).collect())
}

pub fn runtime_palette_entries() -> Vec<(String, PaneKindId)> {
    let mut entries: Vec<_> = RUNTIME.with_borrow(|table| {
        table
            .iter()
            .filter_map(|definition| {
                let entry = definition.palette.as_ref()?;
                Some((entry.order, entry.label.to_string(), definition.kind_id()))
            })
            .collect()
    });
    entries.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    entries
        .into_iter()
        .map(|(_, label, kind)| (label, kind))
        .collect()
}

impl PaneDefinition {
    pub fn runtime_contributed(
        id: String,
        display_name: String,
        palette_label: String,
        source_shape: super::PaneSourceShape,
        config_schema: &'static str,
        view_schema: &'static str,
        source: super::PaneSource,
    ) -> Self {
        use std::borrow::Cow;

        use super::{
            PaneCapabilities, PaneMultiplicity, PanePaletteEntry,
            PaneRenderer, PlacementPolicy, PublishedContext,
            ViewPersistencePolicy,
        };
        const NONE: PublishedContext = PublishedContext {
            graph: false,
            forme: false,
            member: false,
            session: false,
        };
        Self {
            id: Cow::Owned(id),
            display_name: Cow::Owned(display_name),
            source_shape,
            multiplicity: PaneMultiplicity::PerSpaceAndSource,
            capabilities: PaneCapabilities {
                pointer: true,
                keyboard: true,
                composed_sections: false,
                mixed_surfaces: false,
                publishes: NONE,
            },
            default_placement: PlacementPolicy::BesideFocused,
            config_schema,
            view_schema,
            view_persistence: ViewPersistencePolicy::Blueprint,
            renderer: PaneRenderer::Contributed,
            palette: Some(PanePaletteEntry {
                order: RUNTIME_ORDER,
                label: Cow::Owned(palette_label),
            }),
            content_factory: None,
            default_source: Some(source),
        }
    }
}
