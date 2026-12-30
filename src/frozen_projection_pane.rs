use std::cell::RefCell;
use std::rc::Rc;

use cambium::{AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, el, text};
use genet_scripted_dom::ScriptedDom;
use graphshell_client::frozen::{FrozenScene, Satisfaction};
use layout_dom_api::LayoutDom;

use crate::app::App;

struct FrozenProjectionPaneState {
    frozen: Option<FrozenScene>,
    satisfaction: Option<String>,
}

type FrozenProjectionPaneView =
    Box<dyn AnyView<FrozenProjectionPaneState, (), GenetCtx, GenetElement>>;
type FrozenProjectionPaneRunner = GenetAppRunner<
    FrozenProjectionPaneState,
    fn(&FrozenProjectionPaneState) -> FrozenProjectionPaneView,
    FrozenProjectionPaneView,
    (),
>;

fn role_word(role: graphshell_client::frozen::FrozenRole) -> &'static str {
    use graphshell_client::frozen::FrozenRole;
    match role {
        FrozenRole::Symbol => "symbol",
        FrozenRole::Object => "object",
        FrozenRole::LiveContent => "live content",
    }
}

fn frozen_projection_pane_view(state: &FrozenProjectionPaneState) -> FrozenProjectionPaneView {
    let mut rows: Vec<FrozenProjectionPaneView> = Vec::new();

    let Some(frozen) = &state.frozen else {
        rows.push(Box::new(
            el::<_, FrozenProjectionPaneState, ()>("div", text("No projection to freeze yet."))
                .attr("class", "pane-empty"),
        ));
        return wrap(state, rows);
    };

    rows.push(Box::new(
        el::<_, FrozenProjectionPaneState, ()>("div", text(frozen.name.clone()))
            .attr("class", "list-section-title"),
    ));
    rows.push(Box::new(
        el::<_, FrozenProjectionPaneState, ()>("div", text(frozen.summary.clone()))
            .attr("class", "list-row muted")
            .attr("data-frozen-summary", ""),
    ));
    if let Some(line) = &state.satisfaction {
        rows.push(Box::new(
            el::<_, FrozenProjectionPaneState, ()>("div", text(line.clone()))
                .attr("class", "list-row muted")
                .attr("data-frozen-satisfaction", ""),
        ));
    }

    let mut items: Vec<FrozenProjectionPaneView> = Vec::new();
    for instance in &frozen.instances {
        items.push(Box::new(
            el::<_, FrozenProjectionPaneState, ()>(
                "div",
                text(format!("{} · {}", instance.name, role_word(instance.role))),
            )
            .attr("class", "list-row")
            .attr("role", "listitem")
            .attr("aria-label", instance.name.clone())
            .attr("data-source-id", instance.source.id.clone()),
        ));
    }
    rows.push(Box::new(
        el::<_, FrozenProjectionPaneState, ()>("div", items)
            .attr("role", "list")
            .attr("aria-label", format!("{} items", frozen.instances.len())),
    ));
    for relation in &frozen.relations {
        let kind = relation
            .kind
            .clone()
            .unwrap_or_else(|| "related to".to_owned());
        rows.push(Box::new(
            el::<_, FrozenProjectionPaneState, ()>(
                "div",
                text(format!("{} {} {}", relation.from, kind, relation.to)),
            )
            .attr("class", "list-row muted")
            .attr("data-frozen-relation", ""),
        ));
    }
    for held in &frozen.unmet_holds {
        rows.push(Box::new(
            el::<_, FrozenProjectionPaneState, ()>(
                "div",
                text(format!(
                    "{} could not be placed at ({}, {})",
                    held.source.id, held.at.x, held.at.y
                )),
            )
            .attr("class", "list-row action")
            .attr("data-frozen-unmet", ""),
        ));
    }
    wrap(state, rows)
}

fn wrap(
    state: &FrozenProjectionPaneState,
    rows: Vec<FrozenProjectionPaneView>,
) -> FrozenProjectionPaneView {
    Box::new(
        el::<_, FrozenProjectionPaneState, ()>("div", rows)
            .attr("role", "document")
            .attr("aria-label", state.frozen.as_ref().map_or("Frozen projection", |scene| scene.name.as_str()).to_owned())
            .attr("class", "pane")
            .attr("style", crate::panes::WHOLE_SLOT),
    )
}

pub struct FrozenProjectionPane {
    dom: DomHandle,
    runner: FrozenProjectionPaneRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

impl FrozenProjectionPane {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = FrozenProjectionPaneState {
            frozen: None,
            satisfaction: None,
        };
        let runner = FrozenProjectionPaneRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            frozen_projection_pane_view
                as fn(&FrozenProjectionPaneState) -> FrozenProjectionPaneView,
            state,
        );
        Self {
            mount: mount.clone(),
            dom,
            runner,
            scroll: crate::ui::PaneScroll::new(),
            layout: crate::ui::RetainedLayout::new_at(
                mount.as_ref().map(cambium::RetainedMount::node),
            ),
        }
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub(crate) fn inline_focus(&self) -> Option<genet_scripted_dom::NodeId> {
        self.runner.focus()
    }
    pub(crate) fn focus_inline(&mut self, node: genet_scripted_dom::NodeId) -> bool {
        let Some(mount) = &self.mount else {
            return false;
        };
        if !cambium_rootstock::WindowDom::new(&self.dom.borrow(), mount.node()).contains(node) {
            return false;
        }
        self.runner.set_focus(Some(node));
        true
    }
    pub(crate) fn inline_selector(
        &self,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        self.layout.selector_point(&self.dom.borrow(), selector)
    }
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) {
        let _: Vec<()> = self.runner.dispatch_key(event);
    }
    pub(crate) fn blur_inline(&mut self) {
        self.runner.set_focus(None);
    }
    pub(crate) fn reveal_focus(&mut self) {
        if let Some(node) = self.runner.focus() {
            self.layout.reveal(&self.dom.borrow(), node, &mut self.scroll);
        }
    }
    pub(crate) fn inline_accepts_text(&self) -> bool {
        self.layout
            .editable_focus(&self.dom.borrow(), self.runner.focus())
    }
    pub(crate) fn inline_cursor_area(&self) -> Option<(f32, f32, f32, f32)> {
        self.layout
            .cursor_area(&self.dom.borrow(), self.runner.focus())
    }
    pub(crate) fn inline_mount(&self) -> Option<cambium::RetainedMount> {
        self.mount.clone()
    }
    pub(crate) fn unbind_inline(&mut self) {
        self.layout.unbind_inline();
    }
    pub(crate) fn bind_inline(&mut self, layout: &crate::ui::InlineLayoutHandle) {
        if let Some(mount) = &self.mount {
            self.layout.bind_inline(layout, mount);
        }
    }

    pub fn sync(&mut self, app: &App) {
        let graph = app.graph_runtimes.graph();
        let scene = crate::remote_projection::disclose_scene(
            graph,
            app.graph_runtimes.focused_key(),
            (248.0, 168.0),
            sceno::Spiral::default(),
        );
        let names = graph
            .nodes()
            .map(|(key, node)| {
                (
                    sceno::SourceRef::new(cartography::MERE_GRAPH_ADAPTER, node.id.to_string()),
                    graph.node_display_label(key),
                )
            })
            .collect();
        let satisfaction = Satisfaction {
            honored: scene.honored_holds.len(),
            unmet: scene.unmet_holds.len(),
        }
        .line();
        let frozen = FrozenScene::freeze(&scene, "Disclosed projection", &names);
        self.runner.update(|state| {
            state.frozen = Some(frozen);
            state.satisfaction = satisfaction;
        });
    }

    pub fn scene(&mut self, w: u32, h: u32, scale: f32) -> netrender::Scene {
        self.layout.set_scale(scale);
        self.layout.scene_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            &mut self.scroll,
        )
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        if let Some(node) = hit {
            let _: Vec<()> = self
                .runner
                .dispatch_click(node, cambium::PointerClick::at((x, y)));
        }
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }
}
