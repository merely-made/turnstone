use super::*;
use domain_store::places::shared::{self, Action};
use graphshell_host::coop::{
    self,
    shared_view::{Change, Person, Position},
};
use std::collections::BTreeSet;
#[derive(Default)]
pub(crate) struct Local {
    share: bool,
    viewport: bool,
    follow: Option<Person>,
    top: usize,
    cursor: Option<(Uuid, u16, u16)>,
    selected: Option<Uuid>,
    items: BTreeSet<Uuid>,
}
impl Local {
    pub(crate) fn clear(&mut self) {
        *self = Self::default()
    }
    pub(crate) fn reconcile(&mut self, data: &coop::Data) {
        let shown = |id: Uuid| data.nodes.iter().any(|n| n.id == id);
        self.items.retain(|id| shown(*id));
        self.selected = self.selected.filter(|id| shown(*id));
        self.cursor = self.cursor.filter(|(id, _, _)| shown(*id));
        self.top = self.top.min(data.nodes.len().saturating_sub(1));
        if let Some(follow) = &self.follow {
            if let Some(top) = data
                .live
                .people
                .iter()
                .find(|(p, _)| p == follow)
                .and_then(|(_, p)| p.top)
                .and_then(|id| data.nodes.iter().position(|n| n.id == id))
            {
                self.top = top;
            } else {
                self.follow = None;
            }
        }
    }
    fn shown(&self, data: &coop::Data) -> Option<Position> {
        (self.share || self.viewport).then(|| Position {
            cursor: self.cursor.filter(|_| self.share),
            selected: self.selected.filter(|_| self.share),
            top: data
                .nodes
                .get(self.top)
                .filter(|_| self.viewport)
                .map(|n| n.id),
        })
    }
}
fn name(p: &Person) -> String {
    coop::hex(p).chars().take(9).collect()
}
fn title(node: &coop::Node) -> String {
    if node.title.is_empty() {
        node.address.clone()
    } else {
        node.title.clone()
    }
}

fn change(panel: &mut Panel, value: Change) {
    let Some(d) = panel.update.data.as_ref() else {
        return;
    };
    panel.send(Command::Shared(control::Request::SharedView {
        graph: d.graph,
        epoch: d.epoch,
        revision: d.revision,
        change: value,
    }));
}
use graphshell_host::coop::control;
fn action(panel: &mut Panel, a: Action) {
    let Some(data) = panel.update.data.as_ref() else {
        return;
    };
    let busy = panel.busy();
    let live = &mut panel.live;
    let id = |i| data.nodes.get(i).map(|n: &coop::Node| n.id);
    let was = live.shown(data);
    match a {
        Action::Select(i) => {
            live.selected = id(i);
        },
        Action::Page(i) => {
            live.follow = None;
            live.top = i;
        },
        Action::Share => {
            live.share = !live.share;
            live.cursor = None;
        },
        Action::Viewport => live.viewport = !live.viewport,
        Action::Follow(i) => {
            live.follow = data.live.people.get(i).map(|(p, _)| *p);
            live.reconcile(data);
        },
        Action::StopFollowing => live.follow = None,
        Action::Cursor(i, x, y) => {
            if !live.share || busy {
                return;
            }
            live.cursor = id(i).map(|id| (id, x, y));
        },
    }
    let now = live.shown(data);
    if now != was {
        change(panel, Change::Show(now));
    }
}
pub(super) fn rows<S: 'static>(
    out: &mut Vec<Child<S>>,
    panel: &Panel,
    get: AccessMut<S>,
    data: &coop::Data,
) {
    let current = &panel.live;
    let graph = data.graph;
    let epoch = data.epoch;
    let revision = data.revision;
    let rows = data
        .nodes
        .iter()
        .map(|n| {
            let mut row = shared::Row {
                label: title(n),
                selected: Some(n.id) == current.selected,
                ..Default::default()
            };
            for (who, pos) in &data.live.people {
                if pos.selected == Some(n.id) {
                    row.others.push(name(who))
                }
                if let Some((id, x, y)) = pos.cursor
                    && id == n.id
                {
                    row.marks.push((name(who), x, y))
                }
            }
            row
        })
        .collect();
    let model = shared::List {
        rows,
        first: current.top,
        sharing: current.share,
        viewport: current.viewport,
        follow: current.follow.as_ref().map(name),
        available: data
            .live
            .people
            .iter()
            .enumerate()
            .filter(|(_, (_, p))| p.top.is_some())
            .map(|(i, (p, _))| (i, name(p)))
            .collect(),
    };
    let shown = move |p: &Panel| {
        p.update
            .data
            .as_ref()
            .is_some_and(|d| d.graph == graph && d.epoch == epoch && d.revision == revision)
    };
    out.push(shared::view(model, move |s: &mut S, a| {
        if let Some(p) = get(s)
            && shown(p)
        {
            action(p, a)
        }
    }));
    if panel.guest {
        if let Some(item) = current.selected {
            out.push(field(11, "Proposed title for selected item", get));
            out.push(Box::new(button(
                "Suggest title to owner",
                move |s: &mut S, _| {
                    if let Some(p) = get(s)
                        && shown(p)
                        && p.live.selected == Some(item)
                    {
                        let title = p.inputs[11].text().to_owned();
                        change(p, Change::Suggest { item, title });
                    }
                },
            )));
        }
        return;
    }
    if let Some(item) = current.selected {
        let label = if current.items.contains(&item) {
            "Remove from invitation"
        } else {
            "Include in invitation"
        };
        out.push(Box::new(button(label, move |s: &mut S, _| {
            if let Some(p) = get(s)
                && shown(p)
                && !p.live.items.remove(&item)
            {
                p.live.items.insert(item);
            }
        })));
    }
    let selected = current.items.clone();
    if !selected.is_empty() {
        let summary = data
            .nodes
            .iter()
            .filter(|n| selected.contains(&n.id))
            .map(|n| format!("{} · {}", title(n), n.address))
            .collect::<Vec<_>>()
            .join("\n");
        out.push(Box::new(el(
            "p",
            format!("Share these titles, addresses and links between them:\n{summary}"),
        )));
        out.push(Box::new(button(
            "Invite reader to selected items",
            move |s: &mut S, _| {
                if let Some(p) = get(s)
                    && shown(p)
                    && p.live.items == selected
                    && !p.busy()
                {
                    p.send(Command::InviteItems {
                        graph,
                        epoch,
                        revision,
                        items: selected.clone(),
                        guest: p.inputs[2].text().into(),
                        output: p.inputs[3].text().into(),
                    });
                }
            },
        )));
    }
    for offer in &data.live.suggestions {
        let request = offer.request;
        let Some(node) = data.nodes.iter().find(|n| n.id == offer.item) else {
            continue;
        };
        out.push(Box::new(el(
            "p",
            format!(
                "{} proposes changing “{}” to “{}”",
                name(&offer.from),
                title(node),
                offer.title
            ),
        )));
        for (accept, label) in [(false, "Decline"), (true, "Accept and save title")] {
            if accept && offer.base != revision {
                continue;
            }
            out.push(Box::new(button(label, move |s: &mut S, _| {
                if let Some(p) = get(s)
                    && shown(p)
                    && !p.busy()
                {
                    change(p, Change::Decide { request, accept })
                }
            })));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_selection_follow_and_sending_a_cursor_are_three_different_choices() {
        let node = Uuid::new_v4();
        let other = Uuid::new_v4();
        let mut data = coop::Data {
            graph: SessionId(Uuid::new_v4()),
            owner: "owner".into(),
            guest: None,
            access: "reader".into(),
            epoch: scenotime::SceneEpoch(1),
            revision: scenotime::Revision(1),
            nodes: vec![],
            authors: vec![],
            relations: vec![],
            parts: None,
            live: Default::default(),
            record_actions: vec![],
        };
        for id in [node, other] {
            data.nodes.push(coop::Node {
                id,
                address: "about:blank".into(),
                title: id.to_string(),
            });
        }
        data.live.people.push((
            [2; 32],
            Position {
                top: Some(other),
                ..Position::default()
            },
        ));
        let (mut panel, rx) = Panel::test_guest(data);
        action(&mut panel, Action::Select(0));
        action(&mut panel, Action::Cursor(1, 50, 50));
        assert!(rx.try_recv().is_err());
        assert_eq!(panel.live.top, 0);
        action(&mut panel, Action::Follow(0));
        assert_eq!(panel.live.top, 1);
        assert!(rx.try_recv().is_err());
        action(&mut panel, Action::Share);
        let (
            _,
            Command::Shared(control::Request::SharedView {
                change: Change::Show(Some(pos)),
                ..
            }),
        ) = rx.try_recv().unwrap()
        else {
            panic!()
        };
        assert_eq!(pos.selected, Some(node));
        assert_eq!(pos.top, None);
        assert_eq!(pos.cursor, None);
        action(&mut panel, Action::Share);
        assert!(matches!(
            rx.try_recv().unwrap().1,
            Command::Shared(control::Request::SharedView {
                change: Change::Show(None),
                ..
            })
        ));
    }
}
