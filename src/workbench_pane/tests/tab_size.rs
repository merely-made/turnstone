use super::*;
use crate::chrome_layout::TabEdge;

#[test]
fn reading_tabs_size_the_painted_handles_and_reserve_the_close_hit_at_each_edge() {
    let (mut app, a, b) = app_with_two_tiles();
    app.update(Action::WorkbenchStackOnto {
        dragged: b,
        target: a,
    });
    app.update(Action::ContentTitleChanged {
        member: a,
        title: "Long document title ".repeat(12),
    });
    app.update(Action::ContentTitleChanged {
        member: b,
        title: "B".into(),
    });

    for (edge, scale) in [
        (TabEdge::Top, 1.0),
        (TabEdge::Bottom, 2.0),
        (TabEdge::Left, 1.0),
        (TabEdge::Right, 2.0),
    ] {
        let mut config = app.shell_chrome_config().clone();
        config.layout.document_tabs = edge;
        config.layout_scales.insert(0, scale);
        app.set_shell_chrome_config(config);
        let mut pane = WorkbenchPane::new();
        pane.sync(&app, app.default_graph_pane(), 1200., 800.);
        pane.scene(1200, 800, scale);
        let cell = &pane.tiling().cells[0];
        let strip = cell.tab_rect();
        let horizontal = matches!(edge, TabEdge::Top | TabEdge::Bottom);
        if horizontal {
            assert_eq!(strip.h, 24. * scale);
        }
        let dom = pane.dom.borrow();
        let boxes = |class: &str| {
            dom.all_with_class(dom.document(), class)
                .into_iter()
                .map(|node| pane.layout.visible_rect(&dom, node).unwrap())
                .collect::<Vec<_>>()
        };
        let tabs = boxes("tab");
        let closes = boxes("tab-close");
        assert_eq!(tabs.len(), 2);
        assert_eq!(closes.len(), 2);
        let widest = tabs.iter().map(|rect| rect.2).fold(0.0, f32::max);
        let cap = (180.0_f32 * scale).min(strip.w);
        assert!((widest - cap).abs() < 0.1, "{edge:?}: {tabs:?} vs {cap}");
        if horizontal {
            assert!(tabs.iter().any(|rect| rect.2 < cap), "{tabs:?}");
        }
        for ((x, y, w, h), (cx, cy, cw, ch)) in tabs.into_iter().zip(closes) {
            assert!((h - 24. * scale).abs() < 0.1, "{edge:?}: {h}");
            assert!(strip.contains(x + w * 0.5, y + h * 0.5));
            assert!(
                cw >= 24. * scale && ch >= 24. * scale,
                "{edge:?}: {cw} by {ch}"
            );
            assert!(cx >= x && cx + cw <= x + w + 0.1);
            assert!(pane.tab_at(x + scale, y + h * 0.5, 1200, 800).is_some());
            assert_eq!(pane.tab_at(cx + cw * 0.5, cy + ch * 0.5, 1200, 800), None);
        }
    }
}
