use super::{OuterWorkspace, PaneDefinition, PaneId, PaneRenderer, pane_definition};
use crate::chrome_layout::Drawer;
use std::collections::BTreeMap;
use workbench::{SplitAxis, TileId, TileTree, Workspace};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneMinimum {
    pub width: u16,
    pub height: u16,
}

pub type PaneMinimums = BTreeMap<String, PaneMinimum>;

impl PaneDefinition {
    pub fn minimum(&self) -> PaneMinimum {
        use PaneRenderer::*;
        let (width, height) = match self.renderer {
            Graph | Overmap => (224, 160),
            Workbench | Document | SharedKnot => (240, 160),
            Roster => (180, 136),
            Inspector | Arrange | Trail | Alembic => (240, 160),
            Comms | Settings | Publishing => (280, 180),
            Gloss | Transcript | DeviceReceipts | FrozenProjection | Contributed => (200, 120),
        };
        PaneMinimum { width, height }
    }
}

impl PaneMinimum {
    pub(super) fn fits(self, (width, height): (f32, f32), scale: f32) -> bool {
        width >= scale * f32::from(self.width) && height >= scale * f32::from(self.height)
    }
}

pub(super) fn split_fits<T>(
    children: &[T],
    axis: SplitAxis,
    (width, height): (f32, f32),
    fraction: impl Fn(&T) -> f32,
    fits: impl Fn(&T, (f32, f32)) -> bool,
) -> bool {
    let row = axis == SplitAxis::Row;
    let span = if row { width } else { height } - children.len().saturating_sub(1) as f32;
    let total: f32 = children.iter().map(&fraction).sum();
    total > 0.
        && children.iter().all(|child| {
            let extent = span * fraction(child) / total;
            let size = if row {
                (extent, height)
            } else {
                (width, extent)
            };
            fits(child, size)
        })
}

struct Sizing<'a> {
    frame: &'a OuterWorkspace,
    minimums: &'a PaneMinimums,
    drawer: Drawer,
    zoom: f32,
}

impl Sizing<'_> {
    fn fits(&self, tree: &TileTree, width: f32, height: f32) -> bool {
        match tree {
            TileTree::Stack(stack) => {
                let Some(tile) = stack.tabs.get(stack.active) else {
                    return true;
                };
                let Some((pane, _)) = self.frame.panes.get(&tile.id.0) else {
                    return false;
                };
                let role = pane.kind_id();
                let spec = self
                    .minimums
                    .get(role.as_str())
                    .copied()
                    .or_else(|| pane_definition(role.as_str()).map(|d| d.minimum()))
                    .unwrap_or(PaneMinimum {
                        width: 200,
                        height: 120,
                    });
                spec.fits((width, height), self.zoom)
            },
            TileTree::Split { axis, children } => {
                let row = *axis == SplitAxis::Row;
                let mut stage = children.as_slice();
                let mut stage_width = width;
                if row
                    && children.len() > 1
                    && let Some((last, rest)) = children.split_last()
                    && super::drawer::is_drawer(&last.tree, self.frame)
                {
                    if !self.fits(&last.tree, self.drawer.width, height) {
                        return false;
                    }
                    stage = rest;
                    if self.drawer.docked {
                        stage_width -= self.drawer.width;
                    }
                }
                split_fits(
                    stage,
                    *axis,
                    (stage_width, height),
                    |part| part.fraction,
                    |part, (w, h)| self.fits(&part.tree, w, h),
                )
            },
        }
    }
}

pub struct StageProjection {
    pub workspace: Workspace,
    pub compact: bool,
    pub drawer: Drawer,
}

impl StageProjection {
    pub fn measure(
        frame: &OuterWorkspace,
        current: Option<PaneId>,
        maximize: Option<PaneId>,
        size: (f32, f32),
        zoom: f32,
        minimums: &PaneMinimums,
    ) -> Self {
        Self::for_workspace(
            frame,
            super::presentation(frame, maximize),
            current,
            size,
            zoom,
            minimums,
        )
    }

    pub fn for_workspace(
        frame: &OuterWorkspace,
        mut workspace: Workspace,
        current: Option<PaneId>,
        size: (f32, f32),
        zoom: f32,
        minimums: &PaneMinimums,
    ) -> Self {
        let drawer = Drawer::in_workspace(size.0, 1.0, zoom);
        let sizing = Sizing {
            frame,
            minimums,
            drawer,
            zoom,
        };
        let compact = matches!(workspace.tiled(), TileTree::Split { .. })
            && !sizing.fits(workspace.tiled(), size.0, size.1);
        if compact {
            let tiles: Vec<_> = workspace.tiled().tiles().into_iter().cloned().collect();
            let focus = current
                .map(|id| TileId(id.0))
                .filter(|id| tiles.iter().any(|tile| tile.id == *id))
                .or_else(|| frame.active_tiled_ids().first().copied());
            let selected = tiles
                .iter()
                .position(|tile| Some(tile.id) == focus)
                .unwrap_or(0);
            *workspace.tiled_mut() = TileTree::stack(tiles, selected);
        }
        Self {
            workspace,
            compact,
            drawer,
        }
    }

    // The compact strip switches between panes. When the rail already
    // switches the whole base stack, listing its covered activities as
    // well would crowd the deliberate splits out of the switcher.
    pub fn with_rail(mut self, frame: &OuterWorkspace, visible: bool) -> Self {
        if visible
            && self.compact
            && frame.base_uses_rail()
            && let Some(base) = frame.base_stack()
            && super::drawer::switched_from_chrome(frame, base)
            && let Some(active) = base.tabs.get(base.active)
            && let TileTree::Stack(strip) = self.workspace.tiled_mut()
            && let Some(selected) = strip.tabs.get(strip.active).map(|t| t.id)
        {
            strip
                .tabs
                .retain(|t| t.id == active.id || t.id == selected || !frame.base_tab(t.id));
            strip.active = strip
                .tabs
                .iter()
                .position(|t| t.id == selected)
                .unwrap_or(0);
        }
        self
    }

    pub fn active_tiles(&self) -> Vec<TileId> {
        platen::panes::active_ids(&self.workspace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panes::{GraphId, WorkspaceRecord, kind};
    use workbench::{TileEvent, TilePath};

    fn split() -> WorkspaceRecord {
        let mut record = WorkspaceRecord::new(kind::GRAPH, GraphId::nil());
        record.arrange_read(GraphId::nil(), true).unwrap();
        record
    }

    fn present(record: &WorkspaceRecord, width: f32, height: f32, zoom: f32) -> StageProjection {
        let frame = record.layout.outer_workspace().unwrap();
        StageProjection::measure(
            &frame,
            Some(record.current),
            None,
            (width, height),
            zoom,
            &PaneMinimums::default(),
        )
    }

    #[test]
    fn constrained_activation_and_restoration_preserve_the_original_split() {
        let mut record = split();
        let layout = record.layout.clone();
        let wide = present(&record, 1200., 700., 1.);
        assert!(!wide.compact);
        assert_eq!(wide.active_tiles().len(), 2);
        let compact = present(&record, 334., 700., 1.);
        assert!(compact.compact);
        assert_eq!(compact.active_tiles(), [TileId(record.current.0)]);
        assert_eq!(compact.workspace.tiled().tiles().len(), 2);
        let map = record.layout.pane_for_kind(kind::GRAPH).unwrap();
        record
            .apply(TileEvent::Activated(TileId(map.0)).into())
            .unwrap();
        assert_eq!(
            present(&record, 334., 700., 1.).active_tiles(),
            [TileId(map.0)]
        );
        assert_eq!(record.layout, layout);
        assert_eq!(present(&record, 1200., 700., 1.).workspace, wide.workspace);
    }

    #[test]
    fn fit_uses_split_shares_height_zoom_and_overrides() {
        let mut record = split();
        assert!(!present(&record, 600., 400., 1.).compact);
        assert!(present(&record, 600., 159., 1.).compact);
        assert!(present(&record, 600., 400., 1.5).compact);
        record
            .apply(
                TileEvent::DividerMoved {
                    split: TilePath(vec![]),
                    fractions: vec![0.8, 0.2],
                }
                .into(),
            )
            .unwrap();
        assert!(present(&record, 1000., 450., 1.).compact);
        let frame = record.layout.outer_workspace().unwrap();
        let minimums = PaneMinimums::from([(
            kind::WORKBENCH.into(),
            PaneMinimum {
                width: 180,
                height: 160,
            },
        )]);
        assert!(
            !StageProjection::measure(
                &frame,
                Some(record.current),
                None,
                (1000., 450.),
                1.,
                &minimums
            )
            .compact
        );
        assert!(
            StageProjection::measure(
                &frame,
                Some(record.current),
                None,
                (900., 450.),
                1.,
                &minimums
            )
            .compact
        );
    }

    #[test]
    fn overlay_takes_no_width_from_the_stage_but_docked_drawer_does() {
        let mut record = split();
        record.show(kind::INSPECTOR, GraphId::nil()).unwrap();
        let frame = record.layout.outer_workspace().unwrap();
        let minimums = PaneMinimums::from([(
            kind::GRAPH.into(),
            PaneMinimum {
                width: 350,
                height: 160,
            },
        )]);
        let fit = |width| {
            StageProjection::measure(
                &frame,
                Some(record.current),
                None,
                (width, 600.),
                1.,
                &minimums,
            )
        };
        let saved = frame.workspace.clone();
        let wide = fit(1100.);
        assert!(!fit(899.).drawer.docked);
        assert!(!fit(899.).compact);
        assert!(fit(900.).drawer.docked);
        let constrained = fit(900.);
        assert!(constrained.compact);
        let selected = record.layout.pane_for_kind(kind::INSPECTOR).unwrap();
        assert_eq!(constrained.active_tiles(), [TileId(selected.0)]);
        assert_eq!(constrained.workspace.tiled().tiles().len(), 3);
        assert_eq!(fit(1100.).workspace, wide.workspace);
        assert_eq!(frame.workspace, saved);
        assert!(!wide.compact);
    }
}
