use super::*;

#[test]
fn launch_and_location_use_the_same_project() {
    let app = Application::stock().unwrap();
    assert!(app.activity_rail);
    assert_eq!(app.resolve(" ").unwrap(), Destination::Resume);
    assert_eq!(
        app.resolve(" mer3ly.net ").unwrap(),
        Destination::Address("https://mer3ly.net".into())
    );
    assert_eq!(
        app.resolve("a local search").unwrap(),
        Destination::Search("a local search".into())
    );
    assert_eq!(
        app.resolve("gemini://foo").unwrap(),
        Destination::Address("gemini://foo".into())
    );
}

#[test]
fn admission_reports_unavailable_tools_and_preserves_order() {
    let app = Application::load(STOCK, [kind::TRAIL, kind::GRAPH, kind::ARRANGE]).unwrap();
    assert_eq!(
        app.tools().collect::<Vec<_>>(),
        [kind::ARRANGE, kind::TRAIL]
    );
    assert_eq!(app.missing_tools().len(), 6);
    assert!(matches!(
        Application::load(STOCK, []),
        Err(Refusal::Missing(_))
    ));
    assert!(Application::load(&STOCK.replace("true", "sometimes"), [kind::GRAPH]).is_err());
}

fn reading_fork() -> String {
    STOCK
        .replace("id = \"turnstone\"", "id = \"reader\"")
        .replace("[entries.start]", "[entries.read]")
        .replace(
            "root = \"turnstone.graph\"",
            "root = \"turnstone.workbench\"",
        )
        .replace("    \"turnstone.workbench\",", "    \"turnstone.graph\",")
        .replace("activity_rail = \"true\"", "activity_rail = \"false\"")
}

#[test]
fn stock_and_fork_bind_distinct_entries_without_overwriting_one_another() {
    let stock = Application::stock().unwrap();
    let fork = Selection::host(&reading_fork())
        .unwrap()
        .prepare("read")
        .unwrap();
    assert_eq!(
        (fork.id(), fork.entry_name(), fork.root()),
        ("reader", "read", kind::WORKBENCH)
    );
    assert_eq!(fork.tools().next(), Some(kind::GRAPH));
    assert!(!fork.activity_rail);
    assert_eq!(stock.root(), kind::GRAPH);
    assert_eq!(stock.id(), "turnstone");
    assert!(stock.activity_rail);
    assert_eq!(fork.launch("mer3ly.net"), stock.launch("mer3ly.net"));
    assert_eq!(fork.clone().launch("other.net"), Err(Refusal::Finished));
    assert_eq!(
        fork.resolve("new.net"),
        Ok(Destination::Address("https://new.net".into()))
    );
}

#[test]
fn inspection_distinguishes_blocked_roots_from_absent_tools() {
    let selected = Selection::new(STOCK, [kind::WORKBENCH, kind::ARRANGE]).unwrap();
    let report = selected.inspect(DEFAULT_ENTRY);
    for phrase in [
        "Declared roles:",
        "Resolved roles:",
        "turnstone.graph: unavailable",
        "turnstone.arrange: available",
        "blocked: required operation unavailable: turnstone.graph",
    ] {
        assert!(report.contains(phrase), "{report}");
    }
    assert!(
        matches!(selected.prepare(DEFAULT_ENTRY), Err(Refusal::Missing(id)) if id == kind::GRAPH)
    );
    let unavailable_root = STOCK.replace(kind::GRAPH, "turnstone.uninstalled");
    let selected = Selection::host(&unavailable_root).unwrap();
    assert!(
        selected
            .inspect(DEFAULT_ENTRY)
            .contains("turnstone.uninstalled: unavailable")
    );
    assert!(selected.prepare(DEFAULT_ENTRY).is_err());
    let supported_tool_only = STOCK
        .replace("root = \"turnstone.graph\"", "root = \"turnstone.arrange\"")
        .replace("    \"turnstone.arrange\",", "    \"turnstone.graph\",");
    let selected = Selection::host(&supported_tool_only).unwrap();
    assert!(
        matches!(selected.prepare(DEFAULT_ENTRY), Err(Refusal::Incompatible(id)) if id == kind::ARRANGE)
    );
}

#[test]
fn an_optional_unsupported_renderer_is_not_a_capability() {
    let source = STOCK.replace(kind::INSPECTOR, kind::TILE);
    let selected = Selection::host(&source).unwrap();
    assert!(
        selected
            .inspect(DEFAULT_ENTRY)
            .contains("turnstone.tile: unavailable")
    );
    let project = selected.prepare(DEFAULT_ENTRY).unwrap();
    assert!(!project.available(kind::TILE));
    assert!(
        project
            .missing_tools()
            .contains(&Refusal::Missing(kind::TILE.into()))
    );
}

#[test]
fn simultaneous_invocations_cannot_complete_one_another() {
    let first = Application::stock().unwrap();
    let second = Application::stock().unwrap();
    let dispatch = |app: &Application| {
        let mut run = app.begin("mer3ly.net").unwrap();
        let ticket = run
            .dispatch(&app.activation.inventory)
            .unwrap()
            .unwrap()
            .ticket;
        (run, ticket)
    };
    let (mut run, ticket) = dispatch(&first);
    let (_, other_request) = dispatch(&first);
    let (_, other_project) = dispatch(&second);
    assert_ne!(ticket.invocation, other_request.invocation);
    assert_eq!(ticket.generation, other_request.generation);
    assert_ne!(ticket.generation, other_project.generation);
    for foreign in [other_request, other_project] {
        assert_eq!(
            run.complete(&first.activation.inventory, foreign, Outcome::Cancelled),
            Err(Refusal::UnexpectedCompletion)
        );
    }
    let mut revoked = first.activation.inventory.clone();
    revoked.remove(RESOLVE);
    assert_eq!(
        run.complete(&revoked, ticket, Outcome::Cancelled),
        Err(Refusal::Replaced(RESOLVE.into()))
    );
}
