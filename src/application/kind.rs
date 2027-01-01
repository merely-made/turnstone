pub const GRAPH: &str = "turnstone.graph";
pub const WORKBENCH: &str = "turnstone.workbench";
pub const TILE: &str = "turnstone.tile";
pub const GLOSS: &str = "turnstone.gloss";
pub const RESOURCE_NEIGHBORHOOD: &str = "turnstone.resource-neighborhood";
pub const ROSTER: &str = "turnstone.roster";
pub const INSPECTOR: &str = "turnstone.inspector";
pub const TRAIL: &str = "turnstone.trail";
pub const ALEMBIC: &str = "turnstone.alembic";
pub const COMMS: &str = "turnstone.comms";
pub const OVERMAP: &str = "turnstone.overmap";
pub const PUBLISHING: &str = "turnstone.publishing";
pub const SHARED_KNOT: &str = "turnstone.shared-knot";
pub const DEVICE_RECEIPTS: &str = "turnstone.device-receipts";
pub const FROZEN_PROJECTION: &str = "turnstone.frozen-projection";
pub const HOCKET: &str = "turnstone.hocket";
pub const SETTINGS: &str = "turnstone.settings";
pub const ARRANGE: &str = "turnstone.arrange";
pub const TRANSCRIPT: &str = "turnstone.transcript";

pub mod personae {
    pub const PANE_KIND: &str = "turnstone.personae";
    pub const LABEL: &str = "Personae";
    pub const SOURCE_SCHEMA: &str = "turnstone.personae.v1";
}

pub mod structured_source {
    pub const PANE_KIND: &str = "turnstone.structured-source";
    pub const LABEL: &str = "Source block";
    pub const SOURCE_SCHEMA: &str = "turnstone.structured-source.v1";
}

pub mod zoom_dial {
    pub const PANE_KIND: &str = "turnstone.zoom-dial";
    pub const LABEL: &str = "Zoom dial";
    pub const SOURCE_SCHEMA: &str = "turnstone.zoom-dial.v1";
}

pub mod personal_meres {
    pub const PANE_KIND: &str = "turnstone.personal-meres";
    pub const LABEL: &str = "Meres";
    pub const SOURCE_SCHEMA: &str = "turnstone.personal-meres.v1";
}

pub mod resident_graph {
    pub const PANE_KIND: &str = "turnstone.resident-graph";
    pub const LABEL: &str = "Resident graph";
    pub const SOURCE_SCHEMA: &str = "turnstone.resident-mere.v1";
}

pub mod invited_graph {
    pub const PANE_KIND: &str = "turnstone.invited-graph";
    pub const SOURCE_SCHEMA: &str = "turnstone.invited-graph.v1";
    pub const LABEL: &str = "Invited graph";
}
