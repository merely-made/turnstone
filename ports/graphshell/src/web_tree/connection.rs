//! "How is this connected to…" in the Companion. The question, the sentences
//! and the card are Graphshell's; this holds one and lights its route.
use super::*;
use cambium::{RadioGroup, ShellControl, shell_control};
use cartography::canvas::RouteEmphasis;
use graphshell_host::connection_answer::{
    Connection, ConnectionCommand, ConnectionPanel, connection_panel,
};
use uuid::Uuid;

pub(super) const SHOW_SELECTED: &str = "connection:selected";
const ASK: &str = "How is this connected to…";
const NARROW: f32 = 300.0;

#[derive(Default)]
pub(super) struct State {
    held: Option<Connection<Uuid>>,
    radio: RadioGroup,
    /// The next build is the first to show this question.
    fresh: bool,
}

fn hold(page: &mut TreePage, asked: Connection<Uuid>) {
    page.instrument.navigation.open = false;
    page.instrument.panes_open = false;
    page.instrument.connection.held = Some(asked);
    page.instrument.connection.fresh = true;
    settle(page);
}

/// Follows the held answer: the lit route, the chosen row and the focus.
fn settle(page: &mut TreePage) {
    let state = &mut page.instrument.connection;
    let mut members = Vec::new();
    state.radio.focus_request = None;
    state.radio.label = "Routes".into();
    if let Some(held) = &state.held {
        members = held.members();
        if let Connection::Answered(answer) = held {
            state.radio.selected = answer.chosen();
            state.radio.focus_request =
                (state.fresh && !members.is_empty()).then_some(state.radio.selected);
        }
    }
    let route = (!members.is_empty()).then_some(RouteEmphasis { members });
    page.shared.canvas.borrow_mut().set_route(route);
    page.shared.dirty.set(true);
}

pub(super) fn dismiss(page: &mut TreePage) -> bool {
    let had = page.instrument.connection.held.take().is_some();
    if had {
        settle(page);
    }
    had
}

/// Puts the focus back on the open answer, after a peek from it closes.
pub(super) fn take_focus(page: &mut TreePage) {
    page.instrument.connection.fresh = true;
    settle(page);
}

pub(super) fn on_route(page: &TreePage, member: Uuid) -> bool {
    let held = page.instrument.connection.held.as_ref();
    held.is_some_and(|held| held.members().contains(&member))
}

pub(super) fn control(page: &TreePage) -> Child {
    let source = super::source_binding::active(page);
    shell_control(
        ASK,
        ASK,
        ShellControl {
            disabled: source.is_none(),
            ..Default::default()
        },
        move |page: &mut TreePage, _| {
            if let Some((graph, from)) = source {
                hold(page, Connection::choose(graph, from));
            }
        },
    )
}

pub(super) fn selected_command() -> cambium::Command {
    cambium::Command::new(
        SHOW_SELECTED,
        "Show how these connect",
        "node",
        cambium::EffectClass::Curation,
    )
}

fn selected(page: &TreePage) -> Option<(Uuid, [Uuid; 2])> {
    let graph = super::scope_navigation::owner(page)?;
    let members = page.shared.canvas.borrow().selected_members();
    Some((graph, members.try_into().ok()?))
}

pub(super) fn has_pair(page: &TreePage) -> bool {
    super::instrument::enabled(page) && selected(page).is_some()
}

pub(super) fn show_selected(page: &mut TreePage) {
    let Some((graph, [from, to])) = selected(page) else {
        return;
    };
    let asked = Connection::ask(page.shared.canvas.borrow().graph(), graph, from, to);
    hold(page, asked);
}

fn command(page: &mut TreePage, command: ConnectionCommand) {
    let fresh = matches!(command, ConnectionCommand::Ask(_));
    page.instrument.connection.fresh = fresh;
    match command {
        ConnectionCommand::Done => {
            dismiss(page);
        },
        ConnectionCommand::Peek(member) => {
            settle(page);
            super::focus_card::on_route(page, member);
        },
        ConnectionCommand::Fit => {
            page.shared.canvas.borrow_mut().fit_route();
            page.shared.dirty.set(true);
        },
        command => {
            if let Some(held) = &mut page.instrument.connection.held {
                held.command(page.shared.canvas.borrow().graph(), command);
            }
            settle(page);
        },
    }
}

/// The graph moved, or another one was opened, since the answer was found.
pub(super) fn is_stale(page: &TreePage) -> bool {
    let Some(held) = &page.instrument.connection.held else {
        return false;
    };
    super::scope_navigation::owner(page) != Some(held.graph())
        || matches!(held, Connection::Answered(answer)
            if !answer.routes().is_current(page.shared.canvas.borrow().graph()))
}

pub(super) fn refresh(page: &mut TreePage) {
    let owner = super::scope_navigation::owner(page);
    let state = &mut page.instrument.connection;
    state.fresh = false;
    if state.held.as_ref().map(Connection::graph) != owner {
        state.held = None;
    }
    if let Some(held) = &mut state.held {
        held.refresh(page.shared.canvas.borrow().graph());
    }
    settle(page);
}

fn panel(page: &TreePage) -> Option<ConnectionPanel> {
    let held = page.instrument.connection.held.as_ref()?;
    let canvas = page.shared.canvas.borrow();
    Some(held.panel(canvas.graph(), &canvas.route_members_off_map()))
}

pub(super) fn view(page: &TreePage, width: f32) -> Option<Child> {
    let panel = panel(page)?;
    let routes = matches!(&panel, ConnectionPanel::Answered(card) if !card.routes.is_empty());
    Some(connection_panel(
        &panel,
        width < NARROW,
        page.instrument.connection.fresh && !routes,
        |page: &mut TreePage| &mut page.instrument.connection.radio,
        command,
    ))
}

pub(super) fn fields(page: &TreePage, snapshot: ProbeSnapshot) -> ProbeSnapshot {
    let fields = panel(page).map_or_else(
        || vec![("connection-state", "closed".to_string())],
        |panel| panel.fields(),
    );
    fields
        .into_iter()
        .fold(snapshot, |snapshot, (name, value)| {
            snapshot.with_field(name, value)
        })
}
