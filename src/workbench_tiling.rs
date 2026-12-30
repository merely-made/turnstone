use platen::{Axis, TreeGeometry};
use uuid::Uuid;

use crate::surface::Rect;

pub const WB_SEAM: f32 = crate::pane::DIVIDER_WIDTH;

// Logical height of one row inside Read. Roster and outer panes use the
// separate shell metric. The painted size is checked in workbench_pane.
const READING_TAB_HEIGHT: f32 = 24.0;

#[derive(Clone, Debug, PartialEq)]
pub struct CellPlacement {
    pub chrome_scale: f32,
    pub reading_toolbar_height: f32,
    pub tab_edge: crate::chrome_layout::TabEdge,
    pub tab_policy: cambium::TabStripPolicy,
    pub members: Vec<Uuid>,
    pub active: usize,
    pub rect: Rect,
    pub path: Vec<usize>,
}

impl CellPlacement {
    pub fn active_member(&self) -> Option<Uuid> {
        self.members
            .get(self.active.min(self.members.len().saturating_sub(1)))
            .copied()
    }

    pub fn toolbar_rect(&self) -> Rect {
        let rect = self.stack_body();
        Rect::new(
            rect.x,
            rect.y,
            rect.w,
            self.reading_toolbar_height.min(rect.h),
        )
    }
    pub fn body(&self) -> Rect {
        let rect = self.stack_body();
        let toolbar = self.toolbar_rect();
        Rect::new(
            rect.x,
            rect.y + toolbar.h,
            rect.w,
            (rect.h - toolbar.h).max(0.0),
        )
    }
    fn stack_body(&self) -> Rect {
        use crate::chrome_layout::TabEdge;
        let tabs = self.tab_rect();
        match self.tab_edge {
            TabEdge::Top => Rect::new(
                self.rect.x,
                self.rect.y + tabs.h,
                self.rect.w,
                (self.rect.h - tabs.h).max(0.0),
            ),
            TabEdge::Bottom => Rect::new(
                self.rect.x,
                self.rect.y,
                self.rect.w,
                (self.rect.h - tabs.h).max(0.0),
            ),
            TabEdge::Left => Rect::new(
                self.rect.x + tabs.w,
                self.rect.y,
                (self.rect.w - tabs.w).max(0.0),
                self.rect.h,
            ),
            TabEdge::Right => Rect::new(
                self.rect.x,
                self.rect.y,
                (self.rect.w - tabs.w).max(0.0),
                self.rect.h,
            ),
        }
    }

    pub fn tab_rect(&self) -> Rect {
        use crate::chrome_layout::TabEdge;
        if !self.tab_policy.visible(self.members.len()) {
            return Rect::new(self.rect.x, self.rect.y, 0.0, 0.0);
        }
        let height = (READING_TAB_HEIGHT * self.chrome_scale).min(self.rect.h);
        let width = (cambium::ShellMetrics::DOCUMENT_RAIL_MAX_WIDTH * self.chrome_scale)
            .min(self.rect.w * 0.30);
        match self.tab_edge {
            TabEdge::Top => Rect::new(self.rect.x, self.rect.y, self.rect.w, height),
            TabEdge::Bottom => Rect::new(
                self.rect.x,
                self.rect.y + self.rect.h - height,
                self.rect.w,
                height,
            ),
            TabEdge::Left => Rect::new(self.rect.x, self.rect.y, width, self.rect.h),
            TabEdge::Right => Rect::new(
                self.rect.x + self.rect.w - width,
                self.rect.y,
                width,
                self.rect.h,
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WbDivider {
    pub index: u32,
    pub rect: Rect,
    pub area: Rect,
    pub path: Vec<usize>,
    pub pair: usize,
    pub axis: Axis,
    pub fractions: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorkbenchTiling {
    pub cells: Vec<CellPlacement>,
    pub dividers: Vec<WbDivider>,
}

impl WorkbenchTiling {
    pub fn cell_at(&self, x: f32, y: f32) -> Option<&CellPlacement> {
        self.cells.iter().find(|c| c.rect.contains(x, y))
    }

    pub fn divider_at(&self, x: f32, y: f32) -> Option<&WbDivider> {
        self.dividers.iter().rev().find(|d| {
            d.area.contains(x, y)
                && crate::pane::divider_grab_rect(d.rect, d.axis == Axis::Row).contains(x, y)
        })
    }
}

pub fn place_workbench(geom: Option<&TreeGeometry>, area: Rect) -> WorkbenchTiling {
    place_workbench_at(geom, area, crate::chrome_layout::TabEdge::Top)
}

pub fn place_workbench_at(
    geom: Option<&TreeGeometry>,
    area: Rect,
    edge: crate::chrome_layout::TabEdge,
) -> WorkbenchTiling {
    let mut out = WorkbenchTiling::default();
    if let Some(geom) = geom {
        walk(geom, area, &mut Vec::new(), &mut out);
    }
    for cell in &mut out.cells {
        cell.tab_edge = edge;
    }
    out
}

pub(crate) fn place_reading_workbench(
    app: &crate::app::App,
    pane: crate::panes::PaneId,
    geom: Option<&TreeGeometry>,
    area: Rect,
) -> WorkbenchTiling {
    let scale = app.pane_layout_scale(pane);
    let area = if app.reading.workbench_notice.is_some() {
        let notice = (32.0 * scale).min(area.h);
        Rect::new(area.x, area.y + notice, area.w, area.h - notice)
    } else {
        area
    };
    let constrained = geom.and_then(|tree| {
        crate::panes::compact_reading(
            tree,
            app.reading.active.get(&pane).map(|t| t.id()),
            (area.w, area.h),
            scale * app.shell_chrome_config().appearance.zoom(),
            app.project.pane_minimums(),
        )
    });
    let mut tiling = place_workbench_at(
        constrained.as_ref().or(geom),
        area,
        app.shell_chrome_config().layout.document_tabs,
    );
    for cell in &mut tiling.cells {
        cell.chrome_scale = scale;
        cell.tab_policy = cambium::TabStripPolicy::Multiple;
        let ui = cell
            .active_member()
            .and_then(|member| app.reading.find.get(&app.read_target(pane, member)));
        let width = cell.stack_body().w / scale;
        let header = if width >= 240.0 { 32.0 } else { 64.0 };
        let appearance = if ui.is_some_and(|ui| ui.appearance_open) {
            if width >= 460.0 {
                32.0
            } else if width >= 180.0 {
                64.0
            } else {
                96.0
            }
        } else {
            0.0
        };
        cell.reading_toolbar_height = (header
            + appearance
            + if ui.is_some_and(|ui| ui.open) {
                32.0
            } else {
                0.0
            })
            * scale;
    }
    tiling
}

fn walk(node: &TreeGeometry, area: Rect, path: &mut Vec<usize>, out: &mut WorkbenchTiling) {
    match node {
        TreeGeometry::Stack { members, active } => out.cells.push(CellPlacement {
            chrome_scale: 1.0,
            reading_toolbar_height: 0.0,
            tab_edge: Default::default(),
            tab_policy: Default::default(),
            members: members.clone(),
            active: *active,
            rect: area,
            path: path.clone(),
        }),
        TreeGeometry::Split { axis, children } => {
            if children.is_empty() {
                return;
            }
            let sum: f32 = children.iter().map(|b| b.fraction.max(0.0)).sum();
            let fractions: Vec<f32> = if sum > 0.0 {
                children.iter().map(|b| b.fraction.max(0.0) / sum).collect()
            } else {
                vec![1.0 / children.len() as f32; children.len()]
            };
            let seams = WB_SEAM * (children.len() - 1) as f32;
            let along = match axis {
                Axis::Row => (area.w - seams).max(0.0),
                Axis::Column => (area.h - seams).max(0.0),
            };
            let mut cursor = match axis {
                Axis::Row => area.x,
                Axis::Column => area.y,
            };
            for (i, (branch, frac)) in children.iter().zip(&fractions).enumerate() {
                let end = match axis {
                    Axis::Row => area.x + area.w,
                    Axis::Column => area.y + area.h,
                };
                let span = if i + 1 == children.len() {
                    (end - cursor).max(0.0)
                } else {
                    (along * frac).round()
                };
                let child_rect = match axis {
                    Axis::Row => Rect::new(cursor, area.y, span, area.h),
                    Axis::Column => Rect::new(area.x, cursor, area.w, span),
                };
                path.push(i);
                walk(&branch.node, child_rect, path, out);
                path.pop();
                cursor += span;
                if i + 1 < children.len() {
                    let band = match axis {
                        Axis::Row => Rect::new(cursor, area.y, WB_SEAM, area.h),
                        Axis::Column => Rect::new(area.x, cursor, area.w, WB_SEAM),
                    };
                    out.dividers.push(WbDivider {
                        index: out.dividers.len() as u32,
                        rect: band,
                        area,
                        path: path.clone(),
                        pair: i,
                        axis: *axis,
                        fractions: fractions.clone(),
                    });
                    cursor += WB_SEAM;
                }
            }
        },
    }
}

pub fn wb_drop_action(
    dragged: Uuid,
    target: Uuid,
    cell: &CellPlacement,
    lx: f32,
    ly: f32,
) -> Option<crate::action::Action> {
    use crate::action::{Action, WbAxis};
    let same_cell = cell.members.contains(&dragged);
    let body = cell.body();
    let stack = || (!same_cell).then_some(Action::WorkbenchStackOnto { dragged, target });
    if !body.contains(lx, ly) {
        return stack();
    }
    const EDGE: f32 = 0.25;
    let fx = (lx - body.x) / body.w.max(1.0);
    let fy = (ly - body.y) / body.h.max(1.0);
    let (axis, after) = if fx < EDGE {
        (Some(WbAxis::Row), false)
    } else if fx > 1.0 - EDGE {
        (Some(WbAxis::Row), true)
    } else if fy < EDGE {
        (Some(WbAxis::Column), false)
    } else if fy > 1.0 - EDGE {
        (Some(WbAxis::Column), true)
    } else {
        (None, false)
    };
    match axis {
        Some(axis) if same_cell => Some(Action::WorkbenchSplitOut {
            dragged,
            axis,
            after,
        }),
        Some(axis) => Some(Action::WorkbenchSplitBeside {
            dragged,
            target,
            axis,
            after,
        }),
        None => stack(),
    }
}

pub fn drag_fractions(div: &WbDivider, x: f32, y: f32) -> Vec<f32> {
    let n = div.fractions.len();
    let seams = WB_SEAM * (n.saturating_sub(1)) as f32;
    let (along, origin) = match div.axis {
        Axis::Row => ((div.area.w - seams).max(1.0), div.area.x),
        Axis::Column => ((div.area.h - seams).max(1.0), div.area.y),
    };
    let before: f32 = div.fractions[..div.pair].iter().sum();
    let pair_total = div.fractions[div.pair] + div.fractions[div.pair + 1];
    let pointer = match div.axis {
        Axis::Row => x,
        Axis::Column => y,
    };
    let content_pos = (pointer - origin) - WB_SEAM * div.pair as f32;
    let mut first = content_pos / along - before;
    let min = pair_total * 0.1;
    first = first.clamp(min, pair_total - min);
    let mut out = div.fractions.clone();
    out[div.pair] = first;
    out[div.pair + 1] = pair_total - first;
    out
}

#[cfg(test)]
#[path = "workbench_tiling/tests.rs"]
mod tests;
