//! Build and pick from the same clipped local geometry. DOM rectangles
//! provide the transform and keyboard stops, not the authority to activate.
use super::*;
use crate::controls::{Binding, Division, Group, Style};
use cambium::scope_navigation::{HistoryTarget, ScopeCommand, ScopeDirection};
use genet_scripted_dom::NodeId;
use layout_dom_api::{LocalName, Namespace};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Target {
    pub id: String,
    pub member: usize,
    pub rect: (f32, f32, f32, f32),
    pub binding: Binding,
    pub revision: u64,
}

pub(super) fn width(g: &Group) -> f32 {
    g.style.toolbar_size(g.division, false).0
}

fn sub(label: &str, b: &Binding) -> String {
    let mut hint = label.to_owned();
    for (name, cmd) in [
        ("Secondary", &b.secondary),
        ("Hold", &b.hold),
        ("Wheel up", &b.wheel_up),
        ("Wheel down", &b.wheel_down),
        ("Shortcut", &b.shortcut),
    ] {
        if !cmd.is_empty() {
            hint.push_str(&format!(" · {name}: {cmd}"));
        }
    }
    hint
}

struct Part {
    label: String,
    text: String,
    class: &'static str,
    action: Option<ChromeIntent>,
    binding: Binding,
}
use crate::controls::paint::region;
fn group(
    state: &ChromeState,
    id: &str,
    label: &str,
    style: &Style,
    division: Division,
    w: f32,
    parts: Vec<Part>,
) -> ChromeView {
    let h = style.height.clamp(20, 32) as f32;
    let n = parts.len();
    let hot = state
        .hot_member
        .as_ref()
        .filter(|(owner, _)| owner == id)
        .map(|v| v.1);
    let mut children = region(style, division, n, w, h, hot);
    for (i, m) in parts.into_iter().enumerate() {
        let (cx, cy) = division.center(i, n, w, h);
        let (bw, bh) = match division {
            Division::Row => (w / n as f32, h),
            Division::Column => (w, h / n as f32),
            Division::Wedges => (w.min(h) * 0.44, w.min(h) * 0.44),
        };
        let title = sub(&m.label, &m.binding);
        let disabled = m.action.is_none();
        let button=el::<_,ChromeState,ChromeIntent>("button",m.text)
            .attr("class","shell-control personal-member")
            .attr("aria-label",m.label).attr("title",title)
            .attr("aria-disabled",disabled.to_string())
            .attr("data-member",i.to_string())
            .attr("data-command",m.binding.command)
            .attr("style",format!("display:flex;align-items:center;justify-content:center;overflow:hidden;white-space:nowrap;min-width:0;min-height:0;width:100%;height:100%;border:0;background-color:transparent;padding:0 {}px;font-size:{}px",style.padding.min((bw*0.18) as u8),(bh-2.).clamp(9.,14.)));
        let face: ChromeView = if let Some(intent) = m.action {
            Box::new(on_click(
                button,
                move |_: &mut ChromeState, _: PointerClick| intent.clone(),
            ))
        } else {
            Box::new(button.attr("disabled", ""))
        };
        children.push(Box::new(el("div", face).attr("class", m.class).attr(
            "style",
            format!(
                "position:absolute;left:{}px;top:{}px;width:{bw}px;height:{bh}px",
                cx - bw / 2.,
                cy - bh / 2.
            ),
        )));
    }
    Box::new(el("div",children).attr("class","personal-control").attr("data-placement",id.to_owned())
        .attr("role","group").attr("aria-label",label.to_owned())
        .attr("style",format!("--app-region:no-drag;position:relative;flex:0 0 auto;width:{w}px;height:{h}px;overflow:hidden;margin-right:{}px",style.gap)))
}

pub(super) fn buttons(state: &ChromeState, count: usize) -> Vec<ChromeView> {
    let lib = &state.personal;
    lib.toolbar
        .iter()
        .take(count)
        .filter_map(|p| {
            let g = lib.definitions.get(&p.source)?;
            let parts = g
                .members
                .iter()
                .map(|m| {
                    let available = state.available.contains(&m.binding.command);
                    Part {
                        label: if available {
                            m.label.clone()
                        } else {
                            format!("{} (provider unavailable)", m.label)
                        },
                        text: if m.icon.is_empty() {
                            m.label.clone()
                        } else {
                            m.icon.clone()
                        },
                        class: "personal-face",
                        binding: m.binding.clone(),
                        action: available.then(|| ChromeIntent::Named(m.binding.command.clone())),
                    }
                })
                .collect();
            Some(group(
                state,
                &p.id,
                &g.name,
                &g.style,
                g.division,
                width(g),
                parts,
            ))
        })
        .collect()
}
pub(super) fn menu(state: &ChromeState, visible: usize) -> Vec<ChromeView> {
    let mut rows = vec![];
    for (index, p) in state.personal.toolbar.iter().enumerate() {
        if let Some(g) = state.personal.definitions.get(&p.source) {
            for m in &g.members {
                for (i, (label, id)) in ["", "Secondary", "Hold", "Wheel up", "Wheel down"]
                    .into_iter()
                    .zip(m.binding.actions())
                    .enumerate()
                {
                    if id.is_empty() || (i == 0 && index < visible) {
                        continue;
                    }
                    let name = format!("{} {label}", m.label);
                    rows.push(browser_control(
                        name.clone(),
                        &name,
                        Some(ChromeIntent::Named(id.into())),
                    ));
                }
            }
            let edit = format!("Customize {}", g.name);
            rows.push(browser_control(
                edit.clone(),
                &edit,
                Some(ChromeIntent::Customize(p.id.clone())),
            ));
        }
    }
    rows
}

pub(super) fn navigation(state: &ChromeState) -> Vec<ChromeView> {
    let c = &state.personal.compass;
    let Some(style) = &c.style else {
        return vec![cambium::scope_navigation::scope_controls(
            state.scope_controls.clone(),
            scope_chrome_intent,
        )];
    };
    let sc = &state.scope_controls;
    let parts = [
        ("Back", ScopeDirection::Back, &sc.back, &c.back),
        ("Forward", ScopeDirection::Forward, &sc.forward, &c.forward),
    ]
    .into_iter()
    .map(|(label, dir, target, b)| {
        let back = dir == ScopeDirection::Back;
        let trail = matches!(target, Some(HistoryTarget::Trail(_)));
        let text = match (back, trail) {
            (true, true) => "«",
            (false, true) => "»",
            (true, false) => "‹",
            (false, false) => "›",
        };
        let name = match target {
            Some(HistoryTarget::Visit(t) | HistoryTarget::Trail(t)) => format!("{label}: {t}"),
            _ => label.into(),
        };
        Part {
            label: name,
            text: text.into(),
            class: if back { "scope-back" } else { "scope-forward" },
            action: target
                .as_ref()
                .map(|_| ChromeIntent::Scope(ScopeCommand::Navigate(dir))),
            binding: b.clone(),
        }
    })
    .collect();
    let width = style.toolbar_size(c.division, true).0;
    let nav = group(
        state,
        "navigation",
        "History",
        style,
        c.division,
        width,
        parts,
    );
    let vertical = [
        ("Up", "↑", ScopeDirection::Up, &sc.up),
        ("Down", "↓", ScopeDirection::Down, &sc.down),
    ]
    .into_iter()
    .map(|(name, text, d, target)| {
        let b = el::<_, ChromeState, ChromeIntent>("button", text)
            .attr("class", "shell-control")
            .attr("aria-label", name)
            .attr(
                "style",
                "width:22px;min-width:0;height:16px;min-height:0;padding:0",
            );
        if target.is_some() {
            Box::new(on_click(b, move |_: &mut ChromeState, _: PointerClick| {
                ChromeIntent::Scope(ScopeCommand::Navigate(d))
            })) as ChromeView
        } else {
            Box::new(b.attr("aria-disabled", "true").attr("disabled", "")) as ChromeView
        }
    })
    .collect::<Vec<_>>();
    vec![
        nav,
        Box::new(el("div", vertical).attr("style", "display:flex;flex-direction:column")),
    ]
}

impl ChromeSurfaces {
    fn local_target(&self, node: NodeId, x: f32, y: f32) -> Option<(Target, NodeId)> {
        let root = self.runner.window_root(self.projections[0])?;
        let dom = self.dom.borrow();
        let rect = self.layouts[0].placed_rect(&dom, root, node)?;
        let id = dom.attribute(
            node,
            &Namespace::default(),
            &LocalName::from("data-placement"),
        )?;
        let lib = &self.runner.state().personal;
        let (l, t, w, h) = rect;
        // The snapshot is logical. Shell input, including held touches, is physical.
        // Retain the physical footprint so a DPI change cancels an old press.
        let scale = self.window_scale(0);
        let pt = (x / scale - l, y / scale - t);
        let rect = (l * scale, t * scale, w * scale, h * scale);
        let (member, b) = if id == "navigation" {
            let c = &lib.compass;
            let i = c.division.member(c.style.as_ref()?, 2, pt, (w, h))?;
            let b = if i == 0 { &c.back } else { &c.forward };
            (i, b)
        } else {
            let p = lib.toolbar.iter().find(|p| p.id == id)?;
            let g = lib.definitions.get(&p.source)?;
            let i = g.division.member(&g.style, g.members.len(), pt, (w, h))?;
            (i, &g.members[i].binding)
        };
        let button = *dom.all_with_class(node, "personal-member").get(member)?;
        if dom.attribute(
            button,
            &Namespace::default(),
            &LocalName::from("aria-disabled"),
        ) == Some("true")
        {
            return None;
        }
        Some((
            Target {
                id: id.into(),
                member,
                rect,
                binding: b.clone(),
                revision: lib.revision,
            },
            button,
        ))
    }
    pub(super) fn retarget(&self, hit: Option<NodeId>, x: f32, y: f32) -> Option<NodeId> {
        let dom = self.dom.borrow();
        for node in std::iter::successors(hit, |n| dom.parent(*n)) {
            if dom
                .attribute(
                    node,
                    &Namespace::default(),
                    &LocalName::from("data-placement"),
                )
                .is_some()
            {
                return self.local_target(node, x, y).map(|(_, button)| button);
            }
        }
        hit
    }
    pub(super) fn personal_at(&self, x: f32, y: f32) -> Option<Target> {
        if self.has_menu() || self.runner.state().open {
            return None;
        }
        let root = self.runner.window_root(self.projections[0])?;
        let dom = self.dom.borrow();
        dom.all_with_class(root, "personal-control")
            .into_iter()
            .find_map(|n| self.local_target(n, x, y).map(|p| p.0))
    }
    pub(super) fn member_context(&self, node: NodeId) -> Option<ChromeIntent> {
        let dom = self.dom.borrow();
        let get = |n, name: &str| dom.attribute(n, &Namespace::default(), &LocalName::from(name));
        let index = get(node, "data-member")?.parse::<usize>().ok()?;
        let id = std::iter::successors(Some(node), |n| dom.parent(*n))
            .find_map(|n| get(n, "data-placement"))?;
        let lib = &self.runner.state().personal;
        let p = lib.toolbar.iter().find(|p| p.id == id)?;
        let b = &lib.definitions.get(&p.source)?.members.get(index)?.binding;
        Some(if b.secondary.is_empty() {
            ChromeIntent::Customize(id.to_owned())
        } else {
            ChromeIntent::Named(b.secondary.clone())
        })
    }
    pub(crate) fn focused_member_context(&self) -> Option<ChromeIntent> {
        self.member_context(self.focused_control()?)
    }
    pub(crate) fn wheel_command(&self, x: f32, y: f32, up: bool) -> Option<String> {
        let b = self.personal_at(x, y)?.binding;
        let cmd = b.wheel(up);
        (!cmd.is_empty()).then(|| cmd.to_owned())
    }
    pub(crate) fn history_secondary(&mut self, d: HistoryDirection) -> Option<String> {
        let c = &self.runner.state().personal.compass;
        let b = if d.forward() { &c.forward } else { &c.back };
        if !b.secondary.is_empty() {
            return Some(b.secondary.clone());
        }
        self.open_history_menu(d);
        None
    }
}

pub(super) fn pane_rows(state: &ChromeState, rows: &mut Vec<ChromeView>) {
    if crate::controls::places::admitted(&state.project) {
        use crate::controls::places::*;
        for (role, name) in std::iter::once((Role::Builtin(PICKER), "Personal panes…".into()))
            .chain(state.personal.views())
        {
            rows.push(browser_button(
                &name,
                Some(ChromeIntent::Activity(
                    role,
                    crate::panes::ActivityPlacement::Base,
                )),
            ));
        }
    }
}
