use super::*;

#[test]
fn detail_overrides_are_bound_to_one_map_and_never_written_as_the_default() {
    let root = tempfile::tempdir().unwrap();
    let provider = ApplicationSettingsProvider::load(root.path()).unwrap();
    let live = LiveSettingsHandle::from_provider(provider);
    let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    let mut app = crate::app::App::test_stub();
    let id = app.default_graph_pane();
    app.update(crate::action::Action::FocusMap);
    let target = app.map_detail_control().unwrap();
    app.change_map_detail(target, Some(false));
    assert_eq!(app.graph_views.detail(id), Some(false));
    app.change_map_detail(target, Some(true)); // stale menu
    assert_eq!(app.graph_views.detail(id), Some(false));
    pane.runner.update(|s| {
        apply_value(
            s,
            "appearance.adaptive_map_detail",
            SettingValue::Boolean(true),
        )
    });
    app.apply_chrome_settings_snapshot(&live.snapshot());
    app.graph_pane_frame(id, 800, 600).unwrap();
    assert_eq!(
        app.with_graph_pane(id, |c| c.adaptive_detail()),
        Some(false)
    );
    let target = app.map_detail_control().unwrap();
    app.change_map_detail(target, None);
    app.graph_pane_frame(id, 800, 600).unwrap();
    assert_eq!(app.with_graph_pane(id, |c| c.adaptive_detail()), Some(true));
    assert!(
        ApplicationSettingsProvider::load(root.path())
            .unwrap()
            .settings()
            .adaptive_map_detail
    );
}

#[test]
fn the_map_drawing_switch_reaches_a_running_app_and_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let provider = ApplicationSettingsProvider::load(root.path()).unwrap();
    let live = LiveSettingsHandle::from_provider(provider);
    let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    let mut app = crate::app::App::test_stub();
    app.apply_chrome_settings_snapshot(&live.snapshot());
    assert!(app.shell_chrome_config().appearance.gpu_map);
    for on in [false, true] {
        pane.runner
            .update(|s| apply_value(s, "appearance.gpu_map", SettingValue::Boolean(on)));
        assert!(app.apply_chrome_settings_snapshot(&live.snapshot()));
        assert_eq!(app.shell_chrome_config().appearance.gpu_map, on);
        let kept = ApplicationSettingsProvider::load(root.path()).unwrap();
        assert_eq!(kept.settings().gpu_map, on);
    }
    assert!(!app.shell_chrome_config().appearance.adaptive_map_detail);
    for on in [true, false] {
        pane.runner.update(|s| {
            apply_value(
                s,
                "appearance.adaptive_map_detail",
                SettingValue::Boolean(on),
            )
        });
        assert!(app.apply_chrome_settings_snapshot(&live.snapshot()));
        assert_eq!(app.shell_chrome_config().appearance.adaptive_map_detail, on);
        let kept = ApplicationSettingsProvider::load(root.path()).unwrap();
        assert_eq!(kept.settings().adaptive_map_detail, on);
        assert!(kept.settings().gpu_map);
    }
}
