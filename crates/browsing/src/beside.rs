use std::collections::BTreeMap;

use kernel::graph::Graph;
use mere_records::keyed::Records;
use serde_json::Value;
use uuid::Uuid;

use crate::records::{BIN, CLIP, Kept, Removed, SESSION, SOURCE, Session};
use crate::{DEVICE_FACETS, MAX_VALUE_BYTES, VOCABULARY, size};

pub type Bin = BTreeMap<Uuid, Removed>;

pub struct Beside {
    pub session: Session,
    pub bin: Option<Bin>,
    pub clips: BTreeMap<String, Kept>,
    pub sources: BTreeMap<String, Kept>,
}

impl From<Session> for Beside {
    fn from(session: Session) -> Self {
        Self {
            session,
            bin: None,
            clips: BTreeMap::new(),
            sources: BTreeMap::new(),
        }
    }
}

fn body(value: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

fn sharable(mut removed: Removed) -> Removed {
    if let Some(Value::Object(facets)) = &mut removed.facets {
        facets.retain(|facet, value| {
            !DEVICE_FACETS.contains(&facet.as_str()) && size(value) <= MAX_VALUE_BYTES / 4
        });
    }
    if removed
        .facets
        .as_ref()
        .is_some_and(|facets| size(facets) > MAX_VALUE_BYTES / 2)
    {
        removed.facets = None;
    }
    removed
}

impl Beside {
    pub(crate) fn onto(self, records: &mut Records) -> Result<(), String> {
        records.0.insert(SESSION.into(), body(self.session)?);
        if let Some(bin) = self.bin {
            let prefix = format!("{BIN}/");
            let held: BTreeMap<_, _> = records
                .0
                .extract_if(.., |key, _| key.starts_with(&prefix))
                .collect();
            for (page, removed) in bin {
                let key = format!("{prefix}{page}");
                let same = |held: &&Value| {
                    held.get("changed_at_ms").and_then(Value::as_u64) == Some(removed.changed_at_ms)
                };
                let kept = held.get(&key).filter(same).cloned();
                let kept = kept.map_or_else(|| body(sharable(removed)), Ok)?;
                records.0.insert(key, kept);
            }
        }
        for (kind, held) in [(CLIP, self.clips), (SOURCE, self.sources)] {
            for (id, kept) in held {
                let named = records.0.entry(format!("{kind}/{id}"));
                named.or_insert(body(kept)?);
            }
        }
        Ok(())
    }
}

fn under<T: serde::de::DeserializeOwned>(
    graph: &Graph,
    kind: &str,
) -> Result<BTreeMap<String, T>, String> {
    let prefix = format!("{kind}/");
    let records = VOCABULARY.read(graph)?;
    let held = records.0.iter().filter_map(|(key, body)| {
        let id = key.strip_prefix(&prefix)?;
        Some((id, body))
    });
    held.map(|(id, body)| {
        let read = T::deserialize(body).map_err(|error| format!("{kind}/{id}: {error}"))?;
        Ok((id.to_owned(), read))
    })
    .collect()
}

pub fn bin(graph: &Graph) -> Result<Bin, String> {
    under(graph, BIN)?
        .into_iter()
        .map(|(id, removed)| Ok((id.parse().map_err(|e| format!("{id}: {e}"))?, removed)))
        .collect()
}

pub fn clips(graph: &Graph) -> Result<BTreeMap<String, Kept>, String> {
    under(graph, CLIP)
}

pub fn sources(graph: &Graph) -> Result<BTreeMap<String, Kept>, String> {
    under(graph, SOURCE)
}

pub fn with_kept(sent: &Graph, now: &Graph) -> Result<Graph, String> {
    let prefix = format!("{BIN}/");
    let own = |key: &str| key == SESSION || key.starts_with(&prefix);
    let mut records = VOCABULARY.read(sent)?;
    records.0.retain(|key, _| own(key));
    let theirs = VOCABULARY.read(now)?.0.into_iter();
    records.0.extend(theirs.filter(|(key, _)| !own(key)));
    let mut caught_up = sent.clone();
    VOCABULARY.write(&mut caught_up, &records)?;
    Ok(caught_up)
}

pub fn without_bin(graph: &Graph) -> Result<Graph, String> {
    let mut records = VOCABULARY.read(graph)?;
    let prefix = format!("{BIN}/");
    records.0.retain(|key, _| !key.starts_with(&prefix));
    let mut left = graph.clone();
    VOCABULARY.write(&mut left, &records)?;
    Ok(left)
}
