use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, ListRow, ListSection, PointerClick,
    el, sectioned_list,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use crate::app::App;
use crate::trail_view::{RowAction, TrailRow, trail_rows};

pub enum TrailPaneAction {
    Edited,
    Place(Box<crate::action::Action>),
    Navigate(String),
    Recover(String),
    RecoverSession(String),
}

impl cambium::Action for TrailPaneAction {}

struct Places {
    session: crate::panes::SessionId,
    joined: bool,
    status: Vec<String>,
    filter: cambium::TextInput,
}

pub(crate) const VERSIONS: [(&str, browsing::Side); 2] = [
    ("Keep this device's version", browsing::Side::Ours),
    ("Use the other device's version", browsing::Side::Theirs),
];

struct TrailState {
    deck:crate::controls::deck::Deck,
    differs: bool,
    places: Option<Places>,
    sheet: Option<crate::app::sheet::Sheet>,
    draft: cambium::TextInput,
    sections: Vec<(String, Vec<TrailRow>)>,
}

type TrailView = Box<dyn AnyView<TrailState, TrailPaneAction, GenetCtx, GenetElement>>;
type TrailRunner =
    GenetAppRunner<TrailState, fn(&TrailState) -> TrailView, TrailView, TrailPaneAction>;

fn sectioned(rows: Vec<TrailRow>) -> Vec<(String, Vec<TrailRow>)> {
    let mut out: Vec<(String, Vec<TrailRow>)> = Vec::new();
    for row in rows {
        match row.action {
            RowAction::Title => out.push((row.text, Vec::new())),
            _ => match out.last_mut() {
                Some((_, rows)) => rows.push(row),
                None => out.push((String::new(), vec![row])),
            },
        }
    }
    out
}

fn places_view(state:&TrailState,places: &Places) -> TrailView {
    use crate::action::Action;
    let mut controls: Vec<TrailView> = Vec::new();
    let mut command = |label: &'static str, action: Action| {
        controls.push(Box::new(cambium::on_click(
            el("button", label).attr("class", "places-command"),
            move |_: &mut TrailState, _: PointerClick| {
                TrailPaneAction::Place(Box::new(action.clone()))
            },
        )));
    };
    if places.joined {
        command("Message", Action::BeginSendPlaceMessage);
        command("Invite a reader", Action::BeginInviteToPlaceAsReader);
        command("Invite a writer", Action::BeginInviteToPlace);
        command("Export card", Action::BeginExportPlaceCard);
        command("Refresh contact", Action::BeginRefreshPlaceContact);
    } else {
        command("Found a place", Action::BeginFoundPlace);
        command("Join from file", Action::BeginJoinPlaceFile);
        command("Offer prekey", Action::BeginOfferPlacePrekey);
    }
    command("Refresh status", Action::ShowPlaceStatus);
    command("Rename session", Action::BeginRenameSession);
    let status = crate::status_filter::view(
        "Filter place status",
        &places.filter,
        &places.status,
        |state: &mut TrailState| &mut state.places.as_mut().expect("visible Places pane").filter,
    );
    let status = cambium::map_action(status, |_, ()| TrailPaneAction::Edited);
    Box::new(
        el(
            "section",
            state.deck.view("Places",|s:&mut TrailState|&mut s.deck,vec![
                ("Status","place connection peers",Box::new(status)),
                ("Actions","invite join message rename session export contact",Box::new(el("div", controls).attr("class", "places-actions"))),
            ]),
        )
        .attr("class", "pane places-pane"),
    )
}

fn answer_sheet(state: &TrailState, submit: bool) -> Option<TrailPaneAction> {
    Some(TrailPaneAction::Place(Box::new(
        crate::action::Action::AnswerSheet {
            id: state.sheet?.id,
            text: submit.then(|| state.draft.text().to_owned()),
        },
    )))
}

fn sheet_view(sheet: crate::app::sheet::Sheet) -> TrailView {
    let label = sheet.prompt.label();
    let input = cambium::lens(
        move |draft: &mut cambium::TextInput| {
            cambium::request_focus(
                cambium::text_field_typed(draft).attr("aria-label", label),
                true,
            )
        },
        |state: &mut TrailState| &mut state.draft,
    );
    let input = cambium::map_action(input, |_, ()| TrailPaneAction::Edited);
    let button = |name: &'static str, submit| {
        cambium::on_click(
            el("button", name).attr("class", "places-command"),
            move |state: &mut TrailState, _: PointerClick| answer_sheet(state, submit),
        )
    };
    Box::new(
        el(
            "section",
            (
                el("div", label).attr("class", "pane-prompt"),
                el("div", input).attr("class", "pane-input"),
                el("div", (button("Submit", true), button("Cancel", false)))
                    .attr("class", "places-actions"),
            ),
        )
        .attr("class", "pane places-pane")
        .attr("role", "dialog")
        .attr("aria-label", label),
    )
}

fn versions_view() -> TrailView {
    let choices: Vec<TrailView> = VERSIONS
        .into_iter()
        .map(|(label, side)| -> TrailView {
            Box::new(cambium::on_click(
                el("button", label).attr("class", "places-command"),
                move |_: &mut TrailState, _: PointerClick| {
                    TrailPaneAction::Place(Box::new(crate::action::Action::KeepSessionVersion(
                        side,
                    )))
                },
            ))
        })
        .collect();
    Box::new(
        el(
            "section",
            (
                el(
                    "div",
                    "Another device changed the same parts of this session. \
                     Until you choose, this device's changes stay here.",
                )
                .attr("class", "pane-prompt"),
                el("div", choices).attr("class", "places-actions"),
            ),
        )
        .attr("class", "pane places-pane")
        .attr("role", "status"),
    )
}

fn trail_pane_view(state: &TrailState) -> TrailView {
    if let Some(sheet) = state.sheet {
        return sheet_view(sheet);
    }
    if state.differs {
        return versions_view();
    }
    if let Some(places) = &state.places {
        return places_view(state,places);
    }
    let sections: Vec<ListSection> = state
        .sections
        .iter()
        .map(|(title, rows)| {
            ListSection::new(
                title.clone(),
                rows.iter()
                    .map(|r| match r.action {
                        RowAction::Muted | RowAction::Title => ListRow::muted(r.text.clone()),
                        RowAction::Navigate(_) => ListRow::plain(r.text.clone()),
                        RowAction::Recover(_) | RowAction::RecoverSession(_) => {
                            ListRow::action(r.text.clone())
                        },
                    })
                    .collect(),
            )
        })
        .collect();
    let parts=sections.into_iter().enumerate().map(|(si,section)|{
        let name=state.sections[si].0.as_str();
        let list = sectioned_list(
        &[section],
        move |state: &mut TrailState, _: usize, ri: usize| -> Option<TrailPaneAction> {
            let row = state.sections.get(si)?.1.get(ri)?;
            match &row.action {
                RowAction::Navigate(url) => Some(TrailPaneAction::Navigate(url.clone())),
                RowAction::Recover(id) => Some(TrailPaneAction::Recover(id.clone())),
                RowAction::RecoverSession(id) => Some(TrailPaneAction::RecoverSession(id.clone())),
                _ => None,
            }
        },
    );
        let aliases=match name{"This node"=>"history page","Removed sessions"=>"recover trash",_=>"recent visits"};
        (name,aliases,Box::new(list) as TrailView)
    }).collect();
    Box::new(
        el::<_, TrailState, TrailPaneAction>("div", state.deck.view("Memory",|s:&mut TrailState|&mut s.deck,parts))
            .attr("class", "pane")
            .attr("style", crate::panes::WHOLE_SLOT),
    )
}

pub struct TrailPane {
    dom: DomHandle,
    runner: TrailRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

impl TrailPane {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = TrailState {
            deck:Default::default(),
            differs: false,
            places: None,
            sheet: None,
            draft: cambium::TextInput::new(""),
            sections: Vec::new(),
        };
        let runner = TrailRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            trail_pane_view as fn(&TrailState) -> TrailView,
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
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) -> Vec<TrailPaneAction> {
        if self.runner.state().sheet.is_some() {
            use cambium::{Key, NamedKey};
            let submit = match event.key {
                Key::Named(NamedKey::Enter) => Some(true),
                Key::Named(NamedKey::Escape) => Some(false),
                _ => None,
            };
            if let Some(submit) = submit {
                return answer_sheet(self.runner.state(), submit)
                    .into_iter()
                    .collect();
            }
        }
        self.runner.dispatch_key(event)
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

    pub(crate) fn sync_places(&mut self, app: &App, pane: crate::panes::PaneId) {
        self.runner.update(|state| {
            state.deck.personal=app.personal.clone();
            state.differs = app.shared_difference.is_some();
            let sheet = app.sheet.filter(|sheet| sheet.pane == pane);
            if state.sheet != sheet {
                state.sheet = sheet;
                state.draft = cambium::TextInput::new("");
            }
            if state
                .places
                .as_ref()
                .is_none_or(|p| p.session != app.session_id)
            {
                state.places = Some(Places {
                    session: app.session_id,
                    joined: false,
                    status: Vec::new(),
                    filter: cambium::TextInput::new(""),
                });
            }
            if let Some(places) = &mut state.places {
                places.joined = app.place.binding().is_some();
                places.status = app.place_lines();
            }
        });
    }

    pub fn sync(&mut self, app: &App) {
        let sections = sectioned(trail_rows(app));
        self.runner.update(|state| {
            state.deck.personal=app.personal.clone();
            state.sections = sections;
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

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) -> Vec<TrailPaneAction> {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        let actions = match hit {
            Some(node) => self.runner.dispatch_click(node, PointerClick::at((x, y))),
            None => Vec::new(),
        };
        tracing::debug!(
            x,
            y,
            hit = ?hit.map(|n| n.raw()),
            actions = actions.len(),
            "trail pane click"
        );
        actions
    }

    #[cfg(test)]
    pub fn resolve(&self, sel: &taproot::Selector, rect: [f32; 4]) -> Option<(f32, f32)> {
        if !sel.matches_surface("trail") {
            return None;
        }
        let dom = self.dom.borrow();
        self.layout
            .first_selector_point(&dom, sel)
            .map(|(x, y)| (rect[0] + x, rect[1] + y))
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane_with_rows() -> TrailPane {
        let mut pane = TrailPane::new();
        pane.runner.update(|state| {
            state.sections = vec![
                (
                    "Recent".to_string(),
                    vec![
                        TrailRow {
                            text: "example.com/".into(),
                            action: RowAction::Navigate("https://example.com/".into()),
                        },
                        TrailRow {
                            text: "no more".into(),
                            action: RowAction::Muted,
                        },
                    ],
                ),
                (
                    "Removed".to_string(),
                    vec![TrailRow {
                        text: "Recover beta".into(),
                        action: RowAction::Recover("beta-id".into()),
                    }],
                ),
            ];
        });
        let _ = pane.scene(400, 600, 1.0);
        pane
    }

    #[test]
    fn clicking_a_row_bubbles_its_affordance() {
        let mut pane = pane_with_rows();
        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("example.com"),
                [0.0, 0.0, 400.0, 600.0],
            )
            .expect("the Recent row must be drawn");
        let actions = pane.click(x, y, 400, 600);
        assert!(
            matches!(&actions[..], [TrailPaneAction::Navigate(url)] if url == "https://example.com/"),
            "the Recent row must bubble its url"
        );
        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("Recover beta"),
                [0.0, 0.0, 400.0, 600.0],
            )
            .expect("the Recover row must be drawn");
        let actions = pane.click(x, y, 400, 600);
        assert!(
            matches!(&actions[..], [TrailPaneAction::Recover(id)] if id == "beta-id"),
            "the Recover row must bubble its node id"
        );
    }

    #[test]
    fn a_muted_row_is_inert() {
        let mut pane = pane_with_rows();
        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("no more"),
                [0.0, 0.0, 400.0, 600.0],
            )
            .expect("the muted row is drawn");
        assert!(
            pane.click(x, y, 400, 600).is_empty(),
            "a muted row click must bubble nothing"
        );
    }
}
