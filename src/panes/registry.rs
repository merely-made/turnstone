use std::borrow::Cow;

use super::{
    PaneComposition, PaneContent, PaneKindId, PaneMultiplicity, PaneSource, SourceRef,
    SourceSelector,
};

#[path = "registry/lookup.rs"]
mod lookup;
#[path = "registry/runtime.rs"]
mod runtime;
#[path = "registry/source_acceptance.rs"]
mod source_acceptance;

pub use runtime::{
    DefinitionRef, define_runtime_pane, remove_runtime_pane, runtime_palette_entries, runtime_pane_ids,
};

pub use crate::application::kind;

pub mod source_schema {
    pub const PERSONA_MEMORY: &str = "turnstone.persona-memory";
    pub const PLACE: &str = "turnstone.place";
    pub const PUBLISHING_TARGET: &str = "turnstone.publishing-target";
    pub const SHARE_TICKET: &str = "turnstone.share-ticket";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedSourceKind {
    Graph,
    Forme,
    Member,
    Settings,
    Session,
    SessionSet,
    Application,
    External(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneSourceShape {
    pub fixed: &'static [FixedSourceKind],
    pub contextual: &'static [SourceSelector],
}

impl PaneSourceShape {
    pub const fn fixed(fixed: &'static [FixedSourceKind]) -> Self {
        Self {
            fixed,
            contextual: &[],
        }
    }

    pub const fn contextual(
        fixed: &'static [FixedSourceKind],
        contextual: &'static [SourceSelector],
    ) -> Self {
        Self { fixed, contextual }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PublishedContext {
    pub graph: bool,
    pub forme: bool,
    pub member: bool,
    pub session: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaneCapabilities {
    pub pointer: bool,
    pub keyboard: bool,
    pub composed_sections: bool,
    pub mixed_surfaces: bool,
    pub publishes: PublishedContext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementPolicy {
    BesideFocused,
    UtilityDrawer,
    FloatNearFocused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewPersistencePolicy {
    RuntimeOnly,
    Blueprint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneRenderer {
    Graph,
    Workbench,
    Document,
    Gloss,
    Roster,
    Inspector,
    Trail,
    Alembic,
    Comms,
    Overmap,
    Publishing,
    SharedKnot,
    DeviceReceipts,
    FrozenProjection,
    Contributed,
    Settings,
    Transcript,
    Arrange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanePaletteEntry {
    pub order: u16,
    pub label: Cow<'static, str>,
}

#[derive(Clone, Debug)]
pub struct PaneDefinition {
    pub id: Cow<'static, str>,
    pub display_name: Cow<'static, str>,
    pub source_shape: PaneSourceShape,
    pub multiplicity: PaneMultiplicity,
    pub capabilities: PaneCapabilities,
    pub default_placement: PlacementPolicy,
    pub config_schema: &'static str,
    pub view_schema: &'static str,
    pub view_persistence: ViewPersistencePolicy,
    pub renderer: PaneRenderer,
    pub palette: Option<PanePaletteEntry>,
    content_factory: Option<fn() -> PaneContent>,
    pub default_source: Option<PaneSource>,
}

impl PaneDefinition {
    pub fn kind_id(&self) -> PaneKindId {
        PaneKindId::new(self.id.to_string())
    }

    pub fn legacy_content(&self) -> Option<PaneContent> {
        if crate::controls::places::Role::parse(&self.id).is_some() {
            return Some(PaneContent::Registered(self.kind_id()));
        }
        self.content_factory.map(|factory| factory())
    }
}

const GRAPH_CONTEXT: &[SourceSelector] = &[SourceSelector::Graph];
const MEMBER_CONTEXT: &[SourceSelector] = &[SourceSelector::Member];
const GRAPH_SESSION_CONTEXT: &[SourceSelector] = &[SourceSelector::Graph, SourceSelector::Session];

const fn capabilities(
    composed_sections: bool,
    mixed_surfaces: bool,
    publishes: PublishedContext,
) -> PaneCapabilities {
    PaneCapabilities {
        pointer: true,
        keyboard: true,
        composed_sections,
        mixed_surfaces,
        publishes,
    }
}

const NONE: PublishedContext = PublishedContext {
    graph: false,
    forme: false,
    member: false,
    session: false,
};
const GRAPH: PublishedContext = PublishedContext {
    graph: true,
    forme: true,
    member: true,
    session: false,
};
const MEMBER: PublishedContext = PublishedContext {
    graph: true,
    forme: false,
    member: true,
    session: false,
};
const SESSION: PublishedContext = PublishedContext {
    graph: false,
    forme: false,
    member: false,
    session: true,
};

macro_rules! pane {
    ($id:expr, $name:expr, $source:expr, $many:expr, $caps:expr, $config:expr, $view:expr, $renderer:expr, $palette:expr, $content:expr) => {
        PaneDefinition {
            id: Cow::Borrowed($id),
            display_name: Cow::Borrowed($name),
            source_shape: $source,
            multiplicity: $many,
            capabilities: $caps,
            default_placement: PlacementPolicy::BesideFocused,
            config_schema: $config,
            view_schema: $view,
            view_persistence: ViewPersistencePolicy::Blueprint,
            renderer: $renderer,
            palette: $palette,
            content_factory: $content,
            default_source: None,
        }
    };
}

pub static BUILTIN_PANES: &[PaneDefinition] = &[
    pane!(
        kind::GRAPH,
        "Map",
        PaneSourceShape::fixed(&[FixedSourceKind::Forme]),
        PaneMultiplicity::Many,
        capabilities(false, true, GRAPH),
        "turnstone.graph.config",
        "turnstone.graph.view",
        PaneRenderer::Graph,
        None,
        Some(|| PaneContent::Orrery)
    ),
    pane!(
        kind::WORKBENCH,
        "Read",
        PaneSourceShape::fixed(&[FixedSourceKind::Forme]),
        PaneMultiplicity::Many,
        capabilities(false, true, GRAPH),
        "turnstone.workbench.config",
        "turnstone.workbench.view",
        PaneRenderer::Workbench,
        Some(PanePaletteEntry {
            order: 50,
            label: Cow::Borrowed("Open Workbench pane")
        }),
        Some(|| PaneContent::Workbench)
    ),
    pane!(
        kind::TILE,
        "Tile",
        PaneSourceShape::fixed(&[FixedSourceKind::Member]),
        PaneMultiplicity::Many,
        capabilities(false, true, MEMBER),
        "turnstone.tile.config",
        "turnstone.tile.view",
        PaneRenderer::Document,
        None,
        None
    ),
    pane!(
        kind::GLOSS,
        "Overview",
        PaneSourceShape::contextual(&[FixedSourceKind::Graph], GRAPH_CONTEXT),
        PaneMultiplicity::Many,
        capabilities(true, false, GRAPH),
        "turnstone.gloss.config",
        "turnstone.gloss.view",
        PaneRenderer::Gloss,
        Some(PanePaletteEntry {
            order: 30,
            label: Cow::Borrowed("Open Overview")
        }),
        Some(|| PaneContent::Gloss(PaneComposition {
            sections: vec!["downloads".into()]
        }))
    ),
    drawer(pane!(
        kind::RESOURCE_NEIGHBORHOOD,
        "Resource neighborhood",
        PaneSourceShape::contextual(&[FixedSourceKind::Graph], GRAPH_CONTEXT),
        PaneMultiplicity::PerSpaceAndContext,
        capabilities(false, false, NONE),
        "turnstone.resource-neighborhood.config",
        "turnstone.resource-neighborhood.view",
        PaneRenderer::Gloss,
        Some(PanePaletteEntry {
            order: 31,
            label: Cow::Borrowed("Explore resource neighborhood")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::RESOURCE_NEIGHBORHOOD)))
    )),
    pane!(
        kind::ROSTER,
        "Roster",
        PaneSourceShape::contextual(&[FixedSourceKind::Graph], GRAPH_CONTEXT),
        PaneMultiplicity::PerSpaceAndContext,
        capabilities(false, false, GRAPH),
        "turnstone.roster.config",
        "turnstone.roster.view",
        PaneRenderer::Roster,
        Some(PanePaletteEntry {
            order: 10,
            label: Cow::Borrowed("Open Roster pane")
        }),
        Some(|| PaneContent::Roster)
    ),
    drawer(pane!(
        kind::INSPECTOR,
        "Inspect",
        PaneSourceShape::contextual(&[FixedSourceKind::Member], MEMBER_CONTEXT),
        PaneMultiplicity::PerSpaceAndContext,
        capabilities(false, false, MEMBER),
        "turnstone.inspector.config",
        "turnstone.inspector.view",
        PaneRenderer::Inspector,
        Some(PanePaletteEntry {
            order: 40,
            label: Cow::Borrowed("Open Inspector pane")
        }),
        Some(|| PaneContent::Inspector)
    )),
    drawer(pane!(
        kind::TRAIL,
        "Memory",
        PaneSourceShape::contextual(
            &[FixedSourceKind::Graph, FixedSourceKind::Session],
            GRAPH_SESSION_CONTEXT
        ),
        PaneMultiplicity::PerSpaceAndContext,
        capabilities(false, false, GRAPH),
        "turnstone.trail.config",
        "turnstone.trail.view",
        PaneRenderer::Trail,
        Some(PanePaletteEntry {
            order: 20,
            label: Cow::Borrowed("Open Memory pane")
        }),
        Some(|| PaneContent::Trail)
    )),
    pane!(
        kind::ALEMBIC,
        "Alembic",
        PaneSourceShape::fixed(&[
            FixedSourceKind::Application,
            FixedSourceKind::External(source_schema::PERSONA_MEMORY)
        ]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.alembic.config",
        "turnstone.alembic.view",
        PaneRenderer::Alembic,
        None,
        Some(|| PaneContent::Alembic)
    ),
    pane!(
        kind::COMMS,
        "Places / Co-op",
        PaneSourceShape::fixed(&[
            FixedSourceKind::Session,
            FixedSourceKind::External(source_schema::PLACE)
        ]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, SESSION),
        "turnstone.comms.config",
        "turnstone.comms.view",
        PaneRenderer::Comms,
        None,
        Some(|| PaneContent::Comms)
    ),
    pane!(
        kind::OVERMAP,
        "Overmap",
        PaneSourceShape::fixed(&[FixedSourceKind::SessionSet]),
        PaneMultiplicity::PerSpace,
        capabilities(true, false, SESSION),
        "turnstone.overmap.config",
        "turnstone.overmap.view",
        PaneRenderer::Overmap,
        Some(PanePaletteEntry {
            order: 70,
            label: Cow::Borrowed("Open Overmap pane")
        }),
        Some(|| PaneContent::Overmap(Default::default()))
    ),
    pane!(
        kind::PUBLISHING,
        "Publishing",
        PaneSourceShape::fixed(&[FixedSourceKind::External(source_schema::PUBLISHING_TARGET)]),
        PaneMultiplicity::Many,
        capabilities(false, false, NONE),
        "turnstone.publishing.config",
        "turnstone.publishing.view",
        PaneRenderer::Publishing,
        Some(PanePaletteEntry {
            order: 90,
            label: Cow::Borrowed("Open Publishing pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::PUBLISHING)))
    ),
    pane!(
        kind::SHARED_KNOT,
        "Shared document",
        PaneSourceShape::fixed(&[FixedSourceKind::External(source_schema::SHARE_TICKET)]),
        PaneMultiplicity::Many,
        capabilities(false, false, NONE),
        "turnstone.shared-knot.config",
        "turnstone.shared-knot.view",
        PaneRenderer::SharedKnot,
        Some(PanePaletteEntry {
            order: 100,
            label: Cow::Borrowed("Open Shared document pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::SHARED_KNOT)))
    ),
    pane!(
        kind::DEVICE_RECEIPTS,
        "Device Receipts",
        PaneSourceShape::fixed(&[FixedSourceKind::Application]),
        PaneMultiplicity::PerSpace,
        capabilities(false, false, NONE),
        "turnstone.device-receipts.config",
        "turnstone.device-receipts.view",
        PaneRenderer::DeviceReceipts,
        Some(PanePaletteEntry {
            order: 105,
            label: Cow::Borrowed("Open Device Receipts pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::DEVICE_RECEIPTS)))
    ),
    pane!(
        kind::FROZEN_PROJECTION,
        "Frozen Projection",
        PaneSourceShape::fixed(&[FixedSourceKind::Application]),
        PaneMultiplicity::PerSpace,
        capabilities(false, false, NONE),
        "turnstone.frozen-projection.config",
        "turnstone.frozen-projection.view",
        PaneRenderer::FrozenProjection,
        Some(PanePaletteEntry {
            order: 106,
            label: Cow::Borrowed("Open Frozen Projection pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::FROZEN_PROJECTION)))
    ),
    pane!(
        kind::HOCKET,
        "Hocket",
        PaneSourceShape::fixed(&[FixedSourceKind::Application]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.hocket.config",
        "turnstone.hocket.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::personae::PANE_KIND,
        kind::personae::LABEL,
        PaneSourceShape::fixed(&[FixedSourceKind::External(kind::personae::SOURCE_SCHEMA)]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.personae.config",
        "turnstone.personae.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::structured_source::PANE_KIND,
        kind::structured_source::LABEL,
        PaneSourceShape::fixed(&[FixedSourceKind::External(kind::structured_source::SOURCE_SCHEMA)]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.structured-source.config",
        "turnstone.structured-source.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::zoom_dial::PANE_KIND,
        kind::zoom_dial::LABEL,
        PaneSourceShape::fixed(&[FixedSourceKind::External(kind::zoom_dial::SOURCE_SCHEMA)]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.zoom-dial.config",
        "turnstone.zoom-dial.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::personal_meres::PANE_KIND,
        kind::personal_meres::LABEL,
        PaneSourceShape::fixed(&[FixedSourceKind::External(kind::personal_meres::SOURCE_SCHEMA)]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.personal-meres.config",
        "turnstone.personal-meres.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::resident_graph::PANE_KIND,
        kind::resident_graph::LABEL,
        PaneSourceShape::fixed(&[FixedSourceKind::External(kind::resident_graph::SOURCE_SCHEMA)]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.resident-graph.config",
        "turnstone.resident-graph.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::invited_graph::PANE_KIND,
        kind::invited_graph::LABEL,
        PaneSourceShape::fixed(&[FixedSourceKind::External(kind::invited_graph::SOURCE_SCHEMA)]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.invited-graph.config",
        "turnstone.invited-graph.view",
        PaneRenderer::Contributed,
        None,
        None
    ),
    pane!(
        kind::SETTINGS,
        "Settings",
        PaneSourceShape::fixed(&[FixedSourceKind::Settings]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.settings.config",
        "turnstone.settings.view",
        PaneRenderer::Settings,
        Some(PanePaletteEntry {
            order: 80,
            label: Cow::Borrowed("Open Settings pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::SETTINGS)))
    ),
    drawer(pane!(
        kind::ARRANGE,
        "Arrange",
        PaneSourceShape::fixed(&[FixedSourceKind::Graph]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, GRAPH),
        "turnstone.arrange.config",
        "turnstone.arrange.view",
        PaneRenderer::Arrange,
        Some(PanePaletteEntry {
            order: 82,
            label: Cow::Borrowed("Open Arrange pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::ARRANGE)))
    )),
    pane!(
        kind::TRANSCRIPT,
        "Transcript",
        PaneSourceShape::fixed(&[FixedSourceKind::Settings]),
        PaneMultiplicity::PerSpaceAndSource,
        capabilities(false, false, NONE),
        "turnstone.transcript.config",
        "turnstone.transcript.view",
        PaneRenderer::Transcript,
        Some(PanePaletteEntry {
            order: 85,
            label: Cow::Borrowed("Open Transcript pane")
        }),
        Some(|| PaneContent::Registered(PaneKindId::new(kind::TRANSCRIPT)))
    ),
];

use lookup::drawer;
pub use lookup::{
    builtin_palette_entries, is_utility_drawer_kind, legacy_pane_content, pane_definition,
    pane_palette_entries,
};

#[cfg(test)]
#[path = "registry/tests.rs"]
mod tests;
