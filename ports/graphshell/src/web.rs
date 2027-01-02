#![cfg(target_arch = "wasm32")]

mod web_appearance;
#[cfg(feature = "product")]
mod web_capture;
#[cfg(feature = "product")]
mod web_follower_edit;
#[cfg(feature = "product")]
mod web_command_catalog;
mod web_dataset;
mod web_graphs;
mod web_memory;
mod web_period_worker;
mod web_physics_worker;
#[cfg(feature = "product")]
mod web_practice;
#[cfg(feature = "remote")]
mod web_rtc_link;
#[cfg(feature = "remote")]
mod web_query;
mod web_scenario;
#[cfg(feature = "product")]
mod web_share;
mod web_speed;
mod web_suggestions;
mod web_timing;
mod web_tree;
#[cfg(feature = "product")]
#[path = "web_controls.rs"]
mod controls;

#[cfg(feature = "product")]
use graphshell::browser_storage::{StoragePersistence, decide};
use wasm_bindgen::prelude::*;
#[cfg(feature = "product")]
use wasm_bindgen_futures::JsFuture;
use web_sys::{Document, Window};

#[global_allocator]
static MEMORY: web_memory::SteppedMemory = web_memory::SteppedMemory::new();

#[cfg(feature = "product")]
const PERSIST_ANSWER_MS: i32 = 1_500;

#[cfg(feature = "product")]
async fn answered_within(promise: js_sys::Promise, ms: i32) -> Option<Result<JsValue, JsValue>> {
    let unanswered = JsValue::from_str("graphshell.unanswered");
    let marker = unanswered.clone();
    let timer = js_sys::Promise::new(&mut |resolve, _| {
        if let Ok(window) = window() {
            let _ =
                window.set_timeout_with_callback_and_timeout_and_arguments_1(&resolve, ms, &marker);
        }
    });
    let raced = js_sys::Promise::race(&js_sys::Array::of2(&promise, &timer));
    match JsFuture::from(raced).await {
        Ok(value) if value == unanswered => None,
        answer => Some(answer),
    }
}

#[cfg(feature = "product")]
async fn resolve_storage_persistence() -> StoragePersistence {
    let Ok(window) = window() else {
        return StoragePersistence::Unknown("browser window is unavailable".to_string());
    };
    let manager = window.navigator().storage();
    let persisted = match manager.persisted() {
        Ok(promise) => match JsFuture::from(promise).await {
            Ok(value) => value
                .as_bool()
                .ok_or_else(|| "persisted() did not answer with a boolean".to_string()),
            Err(error) => Err(format!("persisted() failed: {error:?}")),
        },
        Err(error) => Err(format!("storage persistence is unavailable: {error:?}")),
    };
    let requested = if matches!(persisted, Ok(false)) {
        match manager.persist() {
            Ok(promise) => match answered_within(promise, PERSIST_ANSWER_MS).await {
                Some(Ok(value)) => value
                    .as_bool()
                    .ok_or_else(|| "persist() did not answer with a boolean".to_string()),
                Some(Err(error)) => Err(format!("persist() failed: {error:?}")),
                None => Err("the browser has not answered the persistence request".to_string()),
            },
            Err(error) => Err(format!("persist() is unavailable: {error:?}")),
        }
    } else {
        Ok(false)
    };
    decide(persisted, move || requested)
}

fn window() -> Result<Window, String> {
    web_sys::window().ok_or_else(|| "browser window is unavailable".to_string())
}

fn document() -> Result<Document, String> {
    window()?
        .document()
        .ok_or_else(|| "browser document is unavailable".to_string())
}

#[wasm_bindgen(start)]
pub fn start() {
    cambium_genet_web_host::run_static_constructors_once();
    console_error_panic_hook::set_once();
}

#[cfg(all(feature = "dynamics-receipt", feature = "physics-engine"))]
#[wasm_bindgen]
pub fn projection_dynamics_receipt(bound: u32) -> Result<String, JsValue> {
    graphshell::projection_dynamics_receipt::catalog_receipt(bound)
        .map_err(|e| JsValue::from_str(&e))
}

#[cfg(all(feature = "dynamics-receipt", feature = "physics-engine"))]
#[wasm_bindgen]
pub fn projection_coordinates_receipt(bound: u32) -> Result<String, JsValue> {
    graphshell::projection_dynamics_receipt::catalog_receipt_for(bound, "geographic")
        .map_err(|e| JsValue::from_str(&e))
}

#[cfg(feature = "remote")]
#[wasm_bindgen]
pub fn connect_remote(signal_url: String, invite: Option<String>) -> Result<(), JsValue> {
    if let Err(error) = web_tree::connect_remote(signal_url, invite) {
        web_sys::console::warn_1(&error.into());
    }
    Ok(())
}

#[cfg(feature = "remote")]
#[wasm_bindgen]
pub fn query_remote(signal_url: String, invite: Option<String>, query: String) -> Result<(), JsValue> {
    web_query::start(signal_url, invite, query).map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn run_scenario(text: &str) -> Result<(), JsValue> {
    web_tree::run(text).map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn mount(root: web_sys::Element) -> Result<(), JsValue> {
    web_tree::mount_tree(root)
}

#[wasm_bindgen]
pub fn validate_scenario(text: &str) -> Result<(), JsValue> {
    if cfg!(feature = "without-scenarios") {
        return Err(JsValue::from_str("this viewer was built without scenarios"));
    }
    taproot::Scenario::parse(text)
        .map(|_| ())
        .map_err(|error| JsValue::from_str(&error.to_string()))
}
