//! Shared named script and bounded, compile-only draft validation.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Script {
    pub id: String,
    pub name: String,
    pub grants: String,
    pub source: String,
}

// The Lua pack ABI carries JSON as bytes. Keep the adapter local to
// commands granting the typed operation. Preserve arity (including extras).
const NUMBER_INPUT: &str = concat!(
    "local emit_command = command; local function command(id, value, ...) ",
    "if id == 'page:zoom-set' then value = value .. '' end ",
    "return emit_command(id, value, ...) end\n"
);

impl Script {
    pub fn program(&self) -> String {
        if self
            .grants
            .split_whitespace()
            .any(|id| id == crate::controls::page_zoom::SET)
        {
            format!("{NUMBER_INPUT}{}", self.source)
        } else {
            self.source.clone()
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn authored(source: String) -> String {
        source
            .strip_prefix(NUMBER_INPUT)
            .map(str::to_owned)
            .unwrap_or(source)
    }
    pub fn offer_zoom(catalog: &mut cambium::CommandSet) {
        use crate::controls::{operations, page_zoom::SET};
        let declaration = operations::definition(SET).expect("typed zoom declaration");
        catalog.register(cambium::Command::new(
            SET,
            &declaration.label,
            "Reading",
            cambium::EffectClass::Curation,
        ));
    }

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
            didgeridoo::Closure::load(ctx, Some("button"), self.program().as_bytes())
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }
}
