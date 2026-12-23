use super::*;
use kernel::graph::apply::{add_node, assert_relation};
use kernel::graph::{NavigationTrigger, RelationClaim};
use mere::profile::core::ids;

pub(crate) struct Asked {
    pub app: App,
    pub graph: GraphId,
    pub pages: [Uuid; 4],
}

/// Field notes reaches Tide tables by way of Drift survey, by way of Harbour
/// log, and by a visit.
pub(crate) fn joined_pages() -> Asked {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://field-notes.test/".into()));
    let pane = app.default_graph_pane();
    let from = app.graph_pane_focused_member(pane).unwrap();
    let mut pages = [from; 4];
    for (at, name) in ["drift-survey", "harbour-log", "tide-tables"]
        .iter()
        .enumerate()
    {
        pages[at + 1] = Uuid::from_u128(at as u128 + 1);
        relate(&mut app, |graph| {
            let url = format!("https://{name}.test/");
            add_node(graph, Some(pages[at + 1]), url, Default::default());
        });
    }
    for (from, to) in [(0, 1), (1, 3), (0, 2), (2, 3)] {
        link(&mut app, pages[from], pages[to]);
    }
    relate(&mut app, |graph| {
        let [from, to] = [pages[0], pages[3]].map(|page| graph.get_node_key_by_id(page).unwrap());
        kernel::graph::apply::apply_graph_delta(
            graph,
            kernel::graph::apply::GraphDelta::AppendTraversal {
                from,
                to,
                trigger: NavigationTrigger::LinkClick,
                timestamp_ms: Some(1),
            },
        );
    });
    let graph = app.graph_for_pane(pane).unwrap();
    app.graph_pane_select_member(pane, pages[0]);
    Asked { app, graph, pages }
}

fn relate(app: &mut App, edit: impl FnOnce(&mut kernel::graph::Graph)) {
    app.with_graph_pane(app.default_graph_pane(), |canvas| {
        canvas.ingest_graph(|graph| {
            edit(graph);
            true
        })
    });
}

fn link(app: &mut App, from: Uuid, to: Uuid) {
    relate(app, |graph| {
        let [from, to] = [from, to].map(|page| graph.get_node_key_by_id(page).unwrap());
        assert_relation(graph, from, to, RelationClaim::of(ids::REL_CITES)).unwrap();
    });
}

impl Asked {
    pub fn ask(&mut self) {
        let command = Command::Ask {
            graph: self.graph,
            from: self.pages[0],
            to: self.pages[3],
        };
        self.app.update(Action::ShowConnection(command));
    }

    pub fn press(&mut self, command: ConnectionCommand) {
        let command = Command::Card(command);
        self.app.update(Action::ShowConnection(command));
    }

    fn field(&self, name: &str) -> String {
        let fields = self.app.connection_fields();
        let found = fields.into_iter().find(|(held, _)| *held == name);
        found.map(|(_, value)| value).unwrap_or_default()
    }

    fn lit(&self) -> Vec<Uuid> {
        let canvas = self.app.graph_runtimes.canvas(self.graph).unwrap();
        canvas
            .route()
            .map(|route| route.members.clone())
            .unwrap_or_default()
    }
}

#[test]
fn an_answer_lights_its_route_and_leaves_the_page_and_selection_alone() {
    let mut asked = joined_pages();
    let pane = asked.app.default_graph_pane();
    let [from, drift, harbour, to] = asked.pages;
    let focus = asked.app.focus;
    asked.press(ConnectionCommand::Done);
    let choose = Command::Choose {
        graph: asked.graph,
        from,
    };
    asked.app.update(Action::ShowConnection(choose));
    assert_eq!(asked.field("connection-state"), "choosing");
    assert!(asked.lit().is_empty());
    asked.press(ConnectionCommand::Ask(to));
    assert_eq!(asked.lit(), [from, drift, to]);
    asked.press(ConnectionCommand::Choose(1));
    assert_eq!(asked.lit(), [from, harbour, to]);
    asked.press(ConnectionCommand::Peek(harbour));
    let peek = asked.app.reading.cards.peek.clone().unwrap();
    assert_eq!((peek.member, peek.origin), (Some(harbour), Origin::Route));
    assert_eq!(asked.lit(), [from, harbour, to], "a peek keeps the route");
    asked.press(ConnectionCommand::Done);
    assert_eq!(asked.field("connection-state"), "closed");
    assert!(asked.lit().is_empty());
    assert_eq!(asked.app.focus, focus);
    assert_eq!(asked.app.graph_pane_focused_member(pane), Some(from));
}

#[test]
fn an_edit_updates_the_open_answer_and_a_removed_page_withdraws_it() {
    let mut asked = joined_pages();
    let [from, drift, harbour, to] = asked.pages;
    asked.ask();
    asked.press(ConnectionCommand::Choose(1));
    relate(&mut asked.app, |graph| {
        let key = graph.get_node_key_by_id(drift).unwrap();
        let removed = kernel::graph::apply::GraphDelta::RemoveNode { key };
        kernel::graph::apply::apply_graph_delta(graph, removed);
    });
    asked.app.update(Action::FocusMap);
    assert_eq!(asked.lit(), [from, harbour, to]);
    assert!(!asked.field("connection-routes").contains("drift"));
    relate(&mut asked.app, |graph| {
        let key = graph.get_node_key_by_id(to).unwrap();
        let removed = kernel::graph::apply::GraphDelta::RemoveNode { key };
        kernel::graph::apply::apply_graph_delta(graph, removed);
    });
    asked.app.update(Action::FocusMap);
    assert!(asked.lit().is_empty());
    assert!(
        asked
            .field("connection-status")
            .ends_with("is no longer here.")
    );
}

#[test]
fn visits_off_drops_the_routes_that_need_one() {
    let mut asked = joined_pages();
    asked.ask();
    assert!(asked.field("connection-routes").ends_with("Directly"));
    asked.press(ConnectionCommand::Visits(false));
    assert!(!asked.field("connection-routes").contains("Directly"));
}

#[test]
fn two_selected_pages_offer_the_question_in_the_order_they_were_picked() {
    let mut asked = joined_pages();
    let pane = asked.app.default_graph_pane();
    let offered = |app: &App| {
        let rows = app.available_actions();
        rows.into_iter()
            .find(|(label, _)| label == "Show how these connect")
    };
    assert!(offered(&asked.app).is_none());
    let [first, .., last] = asked.pages;
    asked.app.with_graph_pane(pane, |canvas| {
        canvas.select_member(last);
        canvas.toggle_select_member(first);
    });
    let (_, action) = offered(&asked.app).expect("two pages are selected");
    assert_eq!(
        action,
        Action::ShowConnection(Command::Ask {
            graph: asked.graph,
            from: last,
            to: first,
        })
    );
    asked.app.with_graph_pane(pane, |canvas| {
        canvas.toggle_select_member(asked.pages[1]);
    });
    assert!(offered(&asked.app).is_none(), "three pages ask nothing");
}
