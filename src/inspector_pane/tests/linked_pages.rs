use super::*;
use crate::focus_card::Command;
use kernel::graph::apply::{add_node, assert_relation};
use mere::profile::core::ids;

fn linked_app(count: u128) -> (App, uuid::Uuid) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://hub.test/".to_string()));
    let hub = app.graph_runtimes.focused_member().unwrap();
    app.with_graph_pane(app.default_graph_pane(), |canvas| {
        canvas.ingest_graph(|graph| {
            let (hub, _) = graph.get_node_by_id(hub).unwrap();
            for n in 0..count {
                let url = format!("https://page-{n}.test/");
                let page = add_node(
                    graph,
                    Some(uuid::Uuid::from_u128(n + 1)),
                    url,
                    Default::default(),
                );
                let (from, to) = if n == 0 { (page, hub) } else { (hub, page) };
                assert_relation(
                    graph,
                    from,
                    to,
                    kernel::graph::RelationClaim::of(ids::REL_CITES),
                )
                .unwrap();
            }
            true
        })
    });
    (app, hub)
}

fn synced(app: &App) -> InspectorPane {
    let mut pane = InspectorPane::new();
    pane.sync(app, app.default_graph_pane(), 420.0, 1600.0, None, None, "");
    let _ = pane.scene(420, 1600, 1.0);
    pane
}

fn button_at(pane: &InspectorPane, text: &str) -> Option<(f32, f32)> {
    pane.selector_point(
        &taproot::Selector::role("button")
            .containing(text)
            .on_surface("inspector"),
    )
    .unwrap()
}

#[test]
fn each_linked_page_is_named_with_its_direction_and_opens_a_peek() {
    let (mut app, _) = linked_app(2);
    let mut pane = synced(&app);
    let (x, y) = button_at(&pane, "Cited by").expect("the citing page is listed");
    let intents = pane.click(x, y, 420, 1600);
    let [InspectorIntent::PeekLinkedPage(target)] = &intents[..] else {
        panic!("{intents:?}");
    };
    assert_eq!(target.member, Some(uuid::Uuid::from_u128(1)));
    app.update(Action::FocusCard(Command::Peek(target.clone())));
    let peeks = app.focus_card_views();
    assert_eq!(
        peeks.iter().map(|card| &card.target).collect::<Vec<_>>(),
        [target]
    );
    let (x, y) = button_at(&pane, "Cites").expect("the cited page is listed");
    assert!(matches!(
        &pane.click(x, y, 420, 1600)[..],
        [InspectorIntent::PeekLinkedPage(target)]
            if target.member == Some(uuid::Uuid::from_u128(2))
    ));
}

#[test]
fn long_lists_page_and_a_page_without_links_says_so() {
    let (app, _) = linked_app(9);
    let mut pane = synced(&app);
    assert!(button_at(&pane, "page-8.test").is_none());
    let (x, y) = button_at(&pane, "More relationships").unwrap();
    assert!(pane.click(x, y, 420, 1600).is_empty());
    let _ = pane.scene(420, 1600, 1.0);
    assert!(button_at(&pane, "page-8.test").is_some());
    assert!(button_at(&pane, "Cited by").is_none());

    let (app, _) = linked_app(0);
    let pane = synced(&app);
    let dom = pane.dom.borrow();
    let section = dom.all_with_class(dom.document(), "inspector-linked-pages");
    assert_eq!(section.len(), 1);
}
