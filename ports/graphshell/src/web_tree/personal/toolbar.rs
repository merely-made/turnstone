//! Region geometry operates in local CSS pixels at every device scale.
//! A pointer owns one press; a hold consumes its release. Actual button
//! children remain individually reachable from the keyboard and accessibility.
use super::*;
use crate::controls::{Binding, Division, Face, Group, paint};
use cambium::{
    PointerButton, PointerEvent, PointerPhase, ShellControl,
    catalogue::ids,
    on_wheel,
    scope_navigation::{HistoryTarget, ScopeCommand, ScopeControls, ScopeDirection},
    shell_control,
};
use turnstone::panes::named::history::menu::{self, Direction};

#[derive(Default)]
pub(super) struct Gesture(Option<Press>);
struct Press {
    pointer: i32,
    viewport: (u32, u32),
    place: String,
    revision: u64,
    member: usize,
    at: (f32, f32),
    hold: String,
    deadline: f64,
}
pub(super) fn cancel(p: &mut TreePage) -> bool {
    p.personal.pointer.0.take().is_some()
}
pub(super) fn due(p: &TreePage) -> bool {
    p.personal.pointer.0.as_ref().is_some_and(|g| {
        g.viewport != p.size
            || g.revision != p.bench.personal.library().revision
            || !g.hold.is_empty() && now_ms() >= g.deadline
    })
}
pub(super) fn poll(p: &mut TreePage) {
    if due(p)
        && let Some(g) = p.personal.pointer.0.take()
        && g.viewport == p.size
        && g.revision == p.bench.personal.library().revision
    {
        p.invoke_control(&g.hold);
    }
}
struct Target {
    place: String,
    group: Group,
    size: (f32, f32),
    revision: u64,
    enabled: Vec<bool>,
}
impl Target {
    fn at(&self, xy: (f32, f32)) -> Option<usize> {
        self.group
            .division
            .member(&self.group.style, self.group.members.len(), xy, self.size)
    }
    fn pointer(&self, p: &mut TreePage, e: PointerEvent) {
        let hit = self.at(e.local);
        if e.phase == PointerPhase::Down {
            let Some(i) = hit else { return };
            let b = &self.group.members[i].binding;
            match e.button {
                PointerButton::Secondary => {
                    if b.secondary.is_empty() {
                        return;
                    }
                    p.invoke_control(&b.secondary);
                },
                PointerButton::Primary => {
                    e.capture_pointer();
                    p.personal.pointer.0 = Some(Press {
                        pointer: e.pointer_id,
                        viewport: p.size,
                        revision: self.revision,
                        place: self.place.clone(),
                        member: i,
                        at: e.local,
                        hold: b.hold.clone(),
                        deadline: now_ms() + menu::HOLD_MS as f64,
                    });
                },
                _ => return,
            }
            e.prop.prevent_default();
            e.prop.stop_propagation();
            return;
        }
        let Some(g) = &p.personal.pointer.0 else {
            return;
        };
        if g.pointer != e.pointer_id || self.place != g.place {
            return;
        }
        if e.phase == PointerPhase::Cancel
            || g.revision != self.revision
            || hit != Some(g.member)
            || (e.local.0 - g.at.0).hypot(e.local.1 - g.at.1) > menu::SLOP
        {
            cancel(p);
        } else if e.phase == PointerPhase::Up {
            e.prop.prevent_default();
            let i = g.member;
            if due(p) {
                poll(p);
            } else if cancel(p) && self.enabled[i] {
                p.invoke_control(&self.group.members[i].binding.command);
            }
        }
    }
}

pub(super) fn group(
    p: &TreePage,
    group: Group,
    place: &str,
    enabled: Vec<bool>,
    nav: bool,
) -> Child {
    let (w, h) = if place.starts_with("panel:") {
        (group.style.width as f32, group.style.height as f32)
    } else {
        group.style.toolbar_size(group.division, nav)
    };
    let t = Rc::new(Target {
        place: place.into(),
        group,
        size: (w, h),
        revision: p.bench.personal.library().revision,
        enabled,
    });
    let g = &t.group;
    let n = g.members.len();
    let hot = p
        .personal
        .pointer
        .0
        .as_ref()
        .filter(|x| x.place == place)
        .map(|x| x.member);
    let mut parts: Vec<Child> = paint::region(&g.style, g.division, n, w, h, hot);
    for (i, m) in g.members.iter().enumerate() {
        let (x, y) = g.division.center(i, n, w, h);
        let primary = m.binding.command.clone();
        let second = m.binding.secondary.clone();
        let label = if m.icon.is_empty() { &m.label } else { &m.icon };
        let enabled = t.enabled[i];
        let (bw, bh) = match g.division {
            Division::Row => (w / n as f32, h),
            Division::Column => (w, h / n as f32),
            Division::Wedges => (w.min(h) * 0.44, w.min(h) * 0.44),
        };
        let mut hint = m.label.clone();
        for (name, id) in [
            ("Secondary", &second),
            ("Hold", &m.binding.hold),
            ("Wheel up", &m.binding.wheel_up),
            ("Wheel down", &m.binding.wheel_down),
            ("Shortcut", &m.binding.shortcut),
        ] {
            if !id.is_empty() {
                hint.push_str(&format!(" · {name}: {id}"));
            }
        }
        let face=button(label,move |p:&mut TreePage,_|{
            if enabled {p.invoke_control(&primary);}
        })
        .attr("class","shell-control personal-face")
        .attr("aria-label",m.label.clone()).attr("title",hint.clone())
        .attr("aria-description",hint)
        .attr("aria-disabled",if enabled{"false"}else{"true"})
        .attr("style",format!("display:flex;align-items:center;justify-content:center;width:100%;height:100%;overflow:hidden;opacity:{};pointer-events:none;background:transparent;border:0;padding:0 {}px;min-width:0;min-height:0;white-space:nowrap;font-size:{}px",if enabled{"1"}else{".4"},g.style.padding.min((bw*0.18) as u8),(bh-2.).clamp(9.,14.)));
        let face = face.attr("data-secondary", second);
        let class = if nav {
            Direction::BOTH[i].class()
        } else {
            "personal-member"
        };
        parts.push(Box::new(el("div", face).attr("class", class).attr(
            "style",
            format!(
                "position:absolute;left:{}px;top:{}px;width:{bw}px;height:{bh}px",
                x - bw / 2.,
                y - bh / 2.
            ),
        )));
    }
    let wheel = t.clone();
    let view=el("div",parts).attr("role","group").attr("aria-label",g.name.clone())
        .attr("class","personal-control")
        .attr("style",format!("position:relative;overflow:hidden;flex-shrink:0;width:{w}px;height:{h}px;margin-right:{}px",g.style.gap));
    Box::new(on_wheel(
        on_pointer(view, move |p: &mut TreePage, e| t.pointer(p, e)),
        move |p: &mut TreePage, e: cambium::WheelEvent| {
            if e.delta.1 == 0. {
                return;
            }
            if let Some(i) = wheel.at(e.local) {
                let id = wheel.group.members[i].binding.wheel(e.delta.1 < 0.);
                if !id.is_empty() {
                    e.prop.prevent_default();
                    e.prop.stop_propagation();
                    p.invoke_control(id);
                }
            }
        },
    ))
}

fn action(label: &str, id: &str) -> Child {
    let id = id.to_owned();
    shell_control(
        label,
        label,
        ShellControl::default(),
        move |p: &mut TreePage, _| {
            p.instrument.panes_open = false;
            p.invoke_control(&id);
        },
    )
}
fn other(items: &mut Vec<Child>, name: &str, b: &Binding) {
    for (gesture, id) in [
        ("Hold", &b.hold),
        ("Secondary", &b.secondary),
        ("Wheel up", &b.wheel_up),
        ("Wheel down", &b.wheel_down),
    ] {
        if !id.is_empty() {
            items.push(action(&format!("{name} · {gesture}"), id));
        }
    }
}
pub(in crate::web_tree) fn append(
    p: &TreePage,
    compact: bool,
    row: &mut Vec<Child>,
    overflow: &mut Vec<Child>,
) {
    requests::refresh(p);
    let l = p.bench.personal.presented();
    let mut room = if compact {
        0.
    } else {
        (p.size.0 as f32 - 970.).max(0.)
    };
    for place in &l.toolbar {
        let Some(g) = l.definitions.get(&place.source) else {
            continue;
        };
        let width = g.style.toolbar_size(g.division, false).0 + g.style.gap as f32 + 6.;
        if room >= width {
            room -= width;
            row.push(group(
                p,
                g.clone(),
                &place.id,
                g.members
                    .iter()
                    .map(|m| dispatch::allowed(p, &m.binding.command))
                    .collect(),
                false,
            ));
        } else {
            for face in &g.members {
                overflow.push(action(&face.label, &face.binding.command));
            }
        }
        for face in &g.members {
            other(overflow, &face.label, &face.binding);
        }
    }
}
pub(in crate::web_tree) fn options(p: &TreePage, items: &mut Vec<Child>) {
    if p.product
        .as_ref()
        .is_some_and(|app| app.control_catalog().get("ui:customize").is_some())
    {
        items.push(action("Customize buttons", "ui:customize"));
    }
    requests::refresh(p);
    let l = p.bench.personal.presented();
    if l.compass.style.is_some() {
        for (name, id) in dispatch::LOCAL[2..4]
            .iter()
            .map(|(id, label)| (*label, *id))
        {
            items.push(action(name, id));
        }
        other(items, "Back", &l.compass.back);
        other(items, "Forward", &l.compass.forward);
    }
}
fn history(id: &str, cmd: &str) -> String {
    if !id.is_empty() {
        id.into()
    } else if cmd == ids::NAV_BACK {
        "nav:back-history".into()
    } else {
        "nav:forward-history".into()
    }
}

pub(in crate::web_tree) fn compass(
    p: &TreePage,
    c: &ScopeControls<HistoryTarget>,
) -> Option<Child> {
    requests::refresh(p);
    let l = p.bench.personal.presented();
    let compass = &l.compass;
    let mut g = Group {
        id: "navigation".into(),
        name: "History".into(),
        division: compass.division,
        style: compass.style.clone()?,
        members: vec![],
    };
    let mut enabled = vec![];
    for (name, icon, trail, cmd, b, d) in [
        ("Back", "‹", "«", ids::NAV_BACK, &compass.back, &c.back),
        (
            "Forward",
            "›",
            "»",
            ids::NAV_FORWARD,
            &compass.forward,
            &c.forward,
        ),
    ] {
        let detail = match d {
            Some(HistoryTarget::Trail(s)) => format!(": Trail to {s}"),
            Some(HistoryTarget::Visit(s)) => format!(": {s}"),
            Some(HistoryTarget::Page) => ": Page".into(),
            None => String::new(),
        };
        g.members.push(Face {
            key: name.into(),
            label: format!("{name}{detail}"),
            icon: if matches!(d, Some(HistoryTarget::Trail(_))) {
                trail
            } else {
                icon
            }
            .into(),
            binding: Binding {
                command: cmd.into(),
                secondary: history(&b.secondary, cmd),
                hold: history(&b.hold, cmd),
                ..b.clone()
            },
        });
        enabled.push(d.is_some());
    }
    let mut row = vec![group(p, g, "navigation", enabled, true)];
    for (icon, name, dir, dest) in [
        ("↑", "Up", ScopeDirection::Up, &c.up),
        ("↓", "Down", ScopeDirection::Down, &c.down),
    ] {
        row.push(shell_control(
            icon,
            name,
            ShellControl {
                disabled: dest.is_none(),
                ..Default::default()
            },
            move |p: &mut TreePage, _| scope_navigation::command(p, ScopeCommand::Navigate(dir)),
        ));
    }
    Some(Box::new(
        el("div", row)
            .attr("class", "history-source")
            .attr("style", "display:flex;align-items:center"),
    ))
}
