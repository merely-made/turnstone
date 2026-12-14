// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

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
