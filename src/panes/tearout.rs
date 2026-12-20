use crate::panes::PaneId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileDragPayload {
    pub pane_id: PaneId,
    pub tile_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneDragPayload {
    pub pane_id: PaneId,
}
