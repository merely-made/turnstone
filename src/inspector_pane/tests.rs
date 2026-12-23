use super::*;
use crate::action::Action;
use layout_dom_api::LayoutDom;
fn content_lines(pane: &InspectorPane) -> Vec<String> {
    pane.runner
        .state()
        .sections
        .iter()
        .filter(|section| section.title == "Content")
        .flat_map(|section| {
            section
                .rows
                .iter()
                .map(|(key, value)| format!("{key}: {value}"))
        })
        .collect()
}

struct AddedDocumentEngine;

impl inker::SessionEngine<netrender::Scene> for AddedDocumentEngine {
    fn engine_id(&self) -> &str {
        "example.document"
    }

    fn spawn(
        &self,
        _: &inker::SessionSpawnRequest,
    ) -> Result<Box<dyn inker::DocumentSession<netrender::Scene>>, inker::SessionError> {
        Err(inker::SessionError::SpawnFailed(
            "inventory fixture does not spawn".into(),
        ))
    }
}

#[path = "tests/engine_inventory_saved_unknown_is_selected_disabled_and_cases.rs"]
mod engine_inventory_saved_unknown_is_selected_disabled_and_cases;
#[path = "tests/synced_sections_reach_the_dom_cases.rs"]
mod synced_sections_reach_the_dom_cases;
#[path = "tests/record_action_input.rs"]
mod record_action_input;
#[path = "tests/linked_pages.rs"]
mod linked_pages;
