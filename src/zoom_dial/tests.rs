use accesskit::{Action as Access, ActionData, Role};
use cambium::{Key, KeyEvent, NamedKey};
use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LayoutDomMut, QualName};

use super::*;
use crate::action::Effect;
use crate::content::PageZoomFacts;
use crate::contributed_surface::{ContributedSurfacePane, SurfaceProviderRegistry};
use crate::observe::AppEvent;
use crate::surface::FocusTarget;

const PANE: (u32, u32) = (320, 420);

struct Shown {
    app: App,
    desk: Desk,
    pane: ContributedSurfacePane,
    member: uuid::Uuid,
    saves: usize,
    ops: usize,
}

impl Shown {
    fn new(scale: Option<f32>) -> Self {
        let mut app = App::test_stub();
        let member = open(&mut app, "https://example.com/zoom");
        app.browser.entry(member).page_scale = scale;
        app.follow_zoom_subject();
        app.update(Action::SummonContributedPane {
            kind: PaneKindId::new(PANE_KIND),
            source: source(),
        });
        app.take_events();
        let desk = Desk::default();
        let mut registry = SurfaceProviderRegistry::new();
        registry
            .register_provider(Provider::new(desk.clone()))
            .unwrap();
        let pane = registry
            .admit(&PaneKindId::new(PANE_KIND), &source())
            .unwrap();
        let mut shown = Self {
            app,
            desk,
            pane,
            member,
            saves: 0,
            ops: 0,
        };
        shown.engine_answers();
        shown.turn_of_the_loop();
        shown
    }

    /// The engine takes the saved request and reports back, clamped as Livery clamps.
    fn engine_answers(&mut self) {
        let requested = self.app.page_scale(self.member);
        self.app.content.note_page_zoom(
            self.member,
            PageZoomFacts {
                requested,
                applied: requested.clamp(0.25, 5.0),
                min: 0.25,
                max: 5.0,
            },
        );
    }

    /// What the shell does each time round: carry out asks, publish, redraw.
    fn turn_of_the_loop(&mut self) {
        self.app.follow_zoom_subject();
        for action in self.desk.take_actions(&mut self.app) {
            let effects = self.app.update(action);
            self.saves += effects
                .iter()
                .filter(|effect| matches!(effect, Effect::SaveSession))
                .count();
        }
        self.desk
            .publish(self.app.zoom_reading(), DialColors::default());
        self.pane.poll();
        self.ops = self.pane.scene(PANE.0, PANE.1, 1.0).ops.len();
    }

    fn requests(&mut self) -> Vec<u32> {
        self.app
            .take_events()
            .into_iter()
            .filter_map(|event| match event {
                AppEvent::PageZoomChanged { percent, .. } => Some(percent),
                _ => None,
            })
            .collect()
    }

    fn dial(&self) -> NodeId {
        let dom = self.pane.dom_ref();
        let root = self.pane.session().root();
        dom.dom_children(root)
            .find(|node| cambium::is_custom_leaf(&*dom, *node))
            .expect("the dial")
    }

    /// A point on the painted dial, by its step on the ladder.
    fn stop(&self, stop: usize) -> (f32, f32) {
        let (x, y, w, h) = self.pane.visible_rect(self.dial()).expect("painted dial");
        let angle = (135.0 + 270.0 * stop as f32 / 16.0).to_radians();
        (
            x + w * 0.5 + w * 0.4 * angle.cos(),
            y + h * 0.5 + h * 0.4 * angle.sin(),
        )
    }

    fn text(&self) -> String {
        fn walk(dom: &impl LayoutDom<NodeId = NodeId>, node: NodeId, out: &mut String) {
            if let Some(text) = dom.text(node) {
                out.push_str(text);
                out.push('\n');
            }
            for child in dom.dom_children(node) {
                walk(dom, child, out);
            }
        }
        let mut out = String::new();
        walk(
            &*self.pane.dom_ref(),
            self.pane.session().root(),
            &mut out,
        );
        out
    }

    fn slider(&self) -> (accesskit::NodeId, accesskit::Node) {
        let (tree, _) = self.pane.accessibility_tree().expect("tree");
        tree.nodes
            .into_iter()
            .find(|(_, node)| {
                node.role() == Role::Slider && node.label() == Some("Page zoom")
            })
            .expect("a slider named Page zoom")
    }

    fn key(&mut self, key: NamedKey) {
        self.pane.key(KeyEvent::new(Key::Named(key)));
    }

    fn drag(&mut self, from: usize, to: impl IntoIterator<Item = usize>) {
        let (x, y) = self.stop(from);
        self.pane.mouse_press(x, y);
        for stop in to {
            let (x, y) = self.stop(stop);
            self.pane.mouse_move(x, y);
            self.turn_of_the_loop();
        }
    }
}

fn open(app: &mut App, address: &str) -> uuid::Uuid {
    app.update(Action::OpenAddress(address.into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.content.note_live(
        member,
        Some(crate::content::ContentFacts {
            engine: "test.surface".into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: crate::content::DocumentCapabilityFacts {
                page_zoom: crate::content::CapabilityStatus::Supported,
                ..Default::default()
            },
        }),
    );
    member
}

#[test]
fn a_drag_across_steps_asks_once_for_the_step_it_ends_on() {
    let mut shown = Shown::new(None);
    let dial = shown.dial();
    shown.drag(7, [8, 9, 10]);
    assert!(shown.text().contains("Release for 150%"), "{}", shown.text());
    assert!(shown.text().contains("100% requested, 100% applied"));
    assert!(shown.requests().is_empty());
    let (x, y) = shown.stop(10);
    shown.pane.mouse_release(x, y);
    shown.turn_of_the_loop();
    assert_eq!((shown.requests(), shown.saves), (vec![150], 1));
    let text = shown.text();
    assert!(text.contains("150% requested, 100% applied before"), "{text}");
    assert!(text.contains("Waiting for the page"), "{text}");
    shown.engine_answers();
    shown.turn_of_the_loop();
    let text = shown.text();
    assert!(text.contains("150% requested, 150% applied"), "{text}");
    assert!(!text.contains("Waiting"), "{text}");
    assert_eq!(shown.dial(), dial, "the same dial stays in place");
}

#[test]
fn keys_step_both_ways_and_the_page_stays_the_subject() {
    let mut shown = Shown::new(None);
    assert!(matches!(shown.app.focus, FocusTarget::Pane(_)));
    let bare = shown.ops;
    shown.pane.focus_traverse(true);
    assert_eq!(shown.pane.accessibility_focus(), Some(shown.dial()));
    shown.turn_of_the_loop();
    assert!(shown.ops > bare, "the focus ring is painted");
    assert_eq!(shown.pane.layout().focus_ring(), Some(shown.dial()));
    shown.key(NamedKey::ArrowUp);
    shown.turn_of_the_loop();
    shown.key(NamedKey::ArrowDown);
    shown.turn_of_the_loop();
    assert_eq!((shown.requests(), shown.saves), (vec![110, 100], 2));
    let subject = shown.app.zoom_reading().unwrap().subject;
    assert_eq!(subject.target.member, shown.member);
}

#[test]
fn assistive_technology_finds_reads_and_steps_the_dial() {
    let mut shown = Shown::new(None);
    let (id, said) = shown.slider();
    let bounds = said.bounds().expect("bounds");
    assert!(bounds.width() > 100.0 && bounds.height() > 100.0);
    assert_eq!(said.numeric_value(), Some(100.0));
    let dial = shown.dial();
    for action in [Access::Increment, Access::Decrement, Access::SetValue] {
        assert!(said.supports_action(action), "{action:?}");
        assert!(shown.pane.routes_accessibility_action(dial, action));
    }
    assert!(shown.pane.accessibility_action(Access::Increment, dial, None).is_some());
    shown.turn_of_the_loop();
    shown.engine_answers();
    shown.turn_of_the_loop();
    let (after, said) = shown.slider();
    assert_eq!(after, id);
    assert_eq!(said.value(), Some("110% requested, 110% applied"));
    assert!(shown.pane.accessibility_action(Access::Decrement, dial, None).is_some());
    shown.turn_of_the_loop();
    let to = Some(ActionData::NumericValue(200.0));
    assert!(shown.pane.accessibility_action(Access::SetValue, dial, to).is_some());
    shown.turn_of_the_loop();
    assert_eq!((shown.requests(), shown.saves), (vec![110, 100, 200], 3));
    assert!(shown.pane.accessibility_action(Access::Expand, dial, None).is_none());
}

#[test]
fn the_app_sets_a_step_directly_with_the_checks_the_dial_gets() {
    let mut shown = Shown::new(None);
    let target = shown.app.zoom_reading().unwrap().subject.target;
    let set = |rung| Action::PageZoomSet {
        target,
        ask: PageZoomAsk::To(rung),
    };
    let effects = shown.app.update(set(10));
    assert!(effects.contains(&Effect::SaveSession));
    assert_eq!(shown.requests(), [150]);
    assert_eq!(shown.app.update(set(10)), [Effect::Redraw], "already there");
    assert_eq!(shown.app.update(set(17)), [Effect::Redraw], "no such step");
    shown.app.content.note_requested(shown.member);
    assert_eq!(shown.app.update(set(3)), [Effect::Redraw], "not live");
    assert!(shown.requests().is_empty());
}

#[test]
fn a_restored_request_past_the_engine_shows_both_and_is_left_alone() {
    let mut shown = Shown::new(Some(12.0));
    assert!(shown.text().contains("1200% requested, 500% applied"));
    let (_, said) = shown.slider();
    assert_eq!(said.value(), Some("1200% requested, 500% applied"));
    assert_eq!(said.numeric_value(), Some(500.0));
    let inspector = crate::app::page_zoom_display(Some(12.0), Some(5.0));
    assert_eq!(inspector, "1200% (applied 500%)");
    let (x, y) = shown.stop(16);
    shown.pane.mouse_press(x, y);
    shown.pane.mouse_release(x, y);
    shown.turn_of_the_loop();
    assert_eq!((shown.requests(), shown.saves), (vec![], 0));
    assert_eq!(shown.app.page_scale(shown.member), 12.0);
}

#[test]
fn a_step_past_the_end_is_refused_and_not_clamped() {
    let mut shown = Shown::new(Some(5.0));
    shown.pane.focus_traverse(true);
    shown.key(NamedKey::ArrowUp);
    shown.turn_of_the_loop();
    let refused = shown.app.take_events().into_iter().any(|event| {
        matches!(event, AppEvent::AffordanceUnavailable { what: "page-zoom", target }
            if target.contains("largest scale"))
    });
    assert!(refused);
    assert_eq!(shown.saves, 0);
}

#[test]
fn a_report_from_before_a_reload_is_not_shown() {
    let mut shown = Shown::new(Some(1.5));
    shown.app.content.note_requested(shown.member);
    assert_eq!(open(&mut shown.app, "https://example.com/zoom"), shown.member);
    shown.turn_of_the_loop();
    let text = shown.text();
    assert!(text.contains("150% requested\n"), "{text}");
}

#[test]
fn escape_lost_capture_and_a_page_that_stops_offering_zoom_each_drop_the_drag() {
    type Interrupt = fn(&mut Shown);
    let interrupts: [(&str, Interrupt); 4] = [
        ("escape", |shown| {
            shown.pane.cancel_leaf(sprigging::CancelReason::Escape);
        }),
        ("capture", |shown| {
            shown.pane.mouse_cancel(0.0, 0.0);
        }),
        ("revoked", |shown| {
            shown.app.content.note_requested(shown.member);
        }),
        ("replaced", |shown| {
            let other = open(&mut shown.app, "https://example.com/other");
            assert_ne!(other, shown.member);
        }),
    ];
    for (name, interrupt) in interrupts {
        let mut shown = Shown::new(None);
        shown.drag(7, [8, 9, 10]);
        assert!(shown.text().contains("Release for 150%"));
        let end = shown.stop(10);
        interrupt(&mut shown);
        shown.turn_of_the_loop();
        assert!(!shown.text().contains("Release"), "{name}: {}", shown.text());
        shown.pane.mouse_release(end.0, end.1);
        shown.turn_of_the_loop();
        assert_eq!((shown.requests(), shown.saves), (vec![], 0), "{name}");
        assert_eq!(shown.app.page_scale(shown.member), 1.0, "{name}");
    }
}

/// The page changes and the drag ends before the shell comes round.
#[test]
fn a_release_that_beats_the_news_of_another_page_is_refused() {
    let mut shown = Shown::new(None);
    shown.drag(7, [8, 9, 10]);
    let other = open(&mut shown.app, "https://example.com/other");
    let (x, y) = shown.stop(10);
    shown.pane.mouse_release(x, y);
    shown.turn_of_the_loop();
    assert_eq!((shown.requests(), shown.saves), (vec![], 0));
    assert_eq!(shown.app.page_scale(other), 1.0);
}

/// Each route has to fail alone, or passing it proves nothing.
#[test]
fn a_covered_dial_refuses_the_pointer_and_a_read_only_one_refuses_assistive_steps() {
    let mut shown = Shown::new(None);
    shown.pane.cover(
        ".zoom-dial-next { position: absolute; left: 0; top: 0; width: 320px; height: 420px; }",
    );
    shown.turn_of_the_loop();
    shown.drag(7, [8, 9, 10]);
    let (x, y) = shown.stop(10);
    shown.pane.mouse_release(x, y);
    shown.turn_of_the_loop();
    assert!(shown.requests().is_empty(), "the cover takes the pointer");
    let target = shown.app.zoom_reading().unwrap().subject.target;
    let ask = PageZoomAsk::To(8);
    shown.app.update(Action::PageZoomSet { target, ask });
    assert_eq!(shown.requests(), [110], "direct adjustment does not need the pointer");

    let mut shown = Shown::new(None);
    let dial = shown.dial();
    shown.pane.session().dom().borrow_mut().set_attribute(
        dial,
        QualName::new(None, "".into(), "aria-readonly".into()),
        "true",
    );
    shown.turn_of_the_loop();
    assert!(!shown.slider().1.supports_action(Access::Decrement));
    assert!(shown.pane.accessibility_action(Access::Decrement, dial, None).is_none());
    shown.pane.focus_traverse(true);
    shown.key(NamedKey::ArrowDown);
    shown.turn_of_the_loop();
    assert_eq!(shown.requests(), [90], "keys do not need the assistive route");
}
