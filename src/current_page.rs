use cartography::canvas::Canvas;
use uuid::Uuid;

#[derive(Debug, PartialEq)]
enum Marker {
    Page(f32, f32),
    Edge(f32, f32, f32),
}

fn position([left, top, right, bottom]: [f32; 4], (width, height): (u32, u32)) -> Option<Marker> {
    let (w, h) = (width as f32, height as f32);
    let inset = 11.0;
    if w <= 2.0 * inset || h <= 2.0 * inset {
        return None;
    }
    if right > 0.0 && bottom > 0.0 && left < w && top < h {
        return Some(Marker::Page(
            right.clamp(inset, w - inset),
            top.clamp(inset, h - inset),
        ));
    }
    let (cx, cy) = (w * 0.5, h * 0.5);
    let dx = left * 0.5 + right * 0.5 - cx;
    let dy = top * 0.5 + bottom * 0.5 - cy;
    let scale = ((cx - inset) / dx.abs()).min((cy - inset) / dy.abs());
    Some(Marker::Edge(cx + scale * dx, cy + scale * dy, dy.atan2(dx)))
}

pub fn paint(
    canvas: &Canvas,
    document: Uuid,
    size: (u32, u32),
    mut bar: impl FnMut(f32, f32, f32, f32, f32, [f32; 4]),
) {
    let Some(key) = canvas.graph().get_node_key_by_id(document) else {
        return;
    };
    if !canvas.node_in_scope(key) {
        return;
    }
    let Some(node) = canvas.node_billboard(key).filter(|node| node.is_valid()) else {
        return;
    };
    let r = node.screen_rect();
    let Some(marker) = position([r.min.x, r.min.y, r.max.x, r.max.y], size) else {
        return;
    };
    let diagonal = std::f32::consts::FRAC_PI_4;
    for (outline, ink) in [
        (1.5, [0.03, 0.13, 0.17, 1.0]),
        (0.0, [0.25, 0.95, 0.88, 1.0]),
    ] {
        match marker {
            Marker::Page(x, y) => {
                let half = 4.75 + outline;
                bar(x, y, diagonal, half, half, ink);
            },
            Marker::Edge(x, y, angle) => {
                for offset in [-diagonal, diagonal] {
                    let (sin, cos) = (angle + offset).sin_cos();
                    bar(
                        x - 4.0 * cos,
                        y - 4.0 * sin,
                        angle + offset,
                        5.0 + outline,
                        1.8 + outline,
                        ink,
                    );
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_scope_and_folds_hide_the_page_without_changing_graph_state() {
        let mut canvas = Canvas::new();
        let a = canvas.visit("https://a.test");
        let b = canvas.visit("https://b.test");
        let a = canvas.graph().get_node(a).unwrap().id;
        let b = canvas.graph().get_node(b).unwrap().id;
        canvas.frame(640, 480);
        let visible = |canvas: &Canvas, member| {
            let mut painted = false;
            paint(canvas, member, (640, 480), |_, _, _, _, _, _| painted = true);
            painted
        };
        let selected = canvas.selected_members();
        let camera = canvas.camera();
        assert!(visible(&canvas, a));
        assert!(!visible(&canvas, Uuid::nil()));
        assert_eq!(canvas.selected_members(), selected);
        assert_eq!(canvas.camera().offset, camera.offset);
        assert_eq!(canvas.camera().zoom, camera.zoom);
        canvas.scope_to_exact_members([b]);
        assert!(!visible(&canvas, a));
        assert!(visible(&canvas, b));
        canvas.clear_scope();
        canvas.set_selected_members(&[a, b]);
        let fold = canvas.fold_selected("map").unwrap();
        assert!(!visible(&canvas, a));
        assert!(canvas.expand_fold(&fold));
        assert!(visible(&canvas, a));
    }

    #[test]
    fn clipped_pages_keep_the_diamond_until_the_entire_node_leaves() {
        assert_eq!(
            position([-20., 3., 3., 26.], (300, 200)),
            Some(Marker::Page(11., 11.))
        );
        assert_eq!(
            position([70., 60., 110., 100.], (300, 200)),
            Some(Marker::Page(110., 60.))
        );
        assert_eq!(position([70., 60., 110., 100.], (20, 15)), None);
    }

    #[test]
    fn offscreen_direction_intersects_the_inset_viewport() {
        for (dx, dy) in [
            (300., 0.),
            (-300., 0.),
            (0., 200.),
            (0., -200.),
            (1000., 800.),
            (-900., -210.),
        ] {
            let (x, y) = (150. + dx, 100. + dy);
            let Some(Marker::Edge(u, v, angle)) =
                position([x - 5., y - 5., x + 5., y + 5.], (300, 200))
            else {
                panic!()
            };
            let (a, b) = (u - 150., v - 100.);
            assert!((a.abs() - 139.).abs() < 0.001 || (b.abs() - 89.).abs() < 0.001);
            assert!(a.abs() <= 139.001 && b.abs() <= 89.001);
            assert!((b.atan2(a) - angle).abs() < 0.001);
            assert!((angle - dy.atan2(dx)).abs() < 0.001);
        }
    }
}
