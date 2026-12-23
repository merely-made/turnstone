//! "How is this connected to…": the question the app holds, its route on the
//! Map, and the panel the chrome draws.

use crate::{
    action::{Action, Effect},
    app::App,
    focus_card::{self, Origin},
    panes::GraphId,
};
use cartography::canvas::RouteEmphasis;
use graphshell_host::connection_answer::{Connection, ConnectionCommand, ConnectionPanel};
use uuid::Uuid;

pub(crate) const ASK: &str = "How is this connected to…";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// Asks for the second page.
    Choose {
        graph: GraphId,
        from: Uuid,
    },
    Ask {
        graph: GraphId,
        from: Uuid,
        to: Uuid,
    },
    Card(ConnectionCommand),
}

#[derive(Default)]
pub struct State {
    held: Option<Connection<GraphId>>,
    /// Counts questions, so the chrome can tell a new one from a redraw.
    asked: u64,
}

impl App {
    pub(crate) fn connection_command(&mut self, command: Command) -> Vec<Effect> {
        match command {
            Command::Choose { graph, from } => {
                self.hold_connection(graph, Some(Connection::choose(graph, from)));
            },
            Command::Ask { graph, from, to } => {
                let asked = self
                    .graph_runtimes
                    .canvas(graph)
                    .map(|canvas| Connection::ask(canvas.graph(), graph, from, to));
                self.hold_connection(graph, asked);
            },
            Command::Card(command) => return self.connection_card_command(command),
        }
        vec![Effect::Redraw]
    }

    fn hold_connection(&mut self, graph: GraphId, held: Option<Connection<GraphId>>) {
        self.release_connection();
        if self.graph_runtimes.canvas(graph).is_none() {
            return;
        }
        let state = &mut self.reading.connection;
        state.held = held;
        state.asked += 1;
        self.light_connection();
    }

    fn release_connection(&mut self) {
        if let Some(held) = self.reading.connection.held.take()
            && let Some(canvas) = self.graph_runtimes.canvas_mut(held.graph())
        {
            canvas.set_route(None);
        }
    }

    fn connection_card_command(&mut self, command: ConnectionCommand) -> Vec<Effect> {
        let Some(graph) = self.reading.connection.held.as_ref().map(Connection::graph) else {
            return Vec::new();
        };
        match command {
            ConnectionCommand::Done => self.release_connection(),
            ConnectionCommand::Peek(member) => {
                return match self.focus_card_target(graph, member, Origin::Route) {
                    Some(target) => self.focus_card_command(focus_card::Command::Peek(target)),
                    None => vec![Effect::Redraw],
                };
            },
            ConnectionCommand::Fit => {
                if let Some(pane) = self.graph_pane_for_navigation(graph) {
                    self.reveal_pane(pane);
                    self.with_graph_pane(pane, |canvas| canvas.fit_route());
                }
            },
            command => {
                let state = &mut self.reading.connection;
                if let (Some(held), Some(canvas)) =
                    (&mut state.held, self.graph_runtimes.canvas(graph))
                {
                    held.command(canvas.graph(), command);
                    state.asked += u64::from(matches!(command, ConnectionCommand::Ask(_)));
                }
                self.light_connection();
            },
        }
        vec![Effect::Redraw]
    }

    fn light_connection(&mut self) {
        let Some(held) = &self.reading.connection.held else {
            return;
        };
        let members = held.members();
        let Some(canvas) = self.graph_runtimes.canvas_mut(held.graph()) else {
            return;
        };
        let lit = canvas.route().map(|route| route.members.as_slice());
        if lit.unwrap_or_default() != members {
            canvas.set_route((!members.is_empty()).then_some(RouteEmphasis { members }));
        }
    }

    /// Answers again after the graph moved, and lets go when it has closed.
    pub(crate) fn refresh_connection(&mut self) {
        let Some(held) = &mut self.reading.connection.held else {
            return;
        };
        let Some(canvas) = self.graph_runtimes.canvas(held.graph()) else {
            self.reading.connection.held = None;
            return;
        };
        held.refresh(canvas.graph());
        self.light_connection();
    }

    /// The open question, and a number that changes when a new one is asked.
    pub(crate) fn connection_panel(&self) -> Option<(u64, ConnectionPanel)> {
        let state = &self.reading.connection;
        let held = state.held.as_ref()?;
        let canvas = self.graph_runtimes.canvas(held.graph())?;
        let panel = held.panel(canvas.graph(), &canvas.route_members_off_map());
        Some((state.asked, panel))
    }

    /// What scenarios and tests read of the open question.
    pub(crate) fn connection_fields(&self) -> Vec<(&'static str, String)> {
        self.connection_panel().map_or_else(
            || vec![("connection-state", "closed".to_string())],
            |(_, panel)| panel.fields(),
        )
    }

    /// "Show how these connect", while exactly two pages are selected.
    pub(crate) fn connect_selected(&self) -> Option<Action> {
        let pane = self.graph_command_pane()?;
        let graph = self.graph_for_pane(pane)?;
        let &[from, to] = self.graph_views.selected_members(pane)? else {
            return None;
        };
        Some(Action::ShowConnection(Command::Ask { graph, from, to }))
    }
}

#[cfg(test)]
#[path = "connection_answer/tests.rs"]
pub(crate) mod tests;
