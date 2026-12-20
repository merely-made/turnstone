use super::*;

impl TriggerContext {
    pub fn is_empty(&self) -> bool {
        self.woken_by.is_empty()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{\"woken_by\":[]}".to_string())
    }
}
