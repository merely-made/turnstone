// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer's dock rule (synthesis D34). The drawer docks beside the
//! Stage while the Stage keeps its floor and shows over the Stage below that.
//! Both numbers are a person's settings. The result is a transient
//! `WorkbenchPresentation`: the saved tile tree is never rewritten.

use workbench::{
    CollapsedStack, DrawerGeometry, SplitAxis, SplitPresentation, StackPresentation, TileEvent,
    TileId, TilePath, TileTree, WorkbenchPresentation,
};

/// The drawer's shipped width and the Stage's shipped floor, in layout pixels.
pub const DRAWER_WIDTH: u32 = 320;
pub const STAGE_FLOOR: u32 = 580;
/// What a stored width or floor is held to.
pub const DRAWER_WIDTH_RANGE: (u32, u32) = (200, 960);
pub const STAGE_FLOOR_RANGE: (u32, u32) = (320, 2400);
/// The Activity Rail's width when it is on.
pub const ACTIVITY_RAIL_WIDTH: f32 = 44.0;

/// A person's two drawer numbers, in layout pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerSettings {
    pub width: f32,
    pub stage_floor: f32,
}

impl Default for DrawerSettings {
    fn default() -> Self {
        Self::from_stored(None, None)
    }
}

impl DrawerSettings {
    /// The stored values, an unset one taking Turnstone's shipped number and a
    /// drifted one held inside its range.
    pub fn from_stored(width: Option<u32>, stage_floor: Option<u32>) -> Self {
        let hold = |value: Option<u32>, shipped: u32, (min, max): (u32, u32)| {
            value.unwrap_or(shipped).clamp(min, max) as f32
        };
        Self {
            width: hold(width, DRAWER_WIDTH, DRAWER_WIDTH_RANGE),
            stage_floor: hold(stage_floor, STAGE_FLOOR, STAGE_FLOOR_RANGE),
        }
    }
}

/// Where the drawer shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawerState {
    /// Beside the Stage, exactly `width` wide.
    Docked { width: f32 },
    /// Over the Stage, `width` wide or as wide as there is room for.
    Overlay { width: f32 },
}

impl DrawerState {
    pub fn is_docked(self) -> bool {
        matches!(self, Self::Docked { .. })
    }
}

/// The D34 rule: docked while `window width - Rail - drawer width >= Stage
/// floor`, over the Stage otherwise. `rail_width` is 0 with the Rail off.
pub fn drawer_state(window_width: f32, rail_width: f32, settings: DrawerSettings) -> DrawerState {
    drawer_state_in(window_width - rail_width.max(0.0), settings)
}

/// The same rule over the width left for the Stage and the drawer together.
pub fn drawer_state_in(available_width: f32, settings: DrawerSettings) -> DrawerState {
    let available = if available_width.is_finite() {
        available_width.max(0.0)
    } else {
        0.0
    };
    if available - settings.width >= settings.stage_floor {
        DrawerState::Docked {
            width: settings.width,
        }
    } else {
        DrawerState::Overlay {
            width: settings.width.min(available),
        }
    }
}

/// What one layout pass knows about the frame the drawer sits in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerFrame {
    /// The workspace's size in layout pixels.
    pub area: (f32, f32),
    /// The width one frame divider takes.
    pub divider: f32,
    /// Whether the overlay is showing. Read only below the dock point.
    pub overlay_open: bool,
    /// The width of the folded drawer's own rail below the dock point; 0 when
    /// the Activity Rail or a command reopens it.
    pub overlay_rail: f32,
}

/// The drawer stack in `tree`: the first stack whose tabs are all drawer
/// tools, with its path and the width its parent split has to give out.
struct Found {
    anchor: TileId,
    path: Vec<usize>,
    /// The parent split's axis and width, when the stack has a parent.
    parent: Option<(SplitAxis, f32)>,
}

fn find(
    tree: &TileTree,
    is_drawer: &dyn Fn(TileId) -> bool,
    width: f32,
    divider: f32,
    path: &mut Vec<usize>,
    parent: Option<(SplitAxis, f32)>,
) -> Option<Found> {
    match tree {
        TileTree::Stack(stack) => {
            let all = !stack.tabs.is_empty() && stack.tabs.iter().all(|tile| is_drawer(tile.id));
            all.then(|| Found {
                anchor: stack.tabs[0].id,
                path: path.clone(),
                parent,
            })
        },
        TileTree::Split { axis, children } => {
            let total: f32 = children.iter().map(|branch| branch.fraction.max(0.0)).sum();
            let free = (width - divider * children.len().saturating_sub(1) as f32).max(0.0);
            for (index, branch) in children.iter().enumerate() {
                let child_width = match axis {
                    SplitAxis::Row if total > 0.0 => free * branch.fraction.max(0.0) / total,
                    SplitAxis::Row => 0.0,
                    SplitAxis::Column => width,
                };
                path.push(index);
                let found = find(
                    &branch.tree,
                    is_drawer,
                    child_width,
                    divider,
                    path,
                    Some((*axis, width)),
                );
                path.pop();
                if found.is_some() {
                    return found;
                }
            }
            None
        },
    }
}

/// The presentation that holds the drawer to `state`. Empty when `tree` has
/// no drawer stack, when the drawer is the whole frame, or when it sits in a
/// column, where its width is its column's.
pub fn drawer_presentation(
    tree: &TileTree,
    is_drawer: &dyn Fn(TileId) -> bool,
    state: DrawerState,
    frame: DrawerFrame,
) -> WorkbenchPresentation {
    let mut presentation = WorkbenchPresentation::default();
    let Some(found) = find(tree, is_drawer, frame.area.0, frame.divider, &mut Vec::new(), None)
    else {
        return presentation;
    };
    let Some((axis, parent_width)) = found.parent else {
        return presentation;
    };
    match state {
        DrawerState::Docked { width } => {
            if axis != SplitAxis::Row {
                return presentation;
            }
            let parent_path = &found.path[..found.path.len() - 1];
            let index = found.path[found.path.len() - 1];
            let Some(TileTree::Split { children, .. }) = node_at(tree, parent_path) else {
                return presentation;
            };
            let free = (parent_width - frame.divider * (children.len() - 1) as f32).max(0.0);
            let width = width.min(free);
            let others: f32 = children
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != index)
                .map(|(_, branch)| branch.fraction.max(0.0))
                .sum();
            if others <= 0.0 || free - width <= 0.0 {
                return presentation;
            }
            // Shares are pixels: the drawer takes its width, its siblings
            // divide the rest by their saved shares.
            let fractions = children
                .iter()
                .enumerate()
                .map(|(at, branch)| {
                    if at == index {
                        width
                    } else {
                        (free - width) * branch.fraction.max(0.0) / others
                    }
                })
                .collect();
            presentation.splits.push(SplitPresentation {
                path: TilePath(parent_path.to_vec()),
                fractions,
            });
            presentation.stacks.push(StackPresentation {
                anchor: found.anchor,
                min_width: 0.0,
                collapsed: None,
            });
        },
        DrawerState::Overlay { width } => {
            // The folded drawer takes no room: its siblings divide the whole
            // split by their saved shares, which must add up to one for a
            // flex layout to fill it.
            let parent_path = &found.path[..found.path.len() - 1];
            let index = found.path[found.path.len() - 1];
            if let Some(TileTree::Split { children, .. }) = node_at(tree, parent_path) {
                let others: f32 = children
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| *at != index)
                    .map(|(_, branch)| branch.fraction.max(0.0))
                    .sum();
                if others > 0.0 {
                    presentation.splits.push(SplitPresentation {
                        path: TilePath(parent_path.to_vec()),
                        fractions: children
                            .iter()
                            .enumerate()
                            .map(|(at, branch)| {
                                if at == index {
                                    0.0
                                } else {
                                    branch.fraction.max(0.0) / others
                                }
                            })
                            .collect(),
                    });
                }
            }
            let (area_width, area_height) = frame.area;
            presentation.stacks.push(StackPresentation {
                anchor: found.anchor,
                min_width: 0.0,
                collapsed: Some(CollapsedStack {
                    label: "Drawer".into(),
                    rail_width: frame.overlay_rail.max(0.0),
                    open: frame.overlay_open,
                    drawer: Some(DrawerGeometry {
                        // A zero-height trigger on the top edge puts the
                        // panel against the workspace's right side.
                        trigger: ((area_width - width).max(0.0), 0.0, width, 0.0),
                        panel_size: (width, area_height),
                        bounds: (0.0, 0.0, area_width, area_height),
                    }),
                }),
            });
        },
    }
    presentation
}

/// Hold `tree` to a docked presentation: each presented split takes its shares
/// as fractions of one. Meant for the transient clone a frame lays out, never
/// the saved tree.
pub fn dock_shares(tree: &mut TileTree, presentation: &WorkbenchPresentation) {
    for split in &presentation.splits {
        let total: f32 = split.fractions.iter().sum();
        if total > 0.0 {
            let fractions = split.fractions.iter().map(|share| share / total).collect();
            tree.apply(&TileEvent::DividerMoved {
                split: split.path.clone(),
                fractions,
            });
        }
    }
}

/// A divider that borders the drawer: the split it is in, its index there, and
/// which side the drawer is on. Docked, dragging it sets the Drawer width
/// (D41) and never the saved tile shares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawerDivider {
    pub path: TilePath,
    pub index: usize,
    /// True when the drawer is the branch after the divider (to its right in a
    /// row), false when it is the branch before it.
    pub drawer_after: bool,
}

/// The dividers that border the drawer in a presentation, found from its
/// first stack's anchor and the splits it presents.
pub fn drawer_dividers(tree: &TileTree, presentation: &WorkbenchPresentation) -> Vec<DrawerDivider> {
    let mut found = Vec::new();
    let Some(anchor) = presentation.stacks.first().map(|stack| stack.anchor) else {
        return found;
    };
    for split in &presentation.splits {
        let Some(TileTree::Split { children, .. }) = node_at(tree, &split.path.0) else {
            continue;
        };
        let Some(index) = children
            .iter()
            .position(|branch| branch.tree.find(anchor).is_some())
        else {
            continue;
        };
        if index > 0 {
            found.push(DrawerDivider {
                path: split.path.clone(),
                index: index - 1,
                drawer_after: true,
            });
        }
        if index + 1 < children.len() {
            found.push(DrawerDivider {
                path: split.path.clone(),
                index,
                drawer_after: false,
            });
        }
    }
    found
}

thread_local! {
    static DRAWER_SUMMONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Note that a drawer tool was just shown (summoned, toggled or revealed). A
/// window narrower than the dock point opens its overlay on the next frame.
pub fn note_drawer_summoned() {
    DRAWER_SUMMONS.with(|count| count.set(count.get().wrapping_add(1)));
}

thread_local! {
    static OVERLAY_REQUEST: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static OVERLAY_SHOWN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Ask the overlay drawer to show (`true`) or hide (`false`) on the next
/// frame, the compact bar's Drawer button (D54). The tab it shows is the one
/// its stack last showed: the stack keeps it while the overlay is hidden. A
/// frame that is docked, or has no drawer, drops the request. The shown state
/// reads back at once, so the bar's name does not wait a frame.
pub fn request_drawer_overlay(open: bool) {
    OVERLAY_REQUEST.with(|request| request.set(Some(open)));
    OVERLAY_SHOWN.with(|shown| shown.set(Some(open)));
    note_drawer_summoned();
}

/// Take the pending overlay request, if any.
pub fn take_drawer_overlay_request() -> Option<bool> {
    OVERLAY_REQUEST.with(std::cell::Cell::take)
}

/// Record whether the overlay drawer shows: `None` while the drawer is docked
/// or there is none to show.
pub fn note_drawer_overlay(shown: Option<bool>) {
    OVERLAY_SHOWN.with(|cell| cell.set(shown));
}

/// Whether the overlay drawer shows now; `None` while docked or absent.
pub fn drawer_overlay_shown() -> Option<bool> {
    OVERLAY_SHOWN.with(std::cell::Cell::get)
}

/// How many times a drawer tool has been shown on this thread.
pub fn drawer_summons() -> u64 {
    DRAWER_SUMMONS.with(std::cell::Cell::get)
}

fn node_at<'a>(tree: &'a TileTree, path: &[usize]) -> Option<&'a TileTree> {
    path.iter().try_fold(tree, |node, index| match node {
        TileTree::Split { children, .. } => children.get(*index).map(|branch| &branch.tree),
        TileTree::Stack(_) => None,
    })
}

#[cfg(test)]
#[path = "drawer_presentation/tests.rs"]
mod tests;
