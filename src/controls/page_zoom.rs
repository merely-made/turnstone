//! The native page engine and the retained browser reader use the same stops.
pub const PAGE_ZOOM_LADDER: [f32; 17] = [
    0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0,
];

pub(crate) const PAGE_ZOOM_RUNG_EPSILON: f32 = 1e-4;

pub fn next_page_zoom(from: f32, larger: bool) -> Option<f32> {
    let mut rungs = PAGE_ZOOM_LADDER.into_iter();
    if larger {
        rungs.find(|rung| *rung > from + PAGE_ZOOM_RUNG_EPSILON)
    } else {
        rungs.rfind(|rung| *rung < from - PAGE_ZOOM_RUNG_EPSILON)
    }
}
