use serde::{Deserialize, Serialize};

mod blueprint;
pub mod drawer;
mod fit;
pub mod minimums;
pub mod named;
mod layout;
mod legacy_bridge;
mod projection;
mod reading_fit;
pub use fit::{PaneMinimum, PaneMinimums, StageProjection};
pub use reading_fit::compact_reading;
mod record;
mod registry;
mod stage;
pub use record::WorkspaceRecord;
mod rail;
pub mod roster;
pub use rail::*;
pub use stage::*;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod workspace_blueprint;
pub(crate) mod workspace_bridge;
#[cfg(not(target_arch = "wasm32"))]
mod workspace_store;

#[cfg(not(target_arch = "wasm32"))]
pub mod store;

#[cfg(test)]
mod blueprint_tests;
#[cfg(test)]
mod tests;

pub use blueprint::*;
pub(crate) use layout::path_for_pane_id;
pub use legacy_bridge::blueprint_from_frisket;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use projection::pane_projection_ids;
pub use projection::{
    project_frisket, project_frisket_with, project_space_blueprint,
    project_space_blueprint_with_float_layer,
};
pub use registry::*;

pub use incipit::{GraphId, SessionId};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const STAGE: &str = "pre-alpha";

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrisketId(pub String);

impl FrisketId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PaneId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneComposition {
    #[serde(default)]
    pub sections: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaneContent {
    Workbench,
    Orrery,
    Gloss(PaneComposition),
    Roster,
    Inspector,
    Trail,
    Comms,
    Alembic,
    Overmap(PaneComposition),
    Registered(PaneKindId),
    Tile(uuid::Uuid),
}

impl PaneContent {
    pub fn kind_id(&self) -> PaneKindId {
        let id = match self {
            PaneContent::Workbench => kind::WORKBENCH,
            PaneContent::Orrery => kind::GRAPH,
            PaneContent::Gloss(_) => kind::GLOSS,
            PaneContent::Roster => kind::ROSTER,
            PaneContent::Inspector => kind::INSPECTOR,
            PaneContent::Trail => kind::TRAIL,
            PaneContent::Comms => kind::COMMS,
            PaneContent::Alembic => kind::ALEMBIC,
            PaneContent::Overmap(_) => kind::OVERMAP,
            PaneContent::Registered(kind) => return kind.clone(),
            PaneContent::Tile(_) => kind::TILE,
        };
        PaneKindId::new(id)
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Orrery => "Map",
            Self::Workbench => "Read",
            Self::Inspector => "Inspect",
            Self::Roster => "Roster",
            Self::Trail => "Memory",
            Self::Comms => "Places / Co-op",
            Self::Gloss(_) => "Overview",
            Self::Alembic => "Alembic",
            Self::Overmap(_) => "Overmap",
            Self::Tile(_) => "Document",
            Self::Registered(kind) => registry::BUILTIN_PANES
                .iter()
                .find(|definition| definition.id == kind.as_str())
                .and_then(|definition| match &definition.display_name {
                    std::borrow::Cow::Borrowed(name) => Some(*name),
                    std::borrow::Cow::Owned(_) => None,
                })
                .unwrap_or_else(|| kind.as_str()),
        }
    }

    pub fn display_label(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Registered(kind) => {
                let builtin = self.label();
                if builtin != kind.as_str() {
                    std::borrow::Cow::Borrowed(builtin)
                } else {
                    pane_definition(kind.as_str())
                        .map_or(std::borrow::Cow::Borrowed(builtin), |definition| {
                            std::borrow::Cow::Owned(definition.display_name.to_string())
                        })
                }
            },
            _ => std::borrow::Cow::Borrowed(self.label()),
        }
    }
    pub fn tag(&self) -> &str {
        match self {
            PaneContent::Workbench => "workbench",
            PaneContent::Orrery => "orrery",
            PaneContent::Gloss(_) => "gloss",
            PaneContent::Roster => "roster",
            PaneContent::Inspector => "inspector",
            PaneContent::Trail => "trail",
            PaneContent::Comms => "comms",
            PaneContent::Alembic => "alembic",
            PaneContent::Overmap(_) => "overmap",
            PaneContent::Registered(kind) => kind.as_str(),
            PaneContent::Tile(_) => "tile",
        }
    }

    pub fn composition(&self) -> Option<&PaneComposition> {
        match self {
            PaneContent::Gloss(cfg) | PaneContent::Overmap(cfg) => Some(cfg),
            _ => None,
        }
    }

    pub(crate) fn uses_gloss_renderer(&self) -> bool {
        match self {
            Self::Gloss(_) => true,
            Self::Registered(id) => pane_definition(id.as_str())
                .is_some_and(|definition| definition.renderer == PaneRenderer::Gloss),
            _ => false,
        }
    }

    pub fn composition_mut(&mut self) -> Option<&mut PaneComposition> {
        match self {
            PaneContent::Gloss(cfg) | PaneContent::Overmap(cfg) => Some(cfg),
            _ => None,
        }
    }

    pub fn follows_active_graph(&self) -> bool {
        match self {
            PaneContent::Orrery
            | PaneContent::Workbench
            | PaneContent::Gloss(_)
            | PaneContent::Roster
            | PaneContent::Inspector
            | PaneContent::Trail
            | PaneContent::Tile(_) => true,
            PaneContent::Registered(kind) => {
                pane_definition(kind.as_str()).is_some_and(|definition| {
                    definition
                        .source_shape
                        .fixed
                        .contains(&FixedSourceKind::Graph)
                })
            },
            PaneContent::Comms | PaneContent::Alembic | PaneContent::Overmap(_) => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PaneNode {
    Workspace(Box<workspace_bridge::OuterWorkspace>),
    Split {
        axis: SplitAxis,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
    Leaf {
        pane_id: PaneId,
        content: PaneContent,
        #[serde(default)]
        graph_id: GraphId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SplitChoice {
    Child(usize),
    First,
    Second,
}

pub type SplitPath = Vec<SplitChoice>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrisketLayout {
    pub id: FrisketId,
    pub label: String,
    pub root: PaneNode,
}

impl Default for FrisketLayout {
    fn default() -> Self {
        FrisketLayout {
            id: FrisketId::new("content"),
            label: "content".to_string(),
            root: PaneNode::Workspace(Box::new(workspace_bridge::OuterWorkspace::single(
                0,
                "Orrery".into(),
                (PaneContent::Orrery, GraphId::nil()),
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertSide {
    Left,
    Right,
    Above,
    Below,
}

impl InsertSide {
    pub(crate) fn split_axis(self) -> SplitAxis {
        match self {
            Self::Left | Self::Right => SplitAxis::Horizontal,
            Self::Above | Self::Below => SplitAxis::Vertical,
        }
    }

    pub(crate) fn new_is_first(self) -> bool {
        matches!(self, Self::Left | Self::Above)
    }
}
