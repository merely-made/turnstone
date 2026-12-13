// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::cell::RefCell;
use std::rc::Rc;

use chirograph::{ProjectionSession, RetainedKeeping, RetainedPagesLimits};
use genet_scripted_dom::ScriptedDom;
use graphshell_host::goal_surface::{
    RetainedPages, Start, door,
    fixture::{self, INDEX},
};
use layout_dom_api::{LayoutDom, NodeKind};

use super::*;
use crate::contributed_surface::SurfaceProviderRegistry;
use crate::panes::{
    FixedSourceKind, PaneMultiplicity, PaneRenderer, is_utility_drawer_kind, pane_definition,
};

fn links() -> (Links, mpsc::Receiver<()>) {
    let (requests, incoming) = mpsc::channel(1);
    let (_outgoing, updates) = watch::channel(Update::Opening);
    (Links::new(Ok(Connection { requests, updates })), incoming)
}

fn reply(pages: &RetainedPages, keeping: RetainedKeeping) -> Update {
    let wire = door::to_wire(
        pages,
        ProjectionSession("mere.graph".into()),
        RetainedPagesLimits::default().effective(),
        keeping,
    );
    Update::Read(Arc::new(kept::reply_from_wire(wire)))
}

fn text_nodes(links: Links) -> usize {
    fn count(dom: &ScriptedDom, node: genet_scripted_dom::NodeId) -> usize {
        usize::from(dom.kind(node) == NodeKind::Text)
            + dom
                .dom_children(node)
                .map(|child| count(dom, child))
                .sum::<usize>()
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let runner = GenetAppRunner::new(dom.clone(), view as fn(&Links) -> LinksView, links);
    let dom = dom.borrow();
    count(&dom, runner.root())
}

#[test]
fn kept_links_is_a_drawer_kind_with_no_palette_row_of_its_own() {
    assert!(is_utility_drawer_kind(KIND));
    let definition = pane_definition(KIND).unwrap();
    assert_eq!(definition.display_name, "Kept links");
    assert_eq!(definition.display_name, LABEL);
    assert_eq!(definition.renderer, PaneRenderer::Contributed);
    assert_eq!(definition.multiplicity, PaneMultiplicity::PerSpaceAndSource);
    assert!(
        definition.palette.is_none(),
        "summoned by Follow kept links, not by kind"
    );
    assert_eq!(
        definition.source_shape.fixed,
        &[FixedSourceKind::External(SOURCE_SCHEMA)]
    );
}

#[test]
fn both_providers_register_beside_each_other_and_a_wrong_source_is_refused() {
    let mut registry = SurfaceProviderRegistry::new();
    registry
        .register_provider(super::super::ResidentGraphProvider::new(
            Arc::new(|| {}),
            Arc::new(|_| {}),
            Arc::new(|_| {}),
            Arc::new(|_| {}),
            super::super::LinkedRoutes::default(),
        ))
        .unwrap();
    registry
        .register_provider(KeptLinksProvider::new(Arc::new(|| {})))
        .unwrap();
    let kind = PaneKindId::new(KIND);
    assert!(registry.contains_pane_kind(&kind));
    let wrong = crate::personae_surface::source();
    assert!(registry.admit(&kind, &wrong).is_err());
}

#[test]
fn a_domain_the_route_refuses_opens_an_unavailable_tab_that_says_why() {
    let provider = KeptLinksProvider::new(Arc::new(|| {}));
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let session = provider
        .admit(&super::super::source("two words"), dom)
        .ok()
        .expect("the tab opens");
    assert!(matches!(
        session.availability(),
        SurfaceAvailability::Unavailable(SurfaceUnavailableReason::Other(_))
    ));
}

#[test]
fn refreshing_asks_once_and_waits_for_the_reading() {
    let (mut links, mut incoming) = links();
    assert!(links.waiting, "the first reading is on its way");
    links.refresh();
    assert!(incoming.try_recv().is_err());
    links.update(Update::Read(Arc::new(kept::reply_of(
        RetainedKeeping::On,
        None,
    ))));
    assert!(!links.waiting);
    links.refresh();
    assert!(incoming.try_recv().is_ok());
    links.refresh();
    assert!(incoming.try_recv().is_err(), "one request at a time");
}

#[tokio::test]
async fn kept_pages_become_the_link_following_view_and_a_pause_takes_it_away() {
    let pages = fixture::pages().await;
    let (mut links, _incoming) = links();
    links.update(reply(&pages, RetainedKeeping::On));
    let surface = links.surface.as_ref().expect("the pages are shown");
    assert_eq!(surface.pages().sources().len(), pages.sources().len());
    let shown = text_nodes(links);
    let (empty, _incoming) = self::links();
    assert!(shown > text_nodes(empty), "the traversal view is drawn");

    let (mut links, _incoming) = self::links();
    links.update(reply(&pages, RetainedKeeping::On));
    links.update(reply(
        &pages,
        RetainedKeeping::Paused {
            reason: "custody locked".into(),
        },
    ));
    assert!(links.surface.is_none());
    assert!(
        links.status().contains("custody locked"),
        "{}",
        links.status()
    );
}

#[tokio::test]
async fn a_new_reading_of_the_same_pages_keeps_the_chosen_start() {
    let pages = fixture::pages().await;
    let (mut links, _incoming) = links();
    links.update(reply(&pages, RetainedKeeping::On));
    let surface = links.surface.as_mut().unwrap();
    let index = surface
        .pages()
        .sources()
        .iter()
        .position(|(_, page)| page.url == INDEX)
        .expect("index page");
    surface.start = Start::Source(index);
    links.update(reply(&pages, RetainedKeeping::On));
    assert!(matches!(
        links.surface.as_ref().unwrap().start,
        Start::Source(chosen) if chosen == index
    ));
}

#[test]
fn a_failed_connection_shows_its_reason_and_stops_asking() {
    let (mut links, mut incoming) = links();
    links.update(Update::Failed("Djinn is unavailable.".into()));
    assert_eq!(links.status(), "Djinn is unavailable.");
    links.refresh();
    assert!(incoming.try_recv().is_err());
}
