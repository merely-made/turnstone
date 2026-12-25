use super::*;
use community_list::records::{Belonging, Community, Seen};

#[test]
fn an_open_place_says_who_founded_it_and_how_the_person_stands() {
    let root = [7; 32];
    let binding = PlaceBindingV1::new(
        PlaceId([1; 32]),
        crate::place::SharedContainerId([2; 32]),
        crate::place::ChatSpaceId([3; 32]),
        "general",
    )
    .unwrap();
    let mut snapshot = OfflinePlaceSnapshot {
        personae_root: root,
        founder: [9; 32],
        name: "Riverside".into(),
        standing: crate::place::PlaceStanding::Member,
        members: vec![crate::place::PlaceMember {
            root,
            access: PlaceMemberAccess::Write,
        }],
        ..Default::default()
    };
    let note = opened(&binding, &snapshot, true, 10);
    assert_eq!((note.event, note.moot), (Event::Joined, Moot([1; 32])));
    let found = note.found.unwrap();
    assert_eq!(found.founder, Some([9; 32]));
    let access = Some(Access::Write);
    assert_eq!(found.standing, Standing::Member { access });
    snapshot.members.clear();
    let found = opened(&binding, &snapshot, false, 20).found.unwrap();
    assert_eq!(found.standing, Standing::MembershipRevoked);
}

#[test]
fn the_places_panel_shows_each_community_and_offers_to_take_off_one_not_open_here() {
    let listed = |id: u8, name: &str, chosen, here| Listed {
        belonging: Belonging {
            moot: Moot([id; 32]),
            community: Community {
                founder: Some([9; 32]),
                chosen,
                at_ms: 10,
            },
            seen: Some(Seen {
                name: name.into(),
                standing: Standing::Member {
                    access: Some(Access::Write),
                },
                roles: Vec::new(),
                at_ms: 10,
            }),
            place: None,
        },
        here,
    };
    let mut app = crate::app::App::test_stub();
    app.communities = vec![
        listed(1, "Riverside", Chosen::Joined, true),
        listed(2, "Hill garden", Chosen::Joined, false),
        listed(3, "Old mill", Chosen::Left, false),
    ];
    let mut pane = crate::trail_pane::TrailPane::new();
    pane.sync_places(&app, crate::panes::PaneId(0));
    let _ = pane.scene(420, 640, 1.0);
    for name in ["Riverside", "Hill garden", "Old mill"] {
        let line = taproot::Selector::class("status-line").containing(name);
        assert!(pane.resolve(&line, [0.0; 4]).is_some(), "{name}");
    }
    let offered: Vec<_> = app
        .available_actions()
        .into_iter()
        .map(|row| row.0)
        .collect();
    let offers = |name: &str| offered.contains(&format!("Take {name} off your communities"));
    assert!(!offers("Riverside") && offers("Hill garden") && offers("Old mill"));
}
