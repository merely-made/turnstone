use super::*;

#[test]
fn panes_share_the_same_provider_owner_and_sync_other_committed_values() {
    let root = tempfile::tempdir().unwrap();
    let provider = ApplicationSettingsProvider::load(root.path()).unwrap();
    let live = LiveSettingsHandle::from_provider(provider);
    let mut first = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    let mut second = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    assert_eq!(first.settings().ui_zoom, 1.1);
    second.runner.update(|state| {
        apply_value(state, "ui.zoom", SettingValue::Number(1.8));
    });
    assert_eq!(
        first.settings().ui_zoom,
        1.1,
        "a cached pane refreshes at its next sync"
    );
    first.sync(640.0, 780.0);
    assert_eq!(first.settings().ui_zoom, 1.8);
    assert_eq!(second.settings().ui_zoom, 1.8);
    assert_eq!(live.owner().unwrap().data_root(), root.path().to_path_buf());
}

#[test]
fn pane_rejects_a_different_root_without_replacing_or_writing_shared_owner() {
    let shared_root = tempfile::tempdir().unwrap();
    let other_root = tempfile::tempdir().unwrap();
    let live = LiveSettingsHandle::from_provider(
        ApplicationSettingsProvider::load(shared_root.path()).unwrap(),
    );
    let before = live.snapshot();
    let mut wrong_root =
        SettingsPane::with_live_settings(other_root.path().into(), Some(live.clone()));
    assert!(wrong_root.runner.state().owner.is_none());
    wrong_root.runner.update(|state| {
        apply_value(state, "ui.zoom", SettingValue::Number(2.0));
    });
    assert_eq!(live.snapshot(), before);
    assert_eq!(
        live.owner().unwrap().data_root(),
        shared_root.path().to_path_buf()
    );
    assert!(!pandect::application_settings_exist(shared_root.path()));
    assert!(!pandect::application_settings_exist(other_root.path()));
}
