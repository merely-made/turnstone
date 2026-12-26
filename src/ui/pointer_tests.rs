use super::*;

const WIDTH: u32 = 200;
const HEIGHT: u32 = 160;
const SHEET: &str = "
    div { display:block; }
    #under, #over { position:absolute; left:10px; top:10px; width:80px; height:40px; }
    #under { z-index:2; }
    #scroller { position:absolute; left:100px; top:10px; width:80px; height:40px; overflow:hidden; }
    .row { height:30px; }
    #veil { position:absolute; left:0; top:80px; width:200px; height:40px; pointer-events:none; }
    #floor { position:absolute; left:0; top:80px; width:200px; height:40px; }
    #under:hover, .row:hover { color:rgb(1, 2, 3); }
    .row:focus { color:rgb(4, 5, 6); }
    .row:focus-visible { outline:2px solid; }
    #floor:hover { height:10px; }
";
const POINTED: &str = "rgb(1, 2, 3)";
const FOCUSED: &str = "rgb(4, 5, 6)";

struct Page {
    dom: ScriptedDom,
    layout: RetainedLayout,
}

impl Page {
    fn new() -> Self {
        let mut dom = ScriptedDom::new();
        let document = dom.document();
        dom.set_inner_html(
            document,
            r#"<div id="page"><div id="under">Under</div><div id="over">Over</div>
            <div id="scroller"><div class="row" id="one">One</div><div class="row" id="two">Two</div>
            <div class="row" id="three">Three</div></div>
            <div id="floor">Floor</div><div id="veil"></div></div>"#,
        );
        let mut page = Self {
            dom,
            layout: RetainedLayout::new(),
        };
        page.ops();
        page
    }

    fn node(&self, id: &str) -> DomNodeId {
        let mut found = None;
        walk_dom(&self.dom, self.dom.document(), &mut |node| {
            if self
                .dom
                .attribute(node, &Namespace::default(), &LocalName::from("id"))
                == Some(id)
            {
                found = Some(node);
            }
        });
        found.unwrap()
    }

    fn hit(&mut self, x: f32, y: f32) -> Option<DomNodeId> {
        self.layout
            .hit_test(&mut self.dom, SHEET, WIDTH, HEIGHT, x, y)
    }

    fn point(&mut self, at: Option<(f32, f32)>) -> bool {
        self.layout.point_at(&self.dom, at)
    }

    fn color(&self, id: &str) -> String {
        let snapshot = self.layout.snapshot.as_ref().unwrap();
        snapshot
            .styles()
            .computed_style(self.node(id), "color")
            .unwrap()
    }

    fn height(&self, id: &str) -> f32 {
        let snapshot = self.layout.snapshot.as_ref().unwrap();
        snapshot.fragments().get(self.node(id)).unwrap().height
    }

    fn ops(&mut self) -> usize {
        self.layout
            .scene(&mut self.dom, SHEET, WIDTH, HEIGHT)
            .ops
            .len()
    }
}

#[test]
fn what_is_painted_on_top_takes_the_pointer() {
    let mut page = Page::new();
    assert_eq!(page.hit(50.0, 30.0), Some(page.node("under")));
    assert_eq!(page.hit(50.0, 100.0), Some(page.node("floor")));
}

#[test]
fn a_scroller_hides_the_rest_of_its_rows_from_the_pointer() {
    let mut page = Page::new();
    let (one, two, three) = (page.node("one"), page.node("two"), page.node("three"));
    assert_eq!(page.hit(140.0, 20.0), Some(one));
    assert_eq!(page.hit(140.0, 45.0), Some(two));
    assert!(![Some(two), Some(three)].contains(&page.hit(140.0, 60.0)));
    page.layout
        .element_scroll
        .insert(page.node("scroller"), (0.0, 30.0));
    assert_eq!(page.hit(140.0, 20.0), Some(two));
    assert_eq!(page.hit(140.0, 45.0), Some(three));
}

#[test]
fn a_pointer_outside_the_pane_finds_nothing() {
    let mut page = Page::new();
    for (x, y) in [
        (-1.0, 20.0),
        (20.0, -1.0),
        (WIDTH as f32 + 1.0, 20.0),
        (20.0, HEIGHT as f32 + 1.0),
        (f32::NAN, 20.0),
    ] {
        assert_eq!(page.hit(x, y), None, "{x}, {y}");
    }
}

#[test]
fn the_focus_ring_is_drawn_only_for_a_focus_that_shows() {
    let mut page = Page::new();
    let bare = page.ops();
    let one = page.node("one");
    page.layout.set_focused(Some(one), true);
    assert!(page.ops() > bare);
    page.layout.set_focused(Some(one), false);
    assert_eq!(page.ops(), bare);
    page.layout.set_focused(Some(one), true);
    assert!(page.ops() > bare);
    page.layout.set_focused(None, true);
    assert_eq!(page.ops(), bare);
    assert_eq!(page.layout.rebuilds(), 1);
}

#[test]
fn what_is_under_the_pointer_takes_its_hover_style() {
    let mut page = Page::new();
    let bare = page.color("under");
    assert!(page.point(Some((50.0, 30.0))));
    assert_eq!(page.color("under"), POINTED);
    assert!(!page.point(Some((52.0, 31.0))));
    assert!(page.point(Some((5.0, 5.0))));
    assert_eq!(page.color("under"), bare);
    assert!(page.point(Some((50.0, 30.0))));
    assert!(page.point(None));
    assert_eq!(page.color("under"), bare);
    assert_eq!(page.layout.rebuilds(), 1);
}

#[test]
fn rows_scrolled_under_a_resting_pointer_take_its_style() {
    let mut page = Page::new();
    page.point(Some((140.0, 20.0)));
    assert_eq!(page.color("one"), POINTED);
    page.layout
        .element_scroll
        .insert(page.node("scroller"), (0.0, 30.0));
    page.ops();
    assert_ne!(page.color("one"), POINTED);
    assert_eq!(page.color("two"), POINTED);
}

#[test]
fn a_hover_that_takes_its_element_from_under_the_pointer_rests() {
    let mut page = Page::new();
    assert!(page.point(Some((50.0, 110.0))));
    for _ in 0..3 {
        page.ops();
        assert_eq!(page.height("floor"), 10.0);
    }
    assert!(page.point(Some((50.0, 111.0))));
    assert_eq!(page.height("floor"), 40.0);
}

#[test]
fn the_row_after_a_removed_one_takes_the_hover() {
    let mut page = Page::new();
    page.point(Some((140.0, 20.0)));
    let one = page.node("one");
    page.dom.remove(one);
    page.ops();
    assert_eq!(page.color("two"), POINTED);
}

#[test]
fn only_the_focused_row_takes_its_focus_style() {
    let mut page = Page::new();
    page.layout.set_focused(Some(page.node("two")), false);
    page.ops();
    assert_eq!(page.color("two"), FOCUSED);
    assert_ne!(page.color("one"), FOCUSED);
    page.layout.set_focused(None, false);
    page.ops();
    assert_ne!(page.color("two"), FOCUSED);
}
