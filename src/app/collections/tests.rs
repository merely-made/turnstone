use super::*;
use crate::action::Update;

struct Shelf {
    app: App,
    map: PaneId,
    pages: Vec<Uuid>,
}

impl Shelf {
    fn new(pages: usize) -> Self {
        let mut app = App::test_stub();
        let open = |app: &mut App, at: usize| {
            app.update(Action::OpenAddress(format!("https://{at}.test/")));
            app.graph_runtimes.focused_member().unwrap()
        };
        let pages = (0..pages).map(|at| open(&mut app, at)).collect();
        let map = app.default_graph_pane();
        app.focus = FocusTarget::Graph(map);
        Self { app, map, pages }
    }

    fn select(&mut self, pages: &[usize]) {
        let pages: Vec<Uuid> = pages.iter().map(|at| self.pages[*at]).collect();
        let select = |canvas: &mut Canvas| canvas.set_selected_members(&pages);
        self.app.with_graph_pane(self.map, select).unwrap();
        self.app.focus = FocusTarget::Graph(self.map);
    }

    fn command(&mut self, label: &str) -> Vec<Effect> {
        let offered = self.app.available_actions().into_iter();
        let mut offered = offered.filter(|(held, _)| held == label);
        let (_, action) = offered
            .next()
            .unwrap_or_else(|| panic!("{label} is offered"));
        assert!(offered.next().is_none(), "{label} is offered once");
        self.app.update(action)
    }

    fn offers(&self, label: &str) -> bool {
        let offered = self.app.available_actions();
        offered.iter().any(|(held, _)| held == label)
    }

    fn rows(&self) -> Vec<&str> {
        let rows = self.app.omnibar.suggestions.iter();
        rows.filter_map(|row| match row {
            Suggestion::Act { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect()
    }

    fn caption(&self) -> &str {
        match &self.app.omnibar.suggestions[0] {
            Suggestion::Prompt(text) => text,
            row => panic!("a caption comes first, not {row:?}"),
        }
    }

    fn write(&mut self, text: &str) {
        self.app.update(Action::OmnibarInsert(text.into()));
    }

    fn make(&mut self, name: &str, pages: &[usize]) -> Uuid {
        let pages = pages.iter().map(|at| self.pages[*at]).collect();
        let name = name.to_owned();
        let before = self.listed().len();
        let command = Command::Create { name, pages };
        self.app.update(Action::Collection(command));
        let listed = self.listed();
        assert_eq!(listed.len(), before + 1);
        let held: Vec<Uuid> = listed.iter().map(|held| held.id).collect();
        let graph = self.app.graph_runtimes.graph();
        let newest = graph.nodes().map(|(_, node)| node.id);
        newest.filter(|id| held.contains(id)).last().unwrap()
    }

    fn listed(&self) -> Vec<Collection> {
        let runtime = self
            .app
            .graph_runtimes
            .get(self.app.graph_runtimes.active_graph());
        let runtime = runtime.unwrap();
        runtime
            .subgraphs
            .collections(runtime.canvas.graph())
            .to_vec()
    }

    fn names(&self) -> Vec<(String, usize)> {
        let listed = self.listed().into_iter();
        listed.map(|held| (held.name, held.members)).collect()
    }

    fn last_event(&self) -> String {
        self.app.events.last().unwrap().describe()
    }
}

fn named(name: &str, pages: usize) -> (String, usize) {
    (name.to_owned(), pages)
}

#[test]
fn the_selected_pages_go_into_a_new_collection_by_keyboard() {
    let mut shelf = Shelf::new(3);
    shelf.select(&[0, 2]);
    assert!(!shelf.offers(REMOVE), "there is no collection yet");
    shelf.command(ADD);
    assert!(shelf.app.omnibar.open);
    assert_eq!(shelf.app.focus, FocusTarget::Chrome);
    assert_eq!(shelf.caption(), "Add 2 pages to a collection");
    assert!(shelf.rows().is_empty());
    let effects = shelf.app.update(Action::OmnibarCommit);
    assert_eq!(effects, [Effect::Redraw], "Enter waits for a name");
    assert!(shelf.app.omnibar.open);

    shelf.write("  To  read");
    assert_eq!(shelf.rows(), ["New collection “To read” with 2 pages"]);
    let effects = shelf.app.update(Action::OmnibarCommit);
    assert!(effects.contains(&Effect::SaveSession));
    assert!(!shelf.app.omnibar.open);
    assert_eq!(shelf.app.focus, FocusTarget::Graph(shelf.map));
    assert_eq!(shelf.names(), [named("To read", 2)]);
    assert!(
        shelf
            .app
            .events
            .iter()
            .any(|event| { event.describe() == "collection-created 2 To read" })
    );
    let selected = shelf.app.graph_views.selected_members(shelf.map).unwrap();
    assert_eq!(
        selected,
        [shelf.pages[0], shelf.pages[2]],
        "the selection stays"
    );
}

#[test]
fn a_page_is_added_to_a_listed_collection_and_taken_out_again() {
    let mut shelf = Shelf::new(3);
    let reading = shelf.make("To read", &[0]);
    shelf.make("Harbours", &[0, 1]);
    shelf.select(&[1]);
    shelf.command(ADD);
    assert_eq!(shelf.caption(), "Add “1.test/” to a collection");
    assert_eq!(
        shelf.rows(),
        ["Add to “To read” · 1 page"],
        "Harbours holds it"
    );
    shelf.write("read");
    assert_eq!(
        shelf.rows(),
        [
            "Add to “To read” · 1 page",
            "New collection “read” with “1.test/”"
        ]
    );
    shelf.app.update(Action::OmnibarCommitRow(1));
    assert_eq!(shelf.names(), [named("Harbours", 2), named("To read", 2)]);

    shelf.command(REMOVE);
    assert_eq!(
        shelf.rows(),
        ["Remove from “Harbours”", "Remove from “To read”"]
    );
    shelf.write("to read");
    shelf.app.update(Action::OmnibarCommit);
    assert_eq!(shelf.names(), [named("Harbours", 2), named("To read", 1)]);
    let graph = shelf.app.graph_runtimes.graph();
    assert!(
        graph.get_node_by_id(shelf.pages[1]).is_some(),
        "the page stays on the map"
    );

    let again = Command::Remove {
        collection: reading,
        pages: vec![shelf.pages[1]],
    };
    let effects = shelf.app.update(Action::Collection(again));
    assert_eq!(effects, [Effect::Redraw]);
    assert_eq!(
        shelf.last_event(),
        "interaction-missed collection nothing removed"
    );
}

#[test]
fn a_map_is_named_after_a_page_and_not_after_a_collection() {
    let mut shelf = Shelf::new(1);
    shelf.make("To read", &[0]);
    let name = shelf.app.derive_session_name();
    assert_eq!(name.as_deref(), Some("0.test/"));
}

#[test]
fn a_name_already_there_is_not_offered_again() {
    let mut shelf = Shelf::new(2);
    shelf.make("To read", &[0]);
    shelf.select(&[1]);
    shelf.command(ADD);
    shelf.write("to read");
    assert_eq!(shelf.rows(), ["Add to “To read” · 1 page"]);
    shelf.app.update(Action::OmnibarClose);
    assert_eq!(shelf.app.focus, FocusTarget::Graph(shelf.map));
    assert_eq!(shelf.names(), [named("To read", 1)]);
}

#[test]
fn an_empty_collection_is_named_renamed_and_opened_up() {
    let mut shelf = Shelf::new(3);
    shelf.command(NEW);
    assert_eq!(shelf.caption(), "Name the new collection");
    shelf.write("Harbours");
    assert_eq!(shelf.rows(), ["New collection “Harbours”"]);
    shelf.app.update(Action::OmnibarCommit);
    let harbours = shelf.listed()[0].id;
    let selected = shelf.app.graph_views.selected_members(shelf.map).unwrap();
    assert_eq!(selected, [harbours], "a new empty collection can be seen");
    assert!(!shelf.offers("Select the pages in “Harbours”"));

    shelf.command(RENAME);
    assert_eq!(shelf.app.omnibar.text(), "Harbours");
    assert!(shelf.rows().is_empty(), "the same name is no new one");
    shelf.write("Ports");
    assert_eq!(
        shelf.rows(),
        ["Rename to “Ports”"],
        "typing replaces the name"
    );
    shelf.app.update(Action::OmnibarCommit);
    assert_eq!(shelf.names(), [named("Ports", 0)]);

    let pages = vec![shelf.pages[0], shelf.pages[2]];
    let command = Command::Add {
        collection: harbours,
        pages: pages.clone(),
    };
    shelf.app.update(Action::Collection(command));
    shelf.command("Select the pages in “Ports”");
    let mut selected = shelf
        .app
        .graph_views
        .selected_members(shelf.map)
        .unwrap()
        .to_vec();
    selected.sort_unstable();
    let mut pages = pages;
    pages.sort_unstable();
    assert_eq!(selected, pages);
}

#[test]
fn a_collection_keeps_its_class_and_its_own_page() {
    let mut shelf = Shelf::new(1);
    let reading = shelf.make("To read", &[0]);
    let graph = shelf.app.graph_runtimes.active_graph();
    let canvas = shelf.app.graph_runtimes.canvas_mut(graph).unwrap();
    crate::content_classes::reconcile(canvas).unwrap();
    let class = periplus::FacetId::new(periplus::CLASS_FACET);
    let held = |page| canvas.facets().get(&page, &class).cloned();
    assert_eq!(held(reading), Some(collections::COLLECTION_CLASS.into()));
    assert_eq!(
        held(shelf.pages[0]),
        Some(crate::content_classes::WEB_PAGE_CLASS.into())
    );
    let address = format!("{}{reading}", collections::ADDRESS_PREFIX);
    let view = shelf.app.node_view(reading, &address).unwrap();
    assert_eq!(view.title.as_deref(), Some("To read"));
}

#[test]
fn a_deleted_collection_comes_back_with_the_pages_still_on_the_map() {
    let mut shelf = Shelf::new(3);
    let reading = shelf.make("To read", &[0, 1, 2]);
    let all = shelf.make("Everything", &[0]);
    let command = Command::Add {
        collection: all,
        pages: vec![reading],
    };
    shelf.app.update(Action::Collection(command));
    let delete = |shelf: &mut Shelf, page| {
        shelf.app.graph_pane_select_member(shelf.map, page);
        let effects = shelf.app.update(Action::DeleteFocusedNode);
        effects.into_iter().find_map(|effect| match effect {
            Effect::RecordDeleted { record } => Some(record),
            _ => None,
        })
    };
    let records = [reading, shelf.pages[1]].map(|page| delete(&mut shelf, page).unwrap());
    assert_eq!(shelf.names(), [named("Everything", 1)]);

    let records = records.to_vec();
    shelf.app.apply_update(Update::BinListed { records });
    shelf.app.update(Action::RecoverDeletedNode(reading));
    assert_eq!(shelf.names(), [named("Everything", 2), named("To read", 2)]);
    let facets = shelf
        .app
        .graph_runtimes
        .facets()
        .facets_of(&reading)
        .unwrap();
    assert!(facets.iter().all(|(facet, _)| facet.as_str() != KEPT_LINKS));
    shelf.app.update(Action::RecoverDeletedNode(shelf.pages[1]));
    assert_eq!(
        shelf.names(),
        [named("Everything", 2), named("To read", 2)],
        "a page deleted after its collection had no collection to return to"
    );
}
