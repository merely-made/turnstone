//! Both a guest and an author can receive signed lists in a key card.
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CARD_EXTENSION: &str = "keycard";
pub(crate) const VERSION: u16 = 1;
const MAX_CARD_BYTES: u64 = 1024 * 1024;

/// One person's signed documents, which list a key for each of their devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyCard {
    pub(crate) version: u16,
    pub(crate) persona: String,
    pub(crate) devices: Vec<String>,
}

impl KeyCard {
    pub fn documents(&self) -> (&str, &[String]) {
        (&self.persona, &self.devices)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let length = std::fs::metadata(path).map_err(|error| error.to_string())?;
        if length.len() > MAX_CARD_BYTES {
            return Err("That file is too large to be a key card".into());
        }
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let card: Self =
            serde_json::from_slice(&bytes).map_err(|_| "That file isn't a key card")?;
        if card.version != VERSION {
            return Err("That key card is from a different version of Turnstone".into());
        }
        Ok(card)
    }
}
