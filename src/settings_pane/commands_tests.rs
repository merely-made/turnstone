use super::*;
use layout_dom_api::{LayoutDom, LocalName, Namespace};

fn panes() -> (
    tempfile::TempDir,
    LiveSettingsHandle,
    SettingsPane,
    SettingsPane,
) {
    let root = tempfile::tempdir().unwrap();
    let provider = ApplicationSettingsProvider::load(root.path()).unwrap();
    let live = LiveSettingsHandle::from_provider(provider);
    let first = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    let second = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    (root, live, first, second)
}

fn click(pane: &mut SettingsPane, selector: taproot::Selector) {
    let nodes = taproot::matching_estimated_fixture(&*pane.dom_ref(), &selector);
    assert_eq!(nodes.len(), 1, "selector must identify one actual control");
    let _: Vec<()> = pane
        .runner
        .dispatch_click(nodes[0], cambium::PointerClick::at((0.0, 0.0)));
}

fn visible_draft(pane: &SettingsPane) -> Option<String> {
    let dom = pane.dom_ref();
    let toggle = shellbar_toggle(pane);
    dom.attribute(
        toggle,
        &Namespace::default(),
        &LocalName::from("aria-checked"),
    )
    .map(str::to_owned)
}

fn shellbar_toggle(pane: &SettingsPane) -> genet_scripted_dom::NodeId {
    let dom = pane.dom_ref();
    let row = taproot::Selector::class("setting-row").with_attr("data-setting", "chrome.shellbar.visible");
    let rows = taproot::matching_estimated_fixture(&*dom, &row);
    assert_eq!(rows.len(), 1);
    let controls = dom.all_with_class(rows[0], "toggle");
    assert_eq!(controls.len(), 1);
    controls[0]
}

fn click_shellbar_toggle(pane: &mut SettingsPane) {
    let toggle = shellbar_toggle(pane);
    let _: Vec<()> = pane.runner.dispatch_click(toggle, cambium::PointerClick::at((0.0, 0.0)));
}

fn apply_selector() -> taproot::Selector {
    taproot::Selector::class("setting-apply").with_attr("data-setting", "chrome.shellbar.visible")
}

fn draft_toggle_off(pane: &mut SettingsPane) {
    click_shellbar_toggle(pane);
    assert_eq!(visible_draft(pane).as_deref(), Some("false"));
}

fn apply_toggle(pane: &mut SettingsPane) {
    click(pane, apply_selector());
}

#[test]
fn a_new_workshop_choice_is_admitted_without_discarding_an_unrelated_draft() {
    use tabard::theme::registry::{ThemeRegistry, THEME_ID_DEFAULT};

    let root = tempfile::tempdir().unwrap();
    let library = root.path().join("themes.json");
    let provider = ApplicationSettingsProvider::load(root.path()).unwrap().with_theme_library(&library);
    let live = LiveSettingsHandle::from_provider(provider);
    let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live));
    draft_toggle_off(&mut pane);
    let mut workshop = tabard_workshop::WorkshopState::load(&library).unwrap();
    workshop.edit_definition(
        ThemeRegistry::default().theme_def(THEME_ID_DEFAULT).unwrap(),
        None,
    ).unwrap();
    workshop.save();
    let saved = workshop.saved_choice().unwrap();
    pane.reload_themes();
    pane.runner.update(|state| {
        apply_value(state, "theme.id", SettingValue::Text(saved.theme_id.clone()));
        assert_eq!(state.status, "Saved.");
        assert_eq!(state.provider.settings().theme.as_ref().unwrap().theme_id, saved.theme_id);
    });
    assert_eq!(visible_draft(&pane).as_deref(), Some("false"));
}

#[test]
fn reveal_setting_scopes_a_single_control_and_preserves_pointer_hit_testing() {
    let (_root, _, mut pane, _) = panes();
    let apply = taproot::Selector::class("setting-apply").with_attr("data-setting", "theme.id");
    pane.scene(900, 600, 1.5);
    assert!(!pane.reveal_control(&taproot::Selector::class("setting-apply")));
    assert!(!pane.reveal_control(&taproot::Selector::class("missing-setting")));
    assert!(pane.selector_point(&apply).unwrap().is_none());
    assert!(pane.reveal_control(&apply));
    pane.scene(900, 600, 1.5);
    let (x, y) = pane.selector_point(&apply).unwrap().unwrap();
    assert!((0.0..900.0).contains(&x) && (0.0..600.0).contains(&y));
}

#[test]
fn unrelated_behaviors_revision_preserves_dirty_toggle_draft_and_apply_succeeds() {
    let (_root, live, mut first, mut second) = panes();
    draft_toggle_off(&mut first);
    second.runner.update(|state| {
        apply_value(state, "behaviors.cascade_budget", SettingValue::Number(9.0));
    });

    first.sync();
    assert_eq!(visible_draft(&first).as_deref(), Some("false"));
    assert_eq!(first.settings().cascade_budget, 9);
    apply_toggle(&mut first);
    assert!(first.settings().shellbar_hidden);
    assert!(!live.snapshot().shellbar_visible());
    assert_eq!(second.settings().cascade_budget, 9);
    assert!(
        pandect::load_application_settings(_root.path())
            .unwrap()
            .unwrap()
            .shellbar_hidden
    );
}

fn same_domain_aba(first: &mut SettingsPane, second: &mut SettingsPane) {
    draft_toggle_off(first);
    for _ in 0..2 {
        click_shellbar_toggle(second);
        apply_toggle(second);
    }
    assert_eq!(second.settings().shellbar_hidden, false);
}

#[test]
fn equal_value_same_domain_aba_keeps_draft_but_apply_conflicts_without_write() {
    let (_root, _live, mut first, mut second) = panes();
    same_domain_aba(&mut first, &mut second);
    first.sync();
    assert_eq!(visible_draft(&first).as_deref(), Some("false"));
    apply_toggle(&mut first);
    assert!(!first.settings().shellbar_hidden);
    assert!(
        first
            .runner
            .state()
            .status
            .contains("changed since this edit began")
    );
    assert!(
        !ApplicationSettingsProvider::load(_root.path())
            .unwrap()
            .settings()
            .shellbar_hidden
    );
}

#[test]
fn explicit_discard_and_reload_resets_conflicted_draft_before_next_apply() {
    let (_root, _live, mut first, mut second) = panes();
    same_domain_aba(&mut first, &mut second);
    first.sync();
    assert_eq!(visible_draft(&first).as_deref(), Some("false"));

    let session = first
        .runner
        .state()
        .rows
        .values()
        .find(|row| row.setting_id == "chrome.shellbar.visible")
        .unwrap()
        .session
        .clone();
    let reset_generation = session.snapshot().reset_generation;
    let toggle = shellbar_toggle(&first);
    click(
        &mut first,
        taproot::Selector::class("setting-reload").with_attr("data-action", "reload-settings"),
    );
    assert_eq!(visible_draft(&first).as_deref(), Some("true"));
    assert!(session.snapshot().reset_generation > reset_generation);
    assert_eq!(
        shellbar_toggle(&first),
        toggle
    );

    draft_toggle_off(&mut first);
    apply_toggle(&mut first);
    assert!(first.settings().shellbar_hidden);
    assert_eq!(first.runner.state().status, "Saved.");
}

#[test]
fn own_same_domain_zoom_commit_advances_sibling_guard_without_losing_its_draft() {
    let (root, _live, mut pane, _other) = panes();
    draft_toggle_off(&mut pane);
    pane.runner.update(|state| {
        apply_value(state, "ui.zoom", SettingValue::Number(1.5));
    });
    assert_eq!(visible_draft(&pane).as_deref(), Some("false"));

    apply_toggle(&mut pane);
    assert_eq!(pane.runner.state().status, "Saved.");
    let saved = ApplicationSettingsProvider::load(root.path()).unwrap();
    assert_eq!(saved.settings().ui_zoom, 1.5);
    assert!(saved.settings().shellbar_hidden);
}

#[test]
fn own_zoom_commit_does_not_rebase_visibility_guard_staler_than_that_commit() {
    let (root, _live, mut pane_a, mut pane_b) = panes();
    draft_toggle_off(&mut pane_a);

    pane_b.runner.update(|state| {
        apply_value(state, "ui.zoom", SettingValue::Number(1.5));
    });
    pane_a.sync();
    assert_eq!(pane_a.settings().ui_zoom, 1.5);
    assert_eq!(visible_draft(&pane_a).as_deref(), Some("false"));

    pane_a.runner.update(|state| {
        apply_value(state, "ui.zoom", SettingValue::Number(2.0));
    });
    assert_eq!(pane_a.settings().ui_zoom, 2.0);
    assert_eq!(visible_draft(&pane_a).as_deref(), Some("false"));
    apply_toggle(&mut pane_a);
    assert!(
        pane_a
            .runner
            .state()
            .status
            .contains("changed since this edit began")
    );

    let saved = ApplicationSettingsProvider::load(root.path()).unwrap();
    assert_eq!(saved.settings().ui_zoom, 2.0);
    assert!(!saved.settings().shellbar_hidden);
}
