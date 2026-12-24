use mere_records::keyed::{Merging, Records, Sides};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const SESSION: &str = "session";
pub const BIN: &str = "bin";
pub const CLIP: &str = "clip";
pub const SOURCE: &str = "source";

const MAX_NAME_BYTES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub created_at_ms: u64,
    pub changed_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removed {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub changed_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facets: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub changed_at_ms: u64,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub hash: String,
    pub reference: Value,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Browsing;

impl Merging for Browsing {
    fn validate(&self, records: &Records) -> Result<(), String> {
        validate(records)
    }

    fn both_changed(&self, _: &str, sides: Sides<'_>) -> Option<Option<Value>> {
        Some(sides.latest(|record| record.get("changed_at_ms")?.as_u64()))
    }
}

pub fn validate(records: &Records) -> Result<(), String> {
    for (key, body) in &records.0 {
        let (kind, id) = key.split_once('/').unwrap_or((key, ""));
        match kind {
            SESSION if id.is_empty() => {
                let session: Session = read(key, body)?;
                if session.name.is_some_and(|name| name.len() > MAX_NAME_BYTES) {
                    return Err("the session's name is too long".into());
                }
            },
            BIN => {
                let removed: Removed = read(key, body)?;
                let id = id.parse::<Uuid>().map_err(|e| format!("{key}: {e}"))?;
                if format!("{BIN}/{id}") != *key {
                    return Err(format!("{key} is not in its canonical form"));
                }
                let device_only = |facets: &Value| {
                    crate::DEVICE_FACETS
                        .iter()
                        .any(|facet| facets.get(facet).is_some())
                };
                if removed.facets.as_ref().is_some_and(device_only) {
                    return Err(format!(
                        "{key} holds something that stays on its own device"
                    ));
                }
            },
            CLIP | SOURCE => {
                let kept: Kept = read(key, body)?;
                if hash(id).is_none() || kept.parts.is_empty() {
                    return Err(format!("{key} names no saved content"));
                }
                for part in &kept.parts {
                    check(part).map_err(|reason| format!("{key}: {reason}"))?;
                }
            },
            _ => {},
        }
    }
    Ok(())
}

fn read<T: DeserializeOwned>(key: &str, body: &Value) -> Result<T, String> {
    T::deserialize(body).map_err(|error| format!("{key}: {error}"))
}

fn check(part: &Part) -> Result<(), String> {
    let wanted = hash(&part.hash).ok_or("a part has no content hash")?;
    let content = part.reference.get("content");
    let content = content.and_then(|content| <[u8; 32]>::deserialize(content).ok());
    if content == Some(wanted) {
        Ok(())
    } else {
        Err("a part refers to other content".into())
    }
}

fn hash(text: &str) -> Option<[u8; 32]> {
    let lower = text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if text.len() != 64 || !lower {
        return None;
    }
    let mut hash = [0; 32];
    for (byte, at) in hash.iter_mut().zip((0..64).step_by(2)) {
        *byte = u8::from_str_radix(&text[at..at + 2], 16).ok()?;
    }
    Some(hash)
}
