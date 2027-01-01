use super::*;
use cambium::{CaretAffinity, CaretPosition, CaretSelection, TextCommand};
use domain_store::live::{self, Command, Decision, Edits, Material, TextEdit};

#[test]
fn the_retained_editor_owns_consent_undo_and_save() {
    crate::shared_sessions::in_its_own_process(
        "knot_authoring::tests::live_selection::selection_child",
    );
}

fn click(tile: &mut KnotDocumentSession, button: &str) {
    let _ = tile.frame(900, 600);
    let (x, y) = tile
        .selector_point(&taproot::Selector::role("button").containing(button))
        .unwrap()
        .unwrap_or_else(|| panic!("missing {button}: {}", tile.runner.state().draft.message()));
    assert!(matches!(tile.click_at(x, y), SessionClick::Handled));
}

async fn other_window() {
    let mut tool = live::Session::connect(
        &ostiary::app_admission::configured_app_endpoint(),
        crate::identity::CUSTODY_APP,
        crate::identity::app_declaration(),
        "Trim selected text".into(),
    )
    .await
    .unwrap();
    let id = loop {
        let offers = tool.offers().await.unwrap();
        if let Some(offer) = offers.first() {
            assert_eq!(offers.len(), 1);
            assert_eq!(offer.label, "Selected text");
            break offer.id;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(
        tool.read(id).await.unwrap(),
        Material::Text(vec!["雪  ".into()])
    );
    let change = TextEdit::Replace {
        window: 0,
        start: 3,
        end: 5,
        value: String::new(),
    };
    let review = Command::Review(Edits::Text(vec![change]));
    assert_eq!(tool.ask(id, review).await.unwrap(), Decision::Yes);
    assert_eq!(tool.ask(id, Command::Check).await.unwrap(), Decision::Yes);
    assert_eq!(
        tool.ask(id, Command::Apply).await.unwrap(),
        Decision::Applied
    );
    assert!(tool.offers().await.unwrap().is_empty());
    assert_ne!(tool.ask(id, Command::Apply).await, Ok(Decision::Applied));
}

#[test]
#[ignore = "owns a synthetic resident in a disposable process"]
fn selection_child() {
    let _resident = crate::shared_sessions::selection_resident();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("field.djot");
    let original = "Private 雪  notes";
    fs::write(&path, original).unwrap();
    let (hub, _) = KnotHub::host(
        HostedKnot::Directory {
            root: dir.path().into(),
        },
        None,
        None,
        65536,
        Arc::new(|| {}),
    )
    .unwrap();
    let opened = hub.open(&file_address(&path)).unwrap();
    let mut tile = KnotDocumentSession::new(hub, opened, (900, 600), false, false, false);
    click(&mut tile, "Offer selection once");
    assert!(!tile.runner.state().draft.active());
    assert!(tile.runner.state().offer_warning.is_some());
    let select = |tile: &mut KnotDocumentSession| {
        tile.runner.update(|s| {
            let pos = |byte| CaretPosition {
                byte,
                affinity: CaretAffinity::Downstream,
            };
            s.editor
                .input_mut()
                .apply(TextCommand::SetSelection(CaretSelection {
                    anchor: pos(8),
                    focus: pos(13),
                }));
        })
    };
    select(&mut tile);
    click(&mut tile, "Offer selection once");
    assert!(tile.runner.state().draft.active());
    let controller = std::thread::spawn(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                tokio::time::timeout(Duration::from_secs(40), other_window())
                    .await
                    .unwrap()
            });
    });
    let mut shared = false;
    let mut confirmed = false;
    while !controller.is_finished() {
        tile.poll_checkpoint_clock();
        let message = tile.runner.state().draft.message();
        if !shared && message.contains("for a joint edit") {
            click(&mut tile, "Share this selection once");
            shared = true;
        } else if !confirmed && message.contains("Review these exact changes") {
            kept_version_cases::capture_review(&tile.frame(900, 600), "joint");
            click(&mut tile, "Approve draft edit");
            confirmed = true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    controller.join().unwrap();
    assert!(shared && confirmed && !tile.runner.state().draft.active());
    assert_eq!(tile.runner.state().editor.source(), "Private 雪notes");
    assert_eq!(tile.status(), "unsaved");
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    focus_editor(&mut tile);
    assert!(tile.dispatch_key(KeyEvent::with_mods(
        Key::Character("z".into()),
        Modifiers {
            ctrl: true,
            ..Default::default()
        }
    )));
    assert_eq!(tile.runner.state().editor.source(), original);
    assert_eq!(fs::read_to_string(path).unwrap(), original);
    select(&mut tile);
    click(&mut tile, "Offer selection once");
    assert!(tile.runner.state().draft.active());
    tile.runner.update(|s| {
        s.editor.input_mut().apply(TextCommand::SelectAll);
    });
    tile.poll_checkpoint_clock();
    assert!(
        !tile.runner.state().draft.active(),
        "selection change must revoke"
    );
}
