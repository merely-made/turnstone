use super::*;
use crate::let_in::Listing;
use crate::settings_pane::SettingsPane;
use uuid::Uuid;

#[test]
fn each_row_says_what_it_is_and_its_buttons_queue_actions() {
    let root = tempfile::tempdir().unwrap();
    let live = LiveSettingsHandle::new(&ApplicationSettings::default());
    let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    let member = Uuid::from_u128(7);
    let changes = Changes { runs: 2, pages: 1, undoable: 1, ..Changes::default() };
    live.publish_let_in(Listing {
        residents: vec![ResidentRow {
            member,
            name: "tidy".into(),
            component: false,
            state: "Paused".into(),
            paused: true,
            checksum: "sha256:00".into(),
            signed: "Version 1.1.0, signed by did:key:zAuthor".into(),
            may: "browse".into(),
            previous: Some("1.0.0".into()),
            changes: changes.clone(),
        }],
        removed: vec![(LetIn::Removed("aa".into()), "old".into(), changes)],
        ..Listing::default()
    });
    pane.sync();
    for name in [
        "Resume tidy",
        "Undo what tidy changed",
        "Take tidy back to 1.0.0",
        "Remove tidy",
        "Undo what old changed",
    ] {
        let button = taproot::Selector::role("button").with_attr("aria-label", name);
        let found = taproot::matching_estimated_fixture(&*pane.dom_ref(), &button);
        assert_eq!(found.len(), 1, "{name}");
        let _: Vec<()> =
            pane.runner.dispatch_click(found[0], cambium::PointerClick::at((0.0, 0.0)));
    }
    let who = LetIn::Resident(member);
    assert_eq!(
        live.take_actions(),
        [
            Action::SetLetInPaused { who: who.clone(), paused: false },
            Action::UndoLetInChanges { who },
            Action::GoBackDenizen { member },
            Action::UninstallDenizen { member },
            Action::UndoLetInChanges { who: LetIn::Removed("aa".into()) },
        ]
    );
}
