// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use cambium::{DomHandle, ResolvedSurfaceEvent, SurfaceEffect, SurfaceSearchRow, SurfaceViewport};
use genet_scripted_dom::{NodeId, ScriptedDom};
use mere_surface_api::{SurfaceAvailability, SurfaceDescriptor};

use super::*;
use crate::action::Action;
use crate::contributed_surface::SurfaceProvider;
use crate::contributed_surface::tests::{provider, source};
use crate::panes::{PaneContent, PaneKindId, kind};

/// A real retained session that also offers a search: one row, `kept-1`.
struct Searchable {
    inner: Box<dyn RetainedSurfaceSession>,
    revision: String,
    asked: Log,
    picked: Log,
}

impl RetainedSurfaceSession for Searchable {
    fn descriptor(&self) -> &SurfaceDescriptor {
        self.inner.descriptor()
    }
    fn availability(&self) -> SurfaceAvailability {
        self.inner.availability()
    }
    fn dom(&self) -> DomHandle {
        self.inner.dom()
    }
    fn root(&self) -> NodeId {
        self.inner.root()
    }
    fn focus(&self) -> Option<NodeId> {
        self.inner.focus()
    }
    fn set_focus(&mut self, node: Option<NodeId>) -> Vec<SurfaceEffect> {
        self.inner.set_focus(node)
    }
    fn focus_traverse(&mut self, forward: bool) -> Vec<SurfaceEffect> {
        self.inner.focus_traverse(forward)
    }
    fn focusables(&self) -> Vec<NodeId> {
        self.inner.focusables()
    }
    fn pointer_capture(&self) -> Option<NodeId> {
        self.inner.pointer_capture()
    }
    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.inner.pointer_target(hit)
    }
    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.inner.hover_target(hit)
    }
    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.inner.wheel_target(hit)
    }
    fn sync_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect> {
        self.inner.sync_viewport(viewport)
    }
    fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> Vec<SurfaceEffect> {
        self.inner.dispatch(event)
    }
    fn published_search(&self) -> Option<SurfaceSearch> {
        Some(offer(&self.revision))
    }
    fn search(&mut self, query: SurfaceSearchQuery) -> Result<SurfaceSearchRows, String> {
        offer(&self.revision).admit(&query)?;
        self.asked.lock().unwrap().push(query.text.clone());
        Ok(SurfaceSearchRows {
            revision: format!("{}|{}", self.revision, query.text),
            rows: vec![SurfaceSearchRow {
                id: "kept-1".into(),
                title: "Old notes".into(),
                detail: None,
            }],
            summary: "1 match".into(),
        })
    }
    fn activate_search_row(&mut self, activation: SurfaceSearchActivation) -> Result<(), String> {
        self.picked.lock().unwrap().push(activation.id);
        Ok(())
    }
}

fn offer(revision: &str) -> SurfaceSearch {
    SurfaceSearch {
        revision: revision.into(),
        label: "Kept pages".into(),
        prompt: "Search kept pages".into(),
    }
}

type Log = Arc<Mutex<Vec<String>>>;

fn searchable(revision: &str) -> (Searchable, Log, Log) {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let Ok(inner) = provider("turnstone.test.s", "turnstone.test.s.v1", "surface.s")
        .admit(&source("turnstone.test.s.v1"), dom)
    else {
        panic!("a fake session");
    };
    let (asked, picked) = (Arc::default(), Arc::default());
    let session = Searchable {
        inner,
        revision: revision.into(),
        asked: Arc::clone(&asked),
        picked: Arc::clone(&picked),
    };
    (session, asked, picked)
}

/// An app with a resident graph pane that is focused and has a record, and an
/// Arrange pane beside it.
fn app_with_resident() -> (App, PaneId, PaneId) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://resident/notes".into()));
    let resident = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            (content.kind_id().as_str() == crate::resident_graph::PANE_KIND).then_some(id)
        })
        .expect("resident graph pane");
    app.update(Action::SummonPane(PaneKindId::new(kind::ARRANGE)));
    let arrange = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            matches!(content, PaneContent::Registered(k) if k.as_str() == kind::ARRANGE)
                .then_some(id)
        })
        .expect("Arrange pane");
    app.active_pane = Some(resident);
    let record = crate::resident_graph::surface_record(
        crate::resident_graph::LABEL,
        "Resident graph: notes",
        &mere_view::ViewStatus::Ready,
        None,
        None,
    );
    assert!(app.publish_surface_record(resident, Some(record)));
    (app, resident, arrange)
}

#[test]
fn the_offer_is_the_search_of_the_active_pane_or_the_pane_it_follows() {
    let (mut app, resident, arrange) = app_with_resident();
    assert_eq!(app.search_offer(), None, "nothing published");
    assert!(app.publish_surface_search(resident, Some(offer("r1"))));
    assert!(!app.publish_surface_search(resident, Some(offer("r1"))));
    let own = app.search_offer().unwrap();
    assert_eq!((own.requester, own.source), (resident, resident));
    assert_eq!(own.search, offer("r1"));
    // Arrange follows the last focused publisher, which is the resident.
    app.active_pane = Some(arrange);
    let followed = app.search_offer().unwrap();
    assert_eq!((followed.requester, followed.source), (arrange, resident));
    assert_eq!(followed.search, offer("r1"));
    app.active_pane = None;
    assert_eq!(app.search_offer(), None);
    app.active_pane = Some(arrange);
    assert!(app.publish_surface_search(resident, None));
    assert_eq!(app.search_offer(), None);
}

#[test]
fn a_query_and_a_pick_reach_the_pane_that_offered_and_the_rows_come_back() {
    let (mut app, resident, _arrange) = app_with_resident();
    let (mut session, asked, picked) = searchable("r1");
    app.publish_surface_search(resident, Some(offer("r1")));
    let offered = app.search_offer().unwrap();
    let answer = run_search(&app, Some(&mut session), &offered, "notes", 8);
    let rows = answer.clone().unwrap();
    assert_eq!(rows.rows[0].id, "kept-1");
    assert_eq!(status_line(&answer), "1 match");
    assert_eq!(*asked.lock().unwrap(), ["notes"]);
    let pick = SurfaceSearchActivation {
        revision: rows.revision,
        id: "kept-1".into(),
    };
    activate_search_row(&app, Some(&mut session), &offered, pick).unwrap();
    assert_eq!(*picked.lock().unwrap(), ["kept-1"]);
}

#[test]
fn an_offer_that_changed_or_whose_pane_is_gone_is_refused_and_the_pane_is_not_asked() {
    let (mut app, resident, _arrange) = app_with_resident();
    let (mut session, asked, picked) = searchable("r1");
    app.publish_surface_search(resident, Some(offer("r1")));
    let offered = app.search_offer().unwrap();
    // The pane offers new results meanwhile.
    app.publish_surface_search(resident, Some(offer("r2")));
    let stale = run_search(&app, Some(&mut session), &offered, "notes", 8);
    assert_eq!(stale.clone().unwrap_err(), STALE_SEARCH);
    assert_eq!(status_line(&stale), STALE_SEARCH);
    let pick = SurfaceSearchActivation {
        revision: "r1|notes".into(),
        id: "kept-1".into(),
    };
    assert_eq!(
        activate_search_row(&app, Some(&mut session), &offered, pick.clone()).unwrap_err(),
        STALE_SEARCH
    );
    assert!(asked.lock().unwrap().is_empty() && picked.lock().unwrap().is_empty());
    // Now the pane closes under a current offer.
    let current = app.search_offer().unwrap();
    assert_eq!(
        run_search(&app, None, &current, "notes", 8).unwrap_err(),
        "The pane closed."
    );
    assert_eq!(
        activate_search_row(&app, None, &current, pick).unwrap_err(),
        "The pane closed."
    );
    // A different follower binding is a different admission.
    app.publish_surface_search(resident, None);
    assert_eq!(
        run_search(&app, Some(&mut session), &current, "notes", 8).unwrap_err(),
        STALE_SEARCH
    );
}

#[test]
fn the_pane_re_admits_a_query_against_what_it_publishes_now() {
    let (mut app, resident, _arrange) = app_with_resident();
    let (mut session, asked, _picked) = searchable("r2");
    // The app still holds the older offer; the pane has moved on.
    app.publish_surface_search(resident, Some(offer("r1")));
    let offered = app.search_offer().unwrap();
    assert_eq!(
        run_search(&app, Some(&mut session), &offered, "notes", 8).unwrap_err(),
        STALE_SEARCH
    );
    assert!(asked.lock().unwrap().is_empty());
}
