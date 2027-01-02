use muniment::Backend;
use uuid::Uuid;

use super::shapes::StoredShapes;

const KEY: &str = "validation-reports-v1.json";

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct History {
    pub selected: Option<Uuid>,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub live_shapes: Option<StoredShapes>,
    #[serde(default)]
    pub live: Option<Uuid>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub id: Uuid,
    pub session: Uuid,
    pub cursor: u64,
    pub digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shapes: Option<StoredShapes>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<super::original::Index>,
}

impl Entry {
    pub async fn inputs<B: Backend>(
        &self,
        reader: &mut super::pages::Reader<'_, B>,
    ) -> Result<StoredShapes, String> {
        if let Some(saved) = &self.original {
            let data: Vec<u8> = reader.get(&saved.inputs).await?;
            serde_json::from_slice(&data).map_err(|e| e.to_string())
        } else {
            self.shapes
                .clone()
                .ok_or_else(|| "Missing saved validation inputs.".into())
        }
    }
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
        if history.entries.iter().any(|entry| {
            !ids.insert(entry.id)
                || entry.shapes.is_some() == entry.original.is_some()
                || entry
                    .original
                    .as_ref()
                    .is_some_and(|o| o.execution.id != entry.id)
        }) || history.live.is_some_and(|id| !ids.contains(&id))
            || history.selected.is_some_and(|id| !ids.contains(&id))
        {
            return Err("The saved validation history has an invalid selection.".into());
        }
        Ok(history)
    }

    pub async fn live_inputs<B: Backend>(
        &self,
        reader: &mut super::pages::Reader<'_, B>,
    ) -> Result<StoredShapes, String> {
        if let Some(id) = self.live {
            return self.entry(id)?.inputs(reader).await;
        }
        self.live_shapes
            .clone()
            .ok_or_else(|| "This kept source has no saved validation.".into())
    }
    pub fn choices(&self) -> Vec<crate::swatch_pane::validation::RevisionChoice> {
        self.entries
            .iter()
            .map(|entry| crate::swatch_pane::validation::RevisionChoice {
                id: entry.id,
                cursor: entry.cursor,
                shapes: match &entry.original {
                    Some(index) => format!("{} · {}", index.label, index.execution.clock),
                    None => format!(
                        "Saved inputs only · {}",
                        entry
                            .shapes
                            .as_ref()
                            .map(StoredShapes::label)
                            .unwrap_or_default()
                    ),
                },
            })
            .collect()
    }

    pub async fn commit<B: Backend>(
        &self,
        backend: &B,
        parts: &super::pages::Parts,
        limits: &super::StorageLimits,
    ) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if bytes.len() > limits.operation_read.max_value_bytes {
            return Err("The saved validation history exceeds its storage limit.".into());
        }
        parts.store(backend, bytes, KEY, self, limits).await
    }

    pub async fn save<B: Backend>(&self, backend: &B, limit: usize) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        if bytes.len() > limit {
            return Err("The saved validation history exceeds its storage limit.".into());
        }
        backend
            .put(KEY, &bytes)
            .await
            .map_err(|error| error.to_string())
    }

    pub fn entry(&self, id: Uuid) -> Result<&Entry, String> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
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
            live_shapes: Some(StoredShapes::Turtle {
                greatest: false,
                text: "old".into(),
                base: "file:///old.ttl".into(),
            }),
            ..History::default()
        };
        pollster::block_on(history.save(&backend, 4096)).unwrap();
        let before = pollster::block_on(backend.get(KEY)).unwrap().unwrap();
        history.live_shapes = Some(StoredShapes::Turtle {
            greatest: false,
            text: "new".into(),
            base: "file:///new.ttl".into(),
        });
        assert!(pollster::block_on(history.save(&backend, 1)).is_err());
        assert_eq!(
            pollster::block_on(backend.get(KEY)).unwrap().unwrap(),
            before
        );
    }
}
