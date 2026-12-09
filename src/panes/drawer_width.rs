// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The arithmetic behind dragging the docked drawer's divider (synthesis D41):
//! where the pointer puts the drawer's width, and what bounds it. Pure, so the
//! drag, the keys and the accessibility value all share one answer.

use super::DRAWER_WIDTH_RANGE;

/// Hold `width` (layout pixels) to the Drawer width range and to the most the
/// drawer can take while the Stage keeps its floor, `available - stage_floor`,
/// so the drawer stays docked for the whole drag. The range's least wins if
/// the two cannot both hold.
pub fn clamp_drawer_width(width: f32, available: f32, stage_floor: f32) -> f32 {
    let (least, most) = (DRAWER_WIDTH_RANGE.0 as f32, DRAWER_WIDTH_RANGE.1 as f32);
    let room = (available - stage_floor).min(most).max(least);
    if width.is_nan() {
        return least;
    }
    width.clamp(least, room)
}

/// The edge of the drawer's branch that is away from its divider, in the
/// split's own pixels. `shares` and `gaps` are the split's branch shares and
/// the gaps between branches, as a divider hit reports them, so the other
/// branches' room is counted; `index` is the divider's index in the split.
pub fn drawer_far_edge(
    area_start: f32,
    area_len: f32,
    shares: &[f32],
    gaps: &[f32],
    index: usize,
    drawer_after: bool,
) -> f32 {
    let room = (area_len - gaps.iter().sum::<f32>()).max(0.0);
    let total: f32 = shares.iter().sum();
    let take = |branches: &[f32]| {
        if total > 0.0 {
            branches.iter().sum::<f32>() / total * room
        } else {
            0.0
        }
    };
    if drawer_after {
        let beyond = shares.get(index + 2..).unwrap_or_default();
        let gaps_beyond: f32 = gaps.get(index + 1..).unwrap_or_default().iter().sum();
        area_start + area_len - take(beyond) - gaps_beyond
    } else {
        let before = shares.get(..index).unwrap_or_default();
        let gaps_before: f32 = gaps.get(..index).unwrap_or_default().iter().sum();
        area_start + take(before) + gaps_before
    }
}

/// The Drawer width a pointer at `pointer` asks for, in layout pixels. The
/// pointer, `far_edge` and `gap` (the divider's own width) are physical pixels
/// along the split's axis; `scale` turns them into layout pixels; `available`
/// and `stage_floor` are layout pixels. The width is the distance from the
/// drawer's far edge to the divider's centre, then clamped.
pub fn drag_drawer_width(
    pointer: f32,
    far_edge: f32,
    drawer_after: bool,
    gap: f32,
    scale: f32,
    available: f32,
    stage_floor: f32,
) -> f32 {
    let reach = if drawer_after {
        far_edge - pointer
    } else {
        pointer - far_edge
    };
    let width = (reach - gap / 2.0) / scale.max(f32::EPSILON);
    clamp_drawer_width(width, available, stage_floor)
}

/// `current` moved by `wider_by` layout pixels (negative narrows; an infinite
/// value goes to the bound), clamped.
pub fn nudge_drawer_width(current: f32, wider_by: f32, available: f32, stage_floor: f32) -> f32 {
    clamp_drawer_width(current + wider_by, available, stage_floor)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 1000 wide window, the drawer on the right, 320 wide, a 1 pixel divider:
    // the drawer's far edge is the window's right edge and the divider centre
    // sits at 1000 - 320 - 0.5.
    const START: f32 = 679.5;

    fn drag(pointer: f32) -> f32 {
        drag_drawer_width(pointer, 1000.0, true, 1.0, 1.0, 1000.0, 580.0)
    }

    #[test]
    fn the_pointer_at_the_divider_keeps_the_width() {
        assert!((drag(START) - 320.0).abs() < 1e-3);
    }

    #[test]
    fn a_pointer_left_of_the_start_widens_the_right_drawer_and_right_narrows_it() {
        assert!((drag(START - 40.0) - 360.0).abs() < 1e-3);
        assert!((drag(START + 40.0) - 280.0).abs() < 1e-3);
    }

    #[test]
    fn a_drawer_on_the_left_grows_as_the_pointer_moves_right() {
        let width = drag_drawer_width(320.5, 0.0, false, 1.0, 1.0, 1000.0, 580.0);
        assert!((width - 320.0).abs() < 1e-3);
        let width = drag_drawer_width(360.5, 0.0, false, 1.0, 1.0, 1000.0, 580.0);
        assert!((width - 360.0).abs() < 1e-3);
    }

    #[test]
    fn the_width_is_held_to_its_range() {
        assert_eq!(drag(990.0), 200.0);
        assert_eq!(drag(1000.0), 200.0);
        assert_eq!(drag(f32::NAN), 200.0);
        // Room for 600 beside a 100 floor, so the range's own 960 never binds
        // before the window does; a huge window hits the range's top.
        assert_eq!(
            drag_drawer_width(0.0, 3000.0, true, 1.0, 1.0, 3000.0, 580.0),
            960.0
        );
    }

    #[test]
    fn the_stage_floor_bounds_the_width_so_the_drawer_stays_docked() {
        // 1000 wide, floor 580: at most 420.
        assert_eq!(drag(100.0), 420.0);
        assert_eq!(clamp_drawer_width(900.0, 1000.0, 580.0), 420.0);
        // A window that cannot dock at all still answers the range's least.
        assert_eq!(clamp_drawer_width(500.0, 700.0, 580.0), 200.0);
    }

    #[test]
    fn physical_pixels_are_scaled_to_layout_pixels() {
        // At 2x the same drag in physical pixels is half the layout width.
        let width = drag_drawer_width(2000.0 - 681.0, 2000.0, true, 2.0, 2.0, 1000.0, 580.0);
        assert!((width - 340.0).abs() < 1e-3, "{width}");
    }

    #[test]
    fn nudges_move_by_the_step_and_stop_at_the_bounds() {
        assert_eq!(nudge_drawer_width(320.0, 10.0, 1000.0, 580.0), 330.0);
        assert_eq!(nudge_drawer_width(320.0, -10.0, 1000.0, 580.0), 310.0);
        assert_eq!(nudge_drawer_width(415.0, 10.0, 1000.0, 580.0), 420.0);
        assert_eq!(nudge_drawer_width(320.0, f32::INFINITY, 1000.0, 580.0), 420.0);
        assert_eq!(nudge_drawer_width(320.0, f32::NEG_INFINITY, 1000.0, 580.0), 200.0);
    }

    #[test]
    fn the_far_edge_counts_the_branches_beyond_the_drawer() {
        // Stage, drawer: the drawer's far edge is the area's right edge.
        let edge = drawer_far_edge(0.0, 1000.0, &[0.68, 0.32], &[1.0], 0, true);
        assert!((edge - 1000.0).abs() < 1e-3);
        // Drawer, Stage: its far edge is the area's left edge.
        let edge = drawer_far_edge(10.0, 1000.0, &[0.32, 0.68], &[1.0], 0, false);
        assert!((edge - 10.0).abs() < 1e-3);
        // Stage, drawer, third branch: the third's share and gap are beyond.
        let edge = drawer_far_edge(0.0, 1001.0, &[0.5, 0.2, 0.3], &[0.5, 0.5], 0, true);
        assert!((edge - (1001.0 - 0.3 * 1000.0 - 0.5)).abs() < 1e-3);
    }
}
