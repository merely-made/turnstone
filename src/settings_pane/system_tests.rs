use super::*;
use cambium::preferences::{Contrast, Motion, Scheme};
use tabard::ModePalette;
use tabard::theme::choice::ThemeChoice;
use tabard::theme::registry::{Mode, THEME_ID_DEFAULT, ThemeRegistry};

fn saved(theme: Option<&ThemeChoice>) -> ApplicationSettings {
    ApplicationSettings {
        theme: theme.map(crate::appearance::stored_of),
        ..ApplicationSettings::default()
    }
}

/// What the window goes by, and the colours that come of it.
fn shown(live: &LiveSettingsHandle) -> (ShellChromeConfig, ModePalette) {
    let mut chrome = ShellChromeConfig::default();
    live.snapshot().apply_to(&mut chrome);
    let appearance = &chrome.appearance;
    let built_in = tabard::ThemePresentation::AuthoredStylesheet(Vec::new());
    let palette = tabard::presentation_palette(
        appearance.theme_presentation.as_ref().unwrap_or(&built_in),
        &appearance.tabard_mode(),
        THEME_ID_DEFAULT,
    );
    (chrome, palette)
}

#[test]
fn the_theme_follows_the_systems_light_and_contrast() {
    use Mode::{Dark, HcDark, HcLight, Light};
    let systems = [
        (Scheme::Light, Contrast::Normal),
        (Scheme::Light, Contrast::More),
        (Scheme::Dark, Contrast::Normal),
        (Scheme::Dark, Contrast::Forced),
    ];
    let registry = ThemeRegistry::default();
    let theme = registry.theme_def(THEME_ID_DEFAULT).unwrap();
    let open = ThemeChoice::new(THEME_ID_DEFAULT, None);
    let light = ThemeChoice::new(THEME_ID_DEFAULT, Some(Light));
    for (choice, modes) in [
        (None, [Light, HcLight, Dark, HcDark]),
        (Some(&open), [Light, HcLight, Dark, HcDark]),
        (Some(&light), [Light, HcLight, Light, HcLight]),
    ] {
        let live = LiveSettingsHandle::new(&saved(choice));
        for ((scheme, contrast), mode) in systems.into_iter().zip(modes) {
            let system = Preferences {
                scheme: Some(scheme),
                contrast,
                ..Preferences::default()
            };
            assert!(live.follow_system(system));
            assert!(!live.follow_system(system), "it says nothing new");
            let (chrome, palette) = shown(&live);
            let name = format!("{choice:?} for {system:?}");
            assert_eq!(chrome.appearance.tabard_mode(), mode, "{name}");
            let wanted = theme.palette_for_mode(&mode).unwrap();
            assert_eq!(palette.palette, wanted.palette, "{name}");
            let pages = &chrome.appearance.document_palettes;
            let pages = [&pages.light, &pages.dark].map(|page| page.mode.high_contrast());
            assert_eq!(pages, [mode.high_contrast(); 2], "{name}");
        }
    }
}

#[test]
fn what_the_system_says_outlasts_a_change_of_the_settings() {
    let root = tempfile::tempdir().unwrap();
    let settings = ApplicationSettings {
        ui_zoom: 1.2,
        ..saved(Some(&ThemeChoice::new(THEME_ID_DEFAULT, Some(Mode::Dark))))
    };
    let provider = ApplicationSettingsProvider::from_settings(root.path(), settings.clone());
    let live = LiveSettingsHandle::new(&settings);
    let system = Preferences {
        contrast: Contrast::More,
        motion: Motion::Reduced,
        text_scale: 1.5,
        ..Preferences::default()
    };
    assert!(live.follow_system(system));
    let follows = |when: &str| {
        let (chrome, palette) = shown(&live);
        assert_eq!(chrome.appearance.preferences.now(), system, "{when}");
        assert_eq!(palette.measures.motion, tabard::Motion::Reduced, "{when}");
        assert_eq!(palette.mode, Mode::HcDark, "{when}");
        assert_eq!(chrome.appearance.ui_zoom, 1.2, "{when}");
        assert!((chrome.appearance.zoom() - 1.8).abs() < 0.001, "{when}");
    };
    follows("at first");
    live.publish_provider(&provider);
    follows("after a setting");
    live.apply_provider(&provider);
    follows("after a theme");
}

#[test]
fn overrides_survive_system_changes_and_clear_independently() {
    let root = tempfile::tempdir().unwrap();
    let provider = ApplicationSettingsProvider::load(root.path()).unwrap();
    let live = LiveSettingsHandle::from_provider(provider);
    let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
    let system = Preferences {
        motion: Motion::Reduced,
        contrast: Contrast::More,
        text_scale: 1.5,
        ..Preferences::default()
    };
    live.follow_system(system);
    let mut set = |id, word: &str| {
        pane.runner.update(|s| apply_value(s, id, SettingValue::Text(word.into())));
    };
    set("preferences.motion", "full");
    set("preferences.contrast", "normal");
    set("preferences.text-scale", "2");
    let (chrome, palette) = shown(&live);
    let now = chrome.appearance.preferences.now();
    assert_eq!(now.motion, Motion::Full);
    assert_eq!(now.contrast, Contrast::Normal);
    assert_eq!(now.text_scale, 2.0);
    assert!(!palette.mode.high_contrast());
    assert_eq!(chrome.appearance.zoom(), 2.0 * chrome.appearance.ui_zoom);
    live.follow_system(Preferences { text_scale: 1.3, ..system });
    assert_eq!(live.snapshot().preferences.now(), now);
    let kept = ApplicationSettingsProvider::load(root.path()).unwrap();
    let reopened = LiveSettingsHandle::from_provider(kept);
    reopened.follow_system(system);
    assert_eq!(reopened.snapshot().preferences.now(), now);
    set("preferences.text-scale", "system");
    assert_eq!(live.snapshot().preferences.now().text_scale, 1.3);
    assert_eq!(live.snapshot().preferences.now().motion, Motion::Full);
    set("preferences.motion", "system");
    set("preferences.contrast", "system");
    let kept = ApplicationSettingsProvider::load(root.path()).unwrap();
    assert!(kept.settings().preference_overrides.is_empty());
    assert_eq!(live.snapshot().preferences.now().motion, system.motion);
    assert_eq!(live.snapshot().preferences.now().contrast, system.contrast);
}
