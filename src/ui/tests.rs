use super::*;

#[test]
fn live_appearance_changes_chrome_and_settings_paint_styles() {
    let appearance = crate::shell_services::AppearanceConfig {
        theme_id: Some("theme:dark".into()),
        theme_mode: crate::shell_services::ThemeMode::Light,
        ui_zoom: 1.5,
        ..Default::default()
    };
    let mut appearance = appearance;
    let resolved = tabard::resolve_theme_choice(
        &Default::default(),
        &tabard::theme::choice::ThemeChoice::new(
            "theme:dark",
            Some(tabard::theme::registry::Mode::Light),
        ),
    )
    .unwrap();
    appearance.theme_presentation = Some(resolved.presentation.clone());
    let chrome = chrome_sheet(&appearance);
    let cambium = cambium_sheet(&appearance);

    assert!(chrome.contains("--tabard-color-primary"));
    let tabard::ThemePresentation::Derived(palette) = &resolved.presentation else {
        unreachable!()
    };
    assert!(chrome.contains(&palette.css_custom_properties()));
    assert!(chrome.contains("24.00px"), "16px chrome input at 1.5x");
    assert!(cambium.contains(
        ".pane { background-color: var(--turnstone-pane-background, var(--tabard-color-bg, "
    ));
    assert!(cambium.contains(
        ".tablist { background-color: var(--turnstone-tablist-background, var(--tabard-color-surface, "
    ));
    assert!(cambium.contains(
        ".setting-danger { color: var(--turnstone-setting-danger-text, var(--tabard-color-danger));"
    ));
    assert!(chrome.contains(
        ".browser-button-disabled { color: var(--turnstone-browser-button-disabled-text, var(--tabard-color-text-disabled, "
    ));
    assert!(
        cambium.contains(
            "var(--turnstone-grid-background, var(--tabard-color-bg, rgb(22, 27, 40)))"
        ),
        "a base rule reads its control token, then tabard, then the literal it had"
    );
    let own_rules = |sheet: &str, bases: &[&str]| {
        bases
            .iter()
            .fold(sheet.to_owned(), |rest, base| rest.replace(base, ""))
    };
    let cambium_own = own_rules(&cambium, &[cambium_pane_sheet(), cambium::SHELL_CSS]);
    let chrome_own = own_rules(
        &chrome,
        &[
            cambium::TITLE_BAR_CSS,
            CHROME_SHEET,
            cambium::SHELL_CSS,
            cambium::GRAPH_CANVAS_SWATCH_CSS,
        ],
    );
    assert!(
        !cambium_own.contains("--tabard-color-bg,") && !chrome_own.contains("--tabard-color-text,"),
        "what the host writes over the base sheets brings no palette of its own"
    );
    assert!(cambium.contains("19.50px"), "13px settings text at 1.5x");
    assert!(
        CAMBIUM_SHEET.contains(".radio { color: var(--turnstone-radio-text, var(--tabard-color-text, rgb(220, 226, 238)))"),
        "the shared dark sheet gives controls an explicit readable foreground"
    );
}

#[test]
fn shared_canonical_roles_and_authored_rules_reach_the_retained_chrome_cascade() {
    let mut dom = ScriptedDom::new();
    let document = dom.document();
    dom.set_inner_html(
        document,
        "<html><body><div class='omni'><div class='omni-input'>Address</div></div></body></html>",
    );
    let omni = taproot::matching_estimated_fixture(&dom, &taproot::Selector::class("omni"))[0];
    let mut retained = RetainedLayout::new();
    let registry = tabard::theme::registry::ThemeRegistry::default();
    let mut observed = Vec::new();
    for mode in [
        tabard::theme::registry::Mode::Light,
        tabard::theme::registry::Mode::Dark,
        tabard::theme::registry::Mode::HcLight,
        tabard::theme::registry::Mode::HcDark,
    ] {
        let resolved = tabard::resolve_theme_choice(
            &registry,
            &tabard::theme::choice::ThemeChoice::new("theme:default", Some(mode)),
        )
        .unwrap();
        let tabard::ThemePresentation::Derived(palette) = &resolved.presentation else {
            panic!("canonical palette")
        };
        let expected = format!(
            "rgb({}, {}, {})",
            palette.palette.bg.r, palette.palette.bg.g, palette.palette.bg.b
        );
        let appearance = crate::shell_services::AppearanceConfig {
            theme_presentation: Some(resolved.presentation),
            ..Default::default()
        };
        let _ = retained.scene(&mut dom, &chrome_sheet(&appearance), 800, 600);
        let actual = retained
            .snapshot
            .as_ref()
            .unwrap()
            .styles()
            .computed_style(omni, "background-color")
            .unwrap();
        assert_eq!(actual.replace(' ', ""), expected.replace(' ', ""));
        observed.push(actual);
    }
    for (index, color) in observed.iter().enumerate() {
        assert!(
            !observed[..index].contains(color),
            "four canonical modes have distinct actual backgrounds"
        );
    }
    let appearance = crate::shell_services::AppearanceConfig {
            theme_presentation: Some(tabard::ThemePresentation::AuthoredStylesheet(vec![":root { --tabard-color-bg: rgb(17, 34, 51); } .omni { border-color: rgb(61, 71, 81); }".into()])), ..Default::default()
        };
    let _ = retained.scene(&mut dom, &chrome_sheet(&appearance), 800, 600);
    let styles = retained.snapshot.as_ref().unwrap().styles();
    assert_eq!(
        styles
            .computed_style(omni, "background-color")
            .unwrap()
            .replace(' ', ""),
        "rgb(17,34,51)"
    );
    assert_eq!(
        styles
            .computed_style(omni, "border-top-color")
            .unwrap()
            .replace(' ', ""),
        "rgb(61,71,81)"
    );
}

#[test]
fn chrome_absolute_siblings_all_paint() {
    let count = |style: &str, nested: bool| {
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        let el = dom.create_element(qual("div"));
        dom.set_attribute(el, qual("class"), "omni");
        dom.set_attribute(el, qual("style"), style);
        if nested {
            let inner = dom.create_element(qual("div"));
            dom.set_attribute(inner, qual("class"), "omni-input");
            let t = dom.create_text("hello");
            dom.append_child(inner, t);
            dom.append_child(el, inner);
        } else {
            let t = dom.create_text("hello");
            dom.append_child(el, t);
        }
        dom.append_child(root, el);
        livery_paint_list(&dom, CHROME_SHEET, 1024, 600)
            .commands()
            .len()
    };
    let two_absolutes = {
        let mut dom = ScriptedDom::new();
        let root = dom.document();
        let chip = dom.create_element(qual("div"));
        dom.set_attribute(chip, qual("class"), "whereami");
        dom.set_attribute(chip, qual("style"), "transform: translate(12px, 566px);");
        let t = dom.create_text("alpha");
        dom.append_child(chip, t);
        dom.append_child(root, chip);
        let card = dom.create_element(qual("div"));
        dom.set_attribute(card, qual("class"), "omni");
        dom.set_attribute(
            card,
            qual("style"),
            "transform: translate(232px, 96px); width: 560px;",
        );
        let inner = dom.create_element(qual("div"));
        dom.set_attribute(inner, qual("class"), "omni-input");
        let t2 = dom.create_text("hello");
        dom.append_child(inner, t2);
        dom.append_child(card, inner);
        dom.append_child(root, card);
        livery_paint_list(&dom, CHROME_SHEET, 1024, 600)
            .commands()
            .len()
    };
    let chip_alone = count("transform: translate(232px, 96px); width: 560px;", false);
    let card_alone = count("transform: translate(232px, 96px); width: 560px;", true);
    assert!(
        two_absolutes > card_alone.max(chip_alone),
        "two absolute siblings must paint more than either alone \
             (chip={chip_alone} card={card_alone} together={two_absolutes}); \
             the second sibling's subtree is being dropped"
    );
}

#[test]
fn caret_editing_is_char_boundary_safe() {
    use cambium::{CaretMove, TextCommand};
    let mut s = OmnibarState {
        open: true,
        ..Default::default()
    };
    let step = |movement| TextCommand::Move {
        movement,
        extend: false,
    };
    s.edit(TextCommand::Insert("mère".into()));
    assert_eq!(s.input.caret_position().byte, s.text().len());
    for _ in 0..3 {
        s.edit(step(CaretMove::GraphemeLeft));
    }
    assert!(s.edit(TextCommand::Backspace), "removes the char before the caret");
    assert_eq!(s.text(), "ère");
    assert!(s.edit(TextCommand::Delete), "removes the multibyte char after");
    assert_eq!(s.text(), "re");
    s.edit(step(CaretMove::LineEnd));
    s.edit(TextCommand::Insert("x".into()));
    s.edit(step(CaretMove::LineHome));
    s.edit(TextCommand::Insert("t".into()));
    assert_eq!(s.text(), "trex");
    s.edit(step(CaretMove::LineHome));
    assert!(!s.edit(TextCommand::Backspace), "backspace at the line start is a no-op");
    s.edit(step(CaretMove::LineEnd));
    assert!(!s.edit(TextCommand::Delete), "delete at the line end is a no-op");
    assert!(s.edit(TextCommand::Undo), "typing can be taken back");
    assert_eq!(s.text(), "rex");
}

#[test]
fn address_normalization_recognizes_hosts_and_schemes() {
    assert_eq!(
        normalize_address("example.com").as_deref(),
        Some("https://example.com")
    );
    assert_eq!(
        normalize_address("gemini://x.y").as_deref(),
        Some("gemini://x.y")
    );
    assert_eq!(normalize_address("meerkats are great"), None);
    assert_eq!(normalize_address("nodots"), None);
}

#[test]
fn empty_and_command_texts_suggest_hints() {
    let canvas = Canvas::new();
    let mut state = OmnibarState {
        open: true,
        ..Default::default()
    };
    recompute_suggestions(&mut state, &canvas, &[]);
    assert!(matches!(state.suggestions[0], Suggestion::Hint(_)));
    state.set_text(">set");
    recompute_suggestions(&mut state, &canvas, &[]);
    assert!(matches!(state.suggestions[0], Suggestion::Hint(_)));
}

#[test]
fn changed_certificate_prompt_exposes_both_complete_fingerprints() {
    let canvas = Canvas::new();
    let pinned = "11".repeat(32);
    let seen = "22".repeat(32);
    let mut state = OmnibarState {
        open: true,
        mode: OmnibarMode::GeminiTrust(GeminiTrustPrompt {
            node: Uuid::new_v4(),
            requested_url: "gemini://capsule.test/start".into(),
            fetch_url: "gemini://capsule.test/private".into(),
            target: "capsule.test".into(),
            pinned: pinned.clone(),
            seen: seen.clone(),
        }),
        ..Default::default()
    };

    recompute_suggestions(&mut state, &canvas, &[]);
    assert_eq!(state.suggestions.len(), 4);
    assert!(state.suggestions.iter().any(
        |row| matches!(row, Suggestion::Prompt(text) if text == &format!("Pinned: {pinned}"))
    ));
    assert!(state.suggestions.iter().any(
        |row| matches!(row, Suggestion::Prompt(text) if text == &format!("Presented: {seen}"))
    ));
}

#[test]
fn actions_lane_filters_the_catalog_it_is_given() {
    let canvas = Canvas::new();
    let catalog: Vec<(String, crate::action::Action)> = crate::action::palette_actions();
    let mut state = OmnibarState {
        open: true,
        input: cambium::TextInput::new(">re"),
        ..Default::default()
    };
    recompute_suggestions(&mut state, &canvas, &catalog);
    assert!(
        state
            .suggestions
            .iter()
            .any(|s| matches!(s, Suggestion::Act { label, .. } if *label == "Reseed layout")),
        "`>re` must surface Reseed layout: {:?}",
        state.suggestions
    );
    assert!(
        !state
            .suggestions
            .iter()
            .any(|s| matches!(s, Suggestion::Act { label, .. } if *label == "Save session")),
        "`>re` must filter out non-matching actions"
    );
    state.set_text(">");
    recompute_suggestions(&mut state, &canvas, &catalog);
    assert_eq!(
        state.suggestions.len(),
        catalog.len().min(MAX_NODE_MATCHES + 1),
        "the whole catalog, capped at the configured rows"
    );
}

#[test]
fn find_lane_matches_existing_nodes_before_go() {
    let mut canvas = Canvas::new();
    canvas.visit("https://example.com/meerkats");
    let mut state = OmnibarState {
        open: true,
        input: cambium::TextInput::new("example"),
        ..Default::default()
    };
    recompute_suggestions(&mut state, &canvas, &[]);
    assert!(
        matches!(&state.suggestions[0], Suggestion::Node { url, .. } if url.contains("example.com")),
        "an existing node outranks everything: {:?}",
        state.suggestions
    );
}
