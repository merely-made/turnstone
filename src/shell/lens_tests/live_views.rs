use super::*;
use crate::action::WbAxis;
use crate::shell::{live_views::live_appearances, window_input};
use crate::surface::FocusTarget;

#[test]
fn split_live_views_send_pointer_and_focus_to_two_different_producers() {
    let (mut app, mut contents, member, original) = fixture(Paint::Frame);
    app.content.note_live(
        member,
        Some(crate::content::ContentFacts {
            engine: inker::routing::ENGINE_SCRYING_WEB.into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    );
    let source = app.focused_read_target().unwrap();
    app.update(Action::DuplicateView);
    let duplicate = app.focused_read_target().unwrap();
    let view = duplicate.id();
    app.update(Action::WorkbenchSplitOut {
        dragged: view,
        axis: WbAxis::Row,
        after: true,
    });
    let events = Events::default();
    let route = contents.get(&member).unwrap().route().clone();
    contents.insert_live_view(
        member,
        view,
        PeltContent::from_surface(
            Box::new(NativePage {
                events: events.clone(),
                paint: Paint::Frame,
            }),
            (800, 600),
            route,
        ),
    );
    let plan = crate::shell::primary_content_plan(&app, &contents, 2200, 1000);
    let views = live_appearances(&app);
    assert_eq!(views.get(&duplicate.appearance(0)), Some(&(member, view)));
    contents.visible_views.insert(duplicate.appearance(0), view);
    let focus = FocusTarget::Content {
        node: member,
        appearance: duplicate.appearance(0),
    };
    let placements = plan
        .iter()
        .map(|&surface| HostPlacement::for_focus(surface, 0, true, focus, 1.0))
        .collect();
    contents.sync_placements(
        placements,
        Arc::new(crate::shell::standard_content_engines()),
        Arc::new(inker::SurfaceEngineRegistry::new()),
        std::time::Instant::now(),
    );
    let key = ContentKey::Live { node: member, view };
    assert_eq!(contents.pool.focused_content(0), Some(&key));
    let placement = contents.pool.placement(&duplicate.appearance(0)).unwrap();
    assert_eq!(placement.content, key);
    let rect = placement.rect;
    assert_eq!(
        contents
            .pool
            .placement(&source.appearance(0))
            .unwrap()
            .content,
        ContentKey::Node(member)
    );
    original.lock().unwrap().clear();
    events.lock().unwrap().clear();
    let position = inker::PhysicalPosition {
        x: rect.x + 5.,
        y: rect.y + 9.,
    };
    let sent = window_input::native_mouse_input(
        &mut contents.pool,
        &mut Default::default(),
        0,
        Some(duplicate.appearance(0)),
        position,
        inker::PointerPhase::Down,
        Some(inker::MouseButton::Left),
        Default::default(),
    )
    .unwrap();
    assert_eq!(sent.0, key);
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|item| item.starts_with("pointer Down"))
    );
    assert!(
        !original
            .lock()
            .unwrap()
            .iter()
            .any(|item| item.starts_with("pointer"))
    );
    let generation = contents
        .pool
        .placement_generation(&duplicate.appearance(0))
        .unwrap();
    contents.remove(&view);
    assert!(!contents.pool.admits(&duplicate.appearance(0), generation));
    assert!(contents.get(&member).is_some());
    assert!(
        contents
            .appearance(member, duplicate.appearance(0))
            .is_none()
    );
}

#[test]
fn a_source_is_placed_without_its_page_having_any_content() {
    let (mut app, _, member, _) = fixture(Paint::Frame);
    let empty = NodeDocuments::default();
    let shown = |plan: Vec<crate::surface::Surface>, appearance| {
        plan.iter()
            .any(|surface| surface.kind == SurfaceKind::Content(member) && surface.id == appearance)
    };
    let page = app.focused_read_target().unwrap();
    let plan = crate::shell::primary_content_plan(&app, &empty, 2200, 1000);
    assert!(!shown(plan, page.appearance(0)));

    app.update(Action::ViewSource);
    let source = app.focused_read_target().unwrap();
    assert!(app.is_source(source));
    let plan = crate::shell::primary_content_plan(&app, &empty, 2200, 1000);
    assert!(shown(plan, source.appearance(0)));
    assert_eq!(
        live_appearances(&app).get(&source.appearance(0)),
        Some(&(member, source.id()))
    );
    assert!(app.live_view_open(member, source.id()));

    app.update(Action::TearOutTile {
        member: source.id(),
    });
    let torn = app.focused_read_target().unwrap();
    assert!(torn.detached && app.is_source(torn));
    let lens = lens_content_plan(&app, &empty, 0, 800, 600);
    assert!(shown(lens, torn.appearance(1)));
    assert_eq!(
        live_appearances(&app).get(&torn.appearance(1)),
        Some(&(member, torn.id()))
    );
}

#[test]
fn a_detached_live_view_keeps_its_own_engine_identity() {
    let (mut app, _, member, _) = fixture(Paint::Frame);
    app.content.note_live(
        member,
        Some(crate::content::ContentFacts {
            engine: inker::routing::ENGINE_SCRYING_WEB.into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    );
    app.update(Action::DuplicateView);
    let duplicate = app.focused_read_target().unwrap();
    let view = duplicate.id();
    app.update(Action::TearOutTile { member: view });
    let detached = app.focused_read_target().unwrap();
    assert!(detached.detached);
    assert_eq!(detached.id(), view);
    let views = live_appearances(&app);
    assert_eq!(views.get(&detached.appearance(1)), Some(&(member, view)));
    assert!(!views.contains_key(&duplicate.appearance(0)));
    assert!(app.live_view_open(member, view));
}
