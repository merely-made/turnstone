use super::*;
use crate::{
    app::App,
    panes::{GraphId, PaneContent, PaneKindId, PaneNode, kind},
};
use cambium::RetainedMount;
use std::collections::HashMap;

const PANE: PaneId = PaneId(90);
const SIZES: [((u32, u32), f32); 3] = [((900, 600), 1.0), ((1200, 800), 1.0), ((1200, 800), 2.0)];

struct Window {
    app: App,
    frame: OuterFrame,
}

impl Window {
    fn new() -> Self {
        let mut app = App::test_stub();
        app.frisket.root = PaneNode::Leaf {
            pane_id: PANE,
            content: PaneContent::Registered(PaneKindId::new(kind::SETTINGS)),
            graph_id: GraphId::nil(),
        };
        app.active_pane = Some(PANE);
        Self {
            app,
            frame: OuterFrame::default(),
        }
    }

    fn place(&mut self, size: (u32, u32)) -> Rect {
        let bodies = self
            .frame
            .prepare(
                &self.app.frisket,
                self.app.active_pane,
                None,
                size,
                &self.app.shell_chrome_config().appearance,
                self.app.session_id.as_uuid().as_u128(),
            )
            .unwrap();
        assert_eq!(bodies.len(), 1);
        bodies[0].1
    }

    fn assert_filled(&self, mount: &RetainedMount, body: Rect) {
        let dom = self.frame.controls.dom.borrow();
        let pane = dom.dom_children(mount.node()).next().unwrap();
        let (x, y, w, h) = self.frame.layout.borrow().painted_rect(&dom, pane).unwrap();
        for (seen, wanted) in [(x, body.x), (y, body.y), (w, body.w), (h, body.h)] {
            assert!(
                (seen - wanted).abs() < 0.51,
                "{:?} in {body:?}",
                (x, y, w, h)
            );
        }
    }
}

#[test]
fn mounted_inspector_source_row_and_button_reach_the_displayed_offer() {
    use crate::inspector_pane::{InspectorIntent, InspectorPane};

    let mut window = Window::new();
    let mut app = App::test_stub();
    let url = "https://example.test/source";
    let key = app.graph_runtimes.visit(url);
    let node = app.graph_runtimes.graph().get_node(key).unwrap().id;
    let body = "<html><main>Source A</main></html>";
    app.content.note_fetched(
        node,
        url.into(),
        crate::content::FetchedDocument {
            bytes: body.as_bytes().to_vec(),
            body: body.into(),
            content_type: Some("text/html".into()),
            effective_url: Some(url.into()),
            http_response: None,
            acquired_at_ms: 1,
        },
        body.len(),
    );
    let target = app.source_capture_target(node).unwrap();
    let size = (510, 680);
    window.place(size);
    let mount = RetainedMount::new(window.frame.controls.dom.clone());
    let mut pane = InspectorPane::new_in(Some(mount.clone()));
    pane.bind_inline(&window.frame.layout);
    pane.sync(&app, app.default_graph_pane(), None, None, "");
    window
        .frame
        .controls
        .set_mounts(HashMap::from([(TileId(PANE.0), mount)]));
    let area = window.place(size);
    let (w, h) = (area.w.round() as u32, area.h.round() as u32);
    let _ = pane.scene(w, h, 1.0);
    window.place(size);
    let label = target.keep_label();
    let row = taproot::Selector::class("list-row").containing(label);
    let button = taproot::Selector::role("button")
        .containing(label)
        .on_surface("inspector");
    let point = pane
        .selector_point(&row)
        .unwrap()
        .expect("visible Save source row");
    assert_eq!(pane.selector_point(&button).unwrap(), Some(point));
    assert_eq!(
        pane.click(point.0, point.1, w, h),
        vec![InspectorIntent::CaptureSourceDocument { target }]
    );
}

macro_rules! fills_its_tile {
    ($($name:ident in $layouts:expr, $new:expr, $sync:expr;)+) => { $(
        #[test]
        fn $name() {
            let mut window = Window::new();
            window.place(SIZES[0].0);
            let mount = RetainedMount::new(window.frame.controls.dom.clone());
            let mut pane = ($new)(mount.clone());
            pane.bind_inline(&window.frame.layout.clone());
            let layouts = SIZES.map(|(size, scale)| {
                crate::ui::count_layouts(|| {
                    window.frame.set_layout_scale(scale);
                    let body = window.place(size);
                    ($sync)(&mut pane, &window.app, body.w / scale, body.h / scale);
                    let _ = pane.scene(body.w as u32, body.h as u32, scale);
                    let mounts = HashMap::from([(TileId(PANE.0), mount.clone())]);
                    window.frame.controls.set_mounts(mounts);
                    window.place(size);
                    let _ = pane.scene(body.w as u32, body.h as u32, scale);
                    let body = window.place(size);
                    window.assert_filled(&mount, body);
                })
                .1
            });
            assert_eq!(layouts, $layouts);
        }
    )+ };
}

fills_its_tile! {
    settings in [1, 1, 1],
        |mount| crate::settings_pane::SettingsPane::new_in(
            Some(mount),
            tempfile::tempdir().unwrap().path().to_path_buf(),
            None,
        ),
        |pane: &mut crate::settings_pane::SettingsPane, _: &App, _, _| pane.sync();
    arrange in [1, 1, 1],
        |mount| crate::arrange_pane::ArrangePane::new_in(Some(mount)),
        |pane: &mut crate::arrange_pane::ArrangePane, app: &App, _, _| pane.sync(app);
    inspector in [1, 1, 1],
        |mount| crate::inspector_pane::InspectorPane::new_in(Some(mount)),
        |pane: &mut crate::inspector_pane::InspectorPane, app: &App, _, _| {
            pane.sync(app, PANE, None, None, "")
        };
    trail in [1, 1, 1],
        |mount| crate::trail_pane::TrailPane::new_in(Some(mount)),
        |pane: &mut crate::trail_pane::TrailPane, app: &App, _, _| pane.sync(app);
    transcript in [1, 1, 1],
        |mount| crate::transcript_pane::TranscriptPane::new_in(Some(mount)),
        |pane: &mut crate::transcript_pane::TranscriptPane, app: &App, _, _| {
            pane.sync(app.shell_transcript())
        };
    publishing in [1, 1, 1],
        |mount| crate::publish_pane::PublishPane::new_in(Some(mount), None),
        |pane: &mut crate::publish_pane::PublishPane, _: &App, _, _| pane.sync();
    shared_note in [1, 1, 1],
        |mount| crate::share_reader_pane::SharedKnotPane::new_in(Some(mount), None),
        |pane: &mut crate::share_reader_pane::SharedKnotPane, _: &App, _, _| pane.sync();
    device_receipts in [1, 1, 1],
        |mount| crate::device_receipts_pane::DeviceReceiptsPane::new_in(Some(mount), None),
        |pane: &mut crate::device_receipts_pane::DeviceReceiptsPane, _: &App, _, _| pane.sync();
    frozen_projection in [1, 1, 1],
        |mount| crate::frozen_projection_pane::FrozenProjectionPane::new_in(Some(mount)),
        |pane: &mut crate::frozen_projection_pane::FrozenProjectionPane, app: &App, _, _| {
            pane.sync(app)
        };
    placeholder in [1, 1, 1],
        |mount| crate::inline_pane::InlinePane::new_in(mount),
        |pane: &mut crate::inline_pane::InlinePane, _: &App, _, _| pane.sync("Sky".into());
    roster in [1, 2, 2],
        |mount| crate::cambium_pane::RosterGrid::new_in(Some(mount)),
        |pane: &mut crate::cambium_pane::RosterGrid, app: &App, w, h| pane.sync(app, PANE, w, h);
    overview in [1, 2, 2],
        |mount| crate::swatch_pane::SwatchPane::new_in(
            Some(mount),
            crate::swatch_pane::GLOSS_MINIMAP,
        ),
        |pane: &mut crate::swatch_pane::SwatchPane, app: &App, w, h| pane.sync(app, w, h);
}
