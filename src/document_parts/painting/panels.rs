//! Allocate temporary screen space only. Never move or pin the parent
//! nodes. Adjacent source / clip pairs often share almost the same anchor.
use super::*;

/// Split the available area by column, then by row within each column.
/// Stable ordering by position and identity prevents a focus change from
/// swapping two overlapping documents under the pointer.
pub(super) fn place(
    mut anchors: Vec<(Uuid, f32, f32)>,
    width: f32,
    height: f32,
) -> BTreeMap<Uuid, BoardRect> {
    let mut result = BTreeMap::new();
    let n = anchors.len();
    if n == 0 {
        return result;
    }
    let columns = n.min((width / 254.).floor().max(1.) as usize);
    let column_width = width / columns as f32;
    let panel_width = 320f32.min(column_width - 12.);
    anchors.sort_by(|a, b| {
        a.1.total_cmp(&b.1)
            .then_with(|| a.2.total_cmp(&b.2))
            .then(a.0.cmp(&b.0))
    });
    for column in 0..columns {
        let group = &mut anchors[n * column / columns..n * (column + 1) / columns];
        group.sort_by(|a, b| {
            a.2.total_cmp(&b.2)
                .then_with(|| a.1.total_cmp(&b.1))
                .then(a.0.cmp(&b.0))
        });
        let row_height = height.max(1.) / group.len() as f32;
        let x0 = column as f32 * column_width + 6.;
        let x1 = (x0 + column_width - panel_width - 12.).max(x0);
        for (row, &(id, x, y)) in group.iter().enumerate() {
            let left = (x + 8.).clamp(x0, x1);
            let y0 = row_height * row as f32;
            let bottom = y0 + row_height;
            let top = y.clamp(y0 + 6., (bottom - 150.).max(y0 + 6.));
            result.insert(
                id,
                BoardRect::new(left, top, panel_width, (bottom - top).max(1.)),
            );
        }
    }
    result
}

#[test]
fn near_coincident_clip_and_source_fit_after_resize_and_reselection() {
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let anchors = [(a, 782., 504.), (b, 793., 510.)];
    for (w, h) in [(1500., 886.), (412., 580.), (640., 380.)] {
        let first = place(anchors.to_vec(), w, h);
        let reversed = place(anchors.into_iter().rev().collect(), w, h);
        let one = &first[&a];
        let two = &first[&b];
        assert!(one.x + one.width < two.x || one.y + one.height <= two.y);
        assert_eq!(one.x, reversed[&a].x);
        assert_eq!(one.y, reversed[&a].y);
        for bounds in first.values() {
            assert!(bounds.x >= 0. && bounds.x + bounds.width <= w);
            assert!(bounds.y >= 0. && bounds.y + bounds.height <= h);
        }
    }
}
