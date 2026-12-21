use super::mount_selected;
use turnstone::application::{Application, DEFAULT_ENTRY, STOCK, Selection};
use wasm_bindgen::prelude::*;
use web_sys::Element;

fn select(source: Option<String>) -> Result<Selection, JsValue> {
    Selection::host(source.as_deref().unwrap_or(STOCK))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub fn inspect_turnstone(source: Option<String>, entry: Option<String>) -> Result<String, JsValue> {
    Ok(select(source)?.inspect(entry.as_deref().unwrap_or(DEFAULT_ENTRY)))
}

#[wasm_bindgen]
pub struct TurnstoneHost {
    project: Application,
    launched: bool,
}

#[wasm_bindgen]
impl TurnstoneHost {
    #[wasm_bindgen(constructor)]
    pub fn new(source: Option<String>, entry: Option<String>) -> Result<Self, JsValue> {
        let selection = select(source)?;
        let entry = entry.as_deref().unwrap_or(DEFAULT_ENTRY);
        let project = selection
            .prepare(entry)
            .map_err(|error| JsValue::from_str(&format!("entry {entry}: {error}")))?;
        Ok(Self {
            project,
            launched: false,
        })
    }

    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.project.id().to_owned()
    }

    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> String {
        self.project.revision().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn entry(&self) -> String {
        self.project.entry_name().to_owned()
    }

    #[wasm_bindgen(getter)]
    pub fn unavailable_tools(&self) -> String {
        self.project
            .missing_tools()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub async fn reconcile_pane(&self, profile: String, saved: String) -> Result<(), JsValue> {
        if self.launched {
            return Err(JsValue::from_str("The workspace is already mounted"));
        }
        super::detach::reconcile(&self.project, &profile, &saved)
            .await
            .map_err(|error| JsValue::from_str(&error))
    }

    pub fn mount(&mut self, root: Element) -> Result<(), JsValue> {
        if !root.has_attribute("data-turnstone") {
            return Err(JsValue::from_str("Turnstone needs an application mount"));
        }
        if !self.launched {
            self.project
                .launch("")
                .map_err(|error| JsValue::from_str(&error.to_string()))?;
            self.launched = true;
        }
        mount_selected(root, Some(self.project.clone()))
    }
}
