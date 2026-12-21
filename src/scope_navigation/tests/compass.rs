use super::*;
use crate::action::ContentControl;

#[test]
fn compass_tracks_surface_then_trail_and_never_skips_a_pending_step() {
    let (mut app, a, b, _) = fixture();
    app.update(Action::ReadGraphMember(b));
    app.content.note_live(
        b,
        Some(crate::content::ContentFacts {
            engine: inker::routing::ENGINE_GRAFT_SERVO.into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    );
    app.update(Action::ContentNavigationCommitted {
        member: b,
        url: "https://scope.test/next".into(),
    });
    let trail = app.reading.scope.navigation.clone();
    assert_eq!(app.scope_controls().back, Some(HistoryTarget::Page));
    assert!(
        command(&mut app, ScopeDirection::Back).contains(&Effect::ControlContent {
            node: b,
            control: ContentControl::Back,
        })
    );
    assert!(app.scope_controls().back.is_none());
    assert!(app.scope_controls().forward.is_none());
    command(&mut app, ScopeDirection::Back);
    assert_eq!(app.scope_place().focus, Some(b));
    assert_eq!(app.reading.scope.navigation, trail);
    app.update(Action::ContentNavigationCommitted {
        member: b,
        url: "https://scope.test/b".into(),
    });
    assert!(matches!(
        app.scope_controls().back,
        Some(HistoryTarget::Trail(_))
    ));
    assert_eq!(app.scope_controls().forward, Some(HistoryTarget::Page));
    assert!(
        command(&mut app, ScopeDirection::Forward).contains(&Effect::ControlContent {
            node: b,
            control: ContentControl::Forward,
        })
    );
    app.update(Action::ContentNavigationCommitted {
        member: b,
        url: "https://scope.test/next".into(),
    });
    command(&mut app, ScopeDirection::Back);
    app.update(Action::ContentNavigationCommitted {
        member: b,
        url: "https://scope.test/b".into(),
    });
    command(&mut app, ScopeDirection::Back);
    assert_eq!(app.scope_place().focus, Some(a));
    assert!(matches!(
        app.scope_controls().forward,
        Some(HistoryTarget::Trail(_))
    ));
    command(&mut app, ScopeDirection::Forward);
    assert_eq!(app.scope_place().focus, Some(b));
}

#[test]
fn focused_reader_uses_single_steps_then_the_double_arrow_out_of_scope() {
    let (mut app, a, b, _) = fixture();
    let reader = app.active_pane.unwrap();
    app.update(Action::ReadGraphMember(b));
    assert_eq!(app.scope_controls().back, Some(HistoryTarget::Page));
    command(&mut app, ScopeDirection::Back);
    assert_eq!(app.scope_place().focus, Some(a));
    assert_eq!(app.scope_controls().forward, Some(HistoryTarget::Page));
    assert!(matches!(
        app.scope_controls().back,
        Some(HistoryTarget::Trail(_))
    ));
    app.update(Action::NavForward);
    assert_eq!(
        app.focused_read_target().unwrap(),
        ReadTarget::primary(reader, b)
    );
    app.update(Action::NavBack);
    assert_eq!(
        app.focused_read_target().unwrap(),
        ReadTarget::primary(reader, a)
    );
    command(&mut app, ScopeDirection::Back);
    assert_ne!(app.scope_place().level, ScopeLevel::Document);
}

#[test]
fn a_duplicate_uses_its_copied_history_without_stepping_its_source() {
    let (mut app, a, b, _) = fixture();
    app.update(Action::ReadGraphMember(b));
    let source = app.focused_read_target().unwrap();
    let before = app.reading.trails[&source].clone();
    app.update(Action::DuplicateView);
    let duplicate = app.focused_read_target().unwrap();
    assert_ne!(source.id(), duplicate.id());
    assert_eq!(app.scope_controls().back, Some(HistoryTarget::Page));
    command(&mut app, ScopeDirection::Back);
    assert_eq!(app.scope_place().focus, Some(a));
    assert_eq!(app.reading.trails[&source], before);
    command(&mut app, ScopeDirection::Forward);
    assert_eq!(app.focused_read_target(), Some(duplicate));
    assert_eq!(app.reading.trails[&source], before);
}

#[test]
fn page_commands_belong_to_the_showing_that_presented_them() {
    use crate::action::PageMediaCommand;
    let (mut app, a, _, _) = fixture();
    let facts = crate::content::ContentFacts {
        engine: inker::routing::ENGINE_SCRYING_WEB.into(),
        lane: crate::content::ContentLane::Surface,
        structure: None,
        lineage: None,
        capabilities: Default::default(),
    };
    app.content.note_live(a, Some(facts.clone()));
    app.update(Action::DuplicateView);
    let view = app.focused_read_target().unwrap().id();
    app.content.note_live(view, Some(facts));
    assert_eq!(app.page_practice_target(), Some(view));
    let command = PageMediaCommand::MarkIn;
    assert!(
        app.update(Action::PageMedia {
            member: view,
            command
        })
        .contains(&Effect::PageMedia {
            member: view,
            command
        })
    );
    app.update(Action::WorkbenchActivate(a));
    assert_eq!(app.page_practice_target(), Some(a));
    assert_eq!(
        app.update(Action::PageMedia {
            member: view,
            command
        }),
        vec![Effect::Redraw]
    );
}
