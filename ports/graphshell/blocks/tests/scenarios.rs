const PANE: &str = include_str!("../../src/block_pane.rs");
const SCENARIOS: [(&str, &str); 4] = [
    ("notation_readings", include_str!("../../web/scenarios/notation_readings.scn")),
    ("notation_readings_reopen", include_str!("../../web/scenarios/notation_readings_reopen.scn")),
    ("notation_tempo", include_str!("../../web/scenarios/notation_tempo.scn")),
    ("editable_bar_blocks", include_str!("../../web/scenarios/editable_bar_blocks.scn")),
];

#[test]
fn the_notation_scenarios_parse() {
    for (name, text) in SCENARIOS {
        taproot::Scenario::parse(text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
}

#[test]
fn every_control_class_and_probe_a_scenario_names_exists_in_the_pane() {
    let dynamic = ["blocks-view-", "blocks-command-", "blocks-guest-event-", "blocks-select-", "blocks-change-"];
    for (name, text) in SCENARIOS {
        for line in text.lines() {
            for word in line.split_whitespace() {
                if let Some(class) = word.strip_prefix('.').filter(|w| w.starts_with("blocks-")) {
                    let known = PANE.contains(&format!("\"{class}\""))
                        || PANE.contains(&format!("\"{class} "))
                        || dynamic.iter().any(|p| class.starts_with(p) && PANE.contains(&format!("\"{p}")))
                        || dynamic.iter().any(|p| class.starts_with(p) && PANE.contains(&format!("{p}{{")));
                    assert!(known, "{name}: `.{class}` is not a control of the block pane");
                }
                if line.starts_with("assert snap blocks-") && word.starts_with("blocks-") {
                    assert!(PANE.contains(&format!("\"{word}\"")), "{name}: probe {word} is not published");
                }
            }
        }
    }
}

#[test]
fn the_scenarios_open_with_the_reviewed_adapter_installed() {
    for (name, text) in SCENARIOS {
        if text.contains("blocks-insert-example") || text.contains("blocks-command-") {
            assert!(
                text.contains("assert snap blocks-adapters == metre,progression"),
                "{name} must assert the guest is installed"
            );
        }
    }
}

#[test]
fn guest_text_is_drawn_in_its_role_colour_not_an_inherited_one() {
    let overlay = PANE.split("for text in leaf.texts()").nth(1).expect("the pane draws text runs");
    let overlay = &overlay[..overlay.find("source_revision").expect("end of the text overlay")];
    assert!(overlay.contains("color:{}") && overlay.contains("text.css_colour()"), "{overlay}");
}

#[test]
fn a_disabled_toolbar_command_is_drawn_dimmed_like_a_disabled_workspace_button() {
    assert!(
        PANE.contains(".blocks-toolbar button[aria-disabled=true]"),
        "the toolbar's disabled commands need the dimmed style"
    );
}
