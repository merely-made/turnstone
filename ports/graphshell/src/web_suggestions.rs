use cartography::canvas::Canvas;
use cartography::canvas::controls::CanvasCommand;
use scenograph::suggestion::SuggestionSettings;

pub(crate) const SUGGESTIONS_STORAGE_KEY: &str = "graphshell.suggestions";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

pub(crate) fn load() -> SuggestionSettings {
    let defaults = SuggestionSettings::for_host("graphshell");
    let saved = storage()
        .and_then(|store| store.get_item(SUGGESTIONS_STORAGE_KEY).ok().flatten())
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
    let Some(serde_json::Value::Object(saved)) = saved else {
        return defaults;
    };
    let mut merged = serde_json::to_value(&defaults).expect("settings serialize");
    if let serde_json::Value::Object(fields) = &mut merged {
        fields.extend(saved);
    }
    serde_json::from_value(merged).unwrap_or(defaults)
}

pub(crate) fn save(settings: &SuggestionSettings) {
    if let (Some(store), Ok(json)) = (storage(), serde_json::to_string(settings)) {
        let _ = store.set_item(SUGGESTIONS_STORAGE_KEY, &json);
    }
}

pub(crate) fn after_command(command: CanvasCommand, canvas: &Canvas) {
    if command == CanvasCommand::ToggleSuggestions {
        save(canvas.suggestion_settings());
    }
}
