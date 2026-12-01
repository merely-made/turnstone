// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Sealed, per-capture choices for reports and their original shape inputs.

use muniment::Backend;
use uuid::Uuid;

use super::shapes::StoredShapes;

const KEY: &str = "validation-reports-v1.json";

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct History {
    pub selected: Option<Uuid>,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub live_shapes: Option<StoredShapes>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub id: Uuid,
    pub session: Uuid,
    pub cursor: u64,
    pub digest: String,
    pub shapes: StoredShapes,
}

impl Entry {
    pub fn matches(&self, revision: &pandect::GraphRevision) -> bool {
        self.session == revision.session.0
            && self.cursor == revision.cursor.0
            && self.digest == revision.digest
    }
}

impl History {
    pub async fn load<B: Backend>(backend: &B, limit: usize) -> Result<Self, String> {
        let Some(bytes) = backend.get(KEY).await.map_err(|error| error.to_string())? else {
            return Ok(Self::default());
        };
        if bytes.len() > limit {
            return Err("The saved validation history exceeds its read limit.".into());
        }
        let history: Self = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let mut ids = std::collections::HashSet::new();
        if history.entries.iter().any(|entry| !ids.insert(entry.id))
            || history.selected.is_some_and(|id| !ids.contains(&id))
        {
            return Err("The saved validation history has an invalid selection.".into());
        }
        Ok(history)
    }

    pub async fn save<B: Backend>(&self, backend: &B, limit: usize) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        if bytes.len() > limit {
            return Err("The saved validation history exceeds its storage limit.".into());
        }
        backend.put(KEY, &bytes).await.map_err(|error| error.to_string())
    }

    pub fn entry(&self, id: Uuid) -> Result<&Entry, String> {
        self.entries.iter().find(|entry| entry.id == id)
            .ok_or_else(|| "The saved validation revision is unavailable.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_history_write_does_not_replace_the_live_shapes() {
        let root = tempfile::tempdir().unwrap();
        let backend = muniment::DirectoryBackend::open(root.path()).unwrap();
        let mut history = History {
            live_shapes: Some(StoredShapes::Turtle { text: "old".into(), base: "file:///old.ttl".into() }),
            ..History::default()
        };
        pollster::block_on(history.save(&backend, 4096)).unwrap();
        let before = pollster::block_on(backend.get(KEY)).unwrap().unwrap();
        history.live_shapes = Some(StoredShapes::Turtle { text: "new".into(), base: "file:///new.ttl".into() });
        assert!(pollster::block_on(history.save(&backend, 1)).is_err());
        assert_eq!(pollster::block_on(backend.get(KEY)).unwrap().unwrap(), before);
    }
}
