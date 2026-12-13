// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::place::{
    OfflinePlaceSnapshot, PlaceMember,
    PlaceMemberAccess::{Manage, Read, Write},
    PlaceState,
};

const RECT: [f32; 4] = [0.0, 0.0, 512.0, 600.0];
const W: u32 = 512;
const H: u32 = 600;

fn offline(local: [u8; 32], members: Vec<PlaceMember>) -> PlaceState {
    PlaceState::Offline {
        binding: crate::place::PlaceBindingV1::new(
            crate::place::PlaceId([0xe1; 32]),
            crate::place::SharedContainerId([0xe2; 32]),
            crate::place::ChatSpaceId([0xe3; 32]),
            "general",
        )
        .unwrap(),
        generation: 5,
        snapshot: OfflinePlaceSnapshot {
            personae_root: local,
            members,
            ..Default::default()
        },
    }
}

fn founder_members(local: [u8; 32], access: crate::place::PlaceMemberAccess) -> Vec<PlaceMember> {
    vec![
        PlaceMember {
            root: local,
            access,
        },
        PlaceMember {
            root: [0x22; 32],
            access: Write,
        },
        PlaceMember {
            root: [0x33; 32],
            access: Read,
        },
    ]
}

fn synced(app: &App) -> PlacesPane {
    let mut pane = PlacesPane::new();
    pane.sync(app, 512.0, 600.0);
    let _ = pane.scene(W, H, 1.0);
    pane
}

fn status(text: &str) -> taproot::Selector {
    taproot::Selector::role("status").containing(text)
}

fn revoke_button(name: &str) -> taproot::Selector {
    taproot::Selector::role("button").with_attr("aria-label", name)
}

fn found(pane: &PlacesPane, selector: &taproot::Selector) -> bool {
    !taproot::matching_estimated_fixture(&*pane.dom_ref(), selector).is_empty()
}

/// The pane lists the lines the Omnibar mode listed, each a read-only
/// `role=status` row.
#[test]
fn the_pane_lists_the_status_rows_the_mode_listed() {
    let mut app = App::test_stub();
    let pane = synced(&app);
    for line in app.place.status_lines() {
        assert!(found(&pane, &status(&line)), "{line}");
    }
    assert!(pane.resolve(&status("Personal session"), RECT).is_some());

    let local = app.personae_root().unwrap();
    app.place = offline(local, Vec::new());
    let lines = app.place.status_lines();
    assert!(lines.len() > 3, "an open place has many rows: {lines:?}");
    let pane = synced(&app);
    for line in &lines {
        assert!(found(&pane, &status(line)), "{line}");
    }
    assert_eq!(
        places_rows(&app),
        lines.into_iter().map(PlacesRow::Status).collect::<Vec<_>>(),
        "no members to revoke, so only status rows"
    );
}

/// Without the peers feature a failed found/join reads as this one line; the
/// pane shows it as the only status row.
#[test]
fn the_no_peers_line_shows() {
    let mut app = App::test_stub();
    app.place = PlaceState::Failed {
        error: "Places require a build with the peers feature".into(),
    };
    let line = "Place not joined: Places require a build with the peers feature";
    assert_eq!(app.place.status_lines(), vec![line.to_string()]);
    let pane = synced(&app);
    assert!(found(&pane, &status(line)));
    assert_eq!(places_rows(&app), vec![PlacesRow::Status(line.into())]);
}

/// A founder is offered one revoke row per other member, never itself; the
/// button names who it revokes and runs the palette row's action.
#[test]
fn a_founders_revoke_rows_are_buttons_that_run_the_revoke_action() {
    let mut app = App::test_stub();
    let local = app.personae_root().unwrap();
    app.place = offline(local, founder_members(local, Manage));
    let pane_rows = places_rows(&app);
    let revokes: Vec<_> = pane_rows
        .iter()
        .filter_map(|row| match row {
            PlacesRow::Revoke { member, name, .. } => Some((*member, name.clone())),
            PlacesRow::Status(_) => None,
        })
        .collect();
    assert_eq!(
        revokes,
        vec![
            (
                [0x22; 32],
                "Revoke place member 22222222 (writer)".to_string()
            ),
            (
                [0x33; 32],
                "Revoke place member 33333333 (reader)".to_string()
            ),
        ]
    );
    let palette: Vec<_> = app
        .place_member_actions()
        .into_iter()
        .map(|(label, action)| (action, label))
        .collect();
    for (member, name) in &revokes {
        assert!(palette.contains(&(Action::RevokePlaceMember { member: *member }, name.clone())));
    }

    let mut pane = synced(&app);
    for (_, name) in &revokes {
        assert!(found(&pane, &revoke_button(name)), "{name}");
    }
    let (x, y) = pane
        .resolve(
            &revoke_button("Revoke place member 22222222 (writer)"),
            RECT,
        )
        .expect("the button is drawn");
    let intents = pane.click(x, y, W, H);
    assert_eq!(intents, vec![PlacesIntent::Revoke { member: [0x22; 32] }]);

    // The press lowers the worker's revoke command, as Enter on the palette row did.
    let effects = app.update(intents[0].into_action());
    assert!(matches!(
        effects.as_slice(),
        [crate::action::Effect::RunPlaceCommand {
            generation: 5,
            command: crate::place::worker::PlaceCommand::RevokeMember { member },
            ..
        }] if *member == [0x22; 32]
    ));
}

/// A writer, a founder alone, and a personal session are offered no revoke
/// row, so the pane has no `Revoke` button there.
#[test]
fn no_revoke_buttons_unless_the_profile_manages_the_place() {
    let mut app = App::test_stub();
    let local = app.personae_root().unwrap();
    let revoke_count = |app: &App| {
        places_rows(app)
            .iter()
            .filter(|row| matches!(row, PlacesRow::Revoke { .. }))
            .count()
    };
    assert_eq!(revoke_count(&app), 0);
    app.place = offline(local, founder_members(local, Write));
    assert_eq!(revoke_count(&app), 0);
    app.place = offline(
        local,
        vec![PlaceMember {
            root: local,
            access: Manage,
        }],
    );
    assert_eq!(revoke_count(&app), 0);
    let pane = synced(&app);
    assert!(!found(
        &pane,
        &taproot::Selector::role("button").containing("Revoke")
    ));
}

/// With nothing to report the pane says so in plain words.
#[test]
fn an_empty_pane_names_itself() {
    let mut pane = PlacesPane::new();
    pane.runner.update(|state| {
        state.rows = Vec::new();
        state.viewport_w = 512.0;
        state.viewport_h = 600.0;
    });
    let _ = pane.scene(W, H, 1.0);
    assert!(
        pane.resolve(
            &taproot::Selector::class("list-row").containing(EMPTY),
            RECT
        )
        .is_some()
    );
}

/// The rows follow the place state frame by frame, without reopening.
#[test]
fn the_rows_follow_the_place_as_it_changes() {
    let mut app = App::test_stub();
    let local = app.personae_root().unwrap();
    let mut pane = synced(&app);
    assert!(found(&pane, &status("Personal session")));

    app.place = offline(local, founder_members(local, Manage));
    pane.sync(&app, 512.0, 600.0);
    let _ = pane.scene(W, H, 1.0);
    assert!(!found(&pane, &status("Personal session")));
    assert!(found(&pane, &status("Retained history")));
    assert!(found(
        &pane,
        &revoke_button("Revoke place member 22222222 (writer)")
    ));

    app.place = PlaceState::Personal;
    pane.sync(&app, 512.0, 600.0);
    let _ = pane.scene(W, H, 1.0);
    assert!(found(&pane, &status("Personal session")));
    assert!(!found(
        &pane,
        &revoke_button("Revoke place member 22222222 (writer)")
    ));
}

/// The pane is a Utility Drawer kind, one per space, and opens in the drawer.
#[test]
fn places_is_a_drawer_kind_that_opens_in_the_drawer() {
    use crate::panes::{PaneKindId, PaneMultiplicity, kind};
    assert!(crate::panes::is_utility_drawer_kind(kind::PLACES));
    let definition = crate::panes::pane_definition(kind::PLACES).unwrap();
    assert_eq!(definition.display_name, "Places");
    assert_eq!(definition.multiplicity, PaneMultiplicity::PerSpace);
    assert_eq!(
        definition
            .palette
            .as_ref()
            .map(|entry| entry.label.as_ref()),
        Some("Open Places pane")
    );

    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    app.update(Action::SummonPane(PaneKindId::new(kind::PLACES)));
    app.update(Action::SummonPane(PaneKindId::new(kind::PLACES)));
    let places: Vec<_> = app
        .frisket
        .iter_leaves()
        .filter(|(_, content, _)| content.kind_id().as_str() == kind::PLACES)
        .collect();
    assert_eq!(places.len(), 1, "a second summon reveals the first");
    let drawer = app
        .frisket
        .iter_leaves()
        .filter(|(_, content, _)| crate::panes::is_utility_drawer_kind(content.kind_id().as_str()))
        .count();
    assert_eq!(drawer, 2, "Places sits in the drawer beside Inspect");
}

/// The palette offers "Open Places pane" and no "Place status"; the pane's
/// command summons it.
#[test]
fn the_palette_offers_the_pane_and_not_the_retired_status_command() {
    let app = App::test_stub();
    let rows = app.available_actions();
    let open = rows
        .iter()
        .find(|(label, _)| label == "Open Places pane")
        .expect("the palette offers Places");
    assert_eq!(
        open.1,
        Action::SummonPane(crate::panes::PaneKindId::new(crate::panes::kind::PLACES))
    );
    assert!(!rows.iter().any(|(label, _)| label == "Place status"));
}

/// Revealing the pane asks an open place for a fresh local snapshot, as the
/// retired mode did when it opened, and asks nothing of a personal session.
#[test]
fn summoning_the_pane_refreshes_an_open_place_only() {
    let mut app = App::test_stub();
    let summon = || Action::SummonPane(crate::panes::PaneKindId::new(crate::panes::kind::PLACES));
    assert!(
        !app.update(summon())
            .iter()
            .any(|effect| matches!(effect, crate::action::Effect::ResyncPlace { .. }))
    );
    let local = app.personae_root().unwrap();
    app.place = offline(local, Vec::new());
    assert!(
        app.update(summon())
            .contains(&crate::action::Effect::ResyncPlace {
                session: app.session_id,
                generation: 5,
            })
    );
}

/// The Omnibar keeps the four lanes D36 names and the one D60 adds, a pane's
/// own search.
#[test]
fn the_omnibar_has_five_modes() {
    use crate::ui::OmnibarMode;
    let count = |mode: &OmnibarMode| match mode {
        OmnibarMode::Address
        | OmnibarMode::CapturedPages
        | OmnibarMode::SavedSources
        | OmnibarMode::PaneSearch
        | OmnibarMode::CatalogueSites { .. } => 5,
    };
    assert_eq!(count(&OmnibarMode::default()), 5);
}

/// A scenario's `assert row` and `wait-row` read the pane's rows from the
/// snapshot: nothing while no Places pane is open, then the status lines and
/// a founder's revoke rows by their button labels.
#[test]
fn the_snapshot_carries_the_rows_while_the_pane_is_open() {
    let mut app = App::test_stub();
    let local = app.personae_root().unwrap();
    app.place = offline(local, founder_members(local, Manage));
    assert!(crate::observe::snapshot(&app).places_rows.is_empty());

    app.update(Action::SummonPane(crate::panes::PaneKindId::new(
        crate::panes::kind::PLACES,
    )));
    let snap = crate::observe::snapshot(&app);
    assert_eq!(snap.places_rows, places_row_texts(&app));
    for line in app.place.status_lines() {
        assert!(snap.pane_rows().any(|row| row == &line), "{line}");
    }
    assert!(
        snap.pane_rows()
            .any(|row| row.starts_with("Revoke place member ")),
        "{}",
        snap.describe_pane_rows()
    );
}
