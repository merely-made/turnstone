//! Shared named script and bounded, compile-only draft validation.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Script {
    pub id: String,
    pub name: String,
    pub grants: String,
    pub source: String,
}

impl Script {
    pub fn new() -> Self {
        Self {
            id: format!("personal-{}:run", uuid::Uuid::new_v4().simple()),
            name: String::new(),
            grants: String::new(),
            source: String::new(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.source.trim().is_empty() {
            return Err("Supply a name and Lua source".into());
        }
        if self.source.len() > 65536 {
            return Err("Script exceeds 64 KiB".into());
        }
        didgeridoo::Lua::empty().enter(|ctx| {
            didgeridoo::Closure::load(ctx, Some("button"), self.source.as_bytes())
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }
}
