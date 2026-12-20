use std::time::Duration;

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

fn clock() -> Duration {
    Duration::from_secs_f64(performance_now().max(0.0) / 1000.0)
}

#[wasm_bindgen]
pub struct PhysicsWorker(seiche::PhysicsWorker);

impl Default for PhysicsWorker {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl PhysicsWorker {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        console_error_panic_hook::set_once();
        Self(seiche::PhysicsWorker::new(clock))
    }

    pub fn receive(&mut self, bytes: &[u8]) -> Result<Option<Vec<u8>>, JsError> {
        let replies = self
            .0
            .receive(bytes)
            .map_err(|error| JsError::new(&error.to_string()))?;
        Ok(replies.into_iter().next())
    }

    pub fn interval(&mut self) -> Option<Vec<u8>> {
        self.0.interval()
    }

    pub fn is_busy(&self) -> bool {
        self.0.is_busy()
    }
}
