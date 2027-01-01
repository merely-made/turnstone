//! The painted outline, pointer hit and focusable buttons share one division.
use super::*;
use crate::controls::{Binding, Division, Group, paint::region};
use crate::panes::named::history::menu::{HOLD_MS, SLOP};
use layout_dom_api::{LocalName, Namespace};
use std::time::{Duration, Instant};

pub(super) fn group(g: &Group, place: &str) -> SettingsView {
    let (w, h) = (g.style.width as f32, g.style.height as f32);
    let n = g.members.len();
    let mut children = region(&g.style, g.division, n, w, h, None);
    for (i, m) in g.members.iter().enumerate() {
        let (cx, cy) = g.division.center(i, n, w, h);
        let (bw, bh) = match g.division {
            Division::Row => (w / n as f32, h),
            Division::Column => (w, h / n as f32),
            Division::Wedges => (w.min(h) * 0.44, w.min(h) * 0.44),
        };
        let command = m.binding.command.clone();
        let text = if m.icon.is_empty() { &m.label } else { &m.icon };
        let style = format!(
            "position:absolute;left:{}px;top:{}px;width:{bw}px;height:{bh}px;\
             min-width:0;min-height:0;border:0;padding:0;overflow:hidden;\
             white-space:nowrap;background-color:transparent",
            cx - bw / 2.,
            cy - bh / 2.
        );
        let face = button(
            text,
            move |s: &mut SettingsState, _: cambium::PointerClick| {
                s.live_settings
                    .request_action(crate::action::Action::InvokeNamed(command.clone()))
            },
        )
        .attr("aria-label", m.label.clone())
        .attr("title", m.label.clone())
        .attr("data-secondary", m.binding.secondary.clone())
        .attr("data-action", m.binding.command.clone())
        .attr("class", "shell-control personal-member")
        .attr("style", style);
        children.push(Box::new(face));
    }
    Box::new(
        el("div", children)
            .attr("class", "pane-group")
            .attr("role", "group")
            .attr("aria-label", g.name.clone())
            .attr("data-group", g.id.clone())
            .attr("data-instance", place.to_owned())
            .attr(
                "style",
                format!("position:relative;flex-shrink:0;width:{w}px;height:{h}px"),
            ),
    )
}
#[derive(PartialEq, Clone)]
struct Contact {
    site: String,
    revision: u64,
    index: usize,
    action: Binding,
}
pub(super) struct Press {
    hit: Contact,
    origin: (f32, f32),
    since: Instant,
    finger: Option<u64>,
}
impl SettingsPane {
    fn contact(&self, x: f32, y: f32) -> Option<Contact> {
        let dom = self.dom.borrow();
        let root = self
            .mount
            .as_ref()
            .map_or_else(|| dom.document(), cambium::RetainedMount::node);
        for node in dom.all_with_class(root, "pane-group") {
            let Some((l, t, w, h)) = self.layout.painted_rect(&dom, node) else {
                continue;
            };
            if x < l || y < t || x >= l + w || y >= t + h {
                continue;
            }
            let attr = |name: &'static str| {
                dom.attribute(node, &Namespace::default(), &LocalName::from(name))
            };
            let library = self.runner.state().bench.personal.presented();
            let g = library.definitions.get(attr("data-group")?)?;
            let index = g
                .division
                .member(&g.style, g.members.len(), (x - l, y - t), (w, h))?;
            return Some(Contact {
                site: attr("data-instance")?.into(),
                revision: library.revision,
                index,
                action: g.members[index].binding.clone(),
            });
        }
        None
    }
    pub(crate) fn start_member(&mut self, x: f32, y: f32) -> bool {
        self.member = None;
        let Some(hit) = self.contact(x, y) else {
            return false;
        };
        self.member = Some(Press {
            hit,
            origin: (x, y),
            since: Instant::now(),
            finger: None,
        });
        true
    }
    pub(crate) fn start_touch(&mut self, id: u64, local: (f32, f32)) -> bool {
        if self.member.is_some() || !self.start_member(local.0, local.1) {
            return false;
        }
        if let Some(p) = &mut self.member {
            p.finger = Some(id);
        }
        true
    }
    pub(crate) fn member_touch(&self, id: u64) -> bool {
        self.member.as_ref().is_some_and(|p| p.finger == Some(id))
    }
    pub(crate) fn member_motion(&mut self, at: Option<(f32, f32)>) {
        if let Some(p) = self.member.as_ref()
            && at.is_none_or(|(x, y)| (x - p.origin.0).hypot(y - p.origin.1) > SLOP)
        {
            self.member = None;
        }
    }
    pub(crate) fn hold_deadline(&self) -> Option<Instant> {
        let press = self.member.as_ref()?;
        (!press.hit.action.hold.is_empty()).then(|| press.since + Duration::from_millis(HOLD_MS))
    }
    pub(crate) fn poll_member(&mut self, now: Instant) -> Option<String> {
        if self.hold_deadline()? > now {
            return None;
        }
        let p = self.member.take()?;
        (self.contact(p.origin.0, p.origin.1)? == p.hit).then_some(p.hit.action.hold)
    }
    pub(crate) fn release_member(&mut self, local: Option<(f32, f32)>) -> Option<String> {
        let press = self.member.take()?;
        let (x, y) = local?;
        if (x - press.origin.0).hypot(y - press.origin.1) > SLOP || self.contact(x, y)? != press.hit
        {
            return None;
        }
        let b = press.hit.action;
        Some(
            if !b.hold.is_empty() && press.since.elapsed() >= Duration::from_millis(HOLD_MS) {
                b.hold
            } else {
                b.command
            },
        )
    }
    pub(crate) fn member_action(&self, at: (f32, f32), wheel: Option<bool>) -> Option<String> {
        let b = self.contact(at.0, at.1)?.action;
        let id = wheel.map_or(b.secondary.as_str(), |up| b.wheel(up));
        (!id.is_empty()).then(|| id.to_owned())
    }
    pub(crate) fn member_secondary(&self) -> Option<String> {
        self.result_attr(self.runner.focus()?, "data-secondary")
            .filter(|id| !id.is_empty())
    }
    pub(crate) fn pressing_member(&self) -> bool {
        self.member.is_some()
    }
}

#[test]
fn panel_has_real_clipped_independent_members_and_one_activation() {
    use crate::controls::*;
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().to_owned());
    let id = key();
    let group = Group {
        id: key(),
        name: "Navigation".into(),
        style: Style {
            width: 128,
            height: 96,
            shape: Shape::Circle,
            ..Default::default()
        },
        division: Division::Wedges,
        members: ["A", "B"]
            .into_iter()
            .map(|label| Face {
                key: key(),
                label: label.into(),
                binding: Binding {
                    command: format!("click:{label}"),
                    secondary: format!("menu:{label}"),
                    wheel_up: format!("up:{label}"),
                    hold: format!("hold:{label}"),
                    ..Default::default()
                },
                ..Default::default()
            })
            .collect(),
    };
    pane.runner.update(|s| {
        s.bench
            .personal
            .change(|l| {
                l.panels.push(Panel {
                    id: id.clone(),
                    name: "Example".into(),
                    blocks: vec![Placement::new(&group.id)],
                });
                l.definitions.insert(group.id.clone(), group.clone());
            })
            .unwrap();
        s.bench.role = places::Role::from_uuid(&id);
    });
    pane.sync();
    let _ = pane.scene(790, 630, 1.);
    let (x, y, w, h) = {
        let dom = pane.dom.borrow();
        let members = dom.all_with_class(dom.document(), "personal-member");
        assert_eq!(members.len(), 2);
        let node = dom.all_with_class(dom.document(), "pane-group")[0];
        pane.layout.painted_rect(&dom, node).unwrap()
    };
    assert!(pane.contact(x + 1., y + 1.).is_none());
    for (i, label) in ["A", "B"].iter().enumerate() {
        let (cx, cy) = group.division.center(i, 2, w, h);
        let point = (x + cx, y + cy);
        assert_eq!(
            pane.member_action(point, None),
            Some(format!("menu:{label}"))
        );
        assert_eq!(
            pane.member_action(point, Some(true)),
            Some(format!("up:{label}"))
        );
        pane.click(point.0, point.1, 790, 630);
        assert_eq!(
            pane.release_member(Some(point)),
            Some(format!("click:{label}"))
        );
        assert!(pane.start_member(point.0, point.1));
        assert_eq!(
            pane.poll_member(Instant::now() + Duration::from_secs(2)),
            Some(format!("hold:{label}"))
        );
        assert_eq!(pane.release_member(Some(point)), None);
        assert!(pane.start_member(point.0, point.1));
        pane.member_motion(None);
        assert!(pane.release_member(Some(point)).is_none());
    }
}
