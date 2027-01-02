//! Portable declarations. Occurrences never own a provider, draft or permission.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod deck;
pub mod operations;
pub mod page_zoom;
pub mod places;
pub mod workflows;
pub mod subjects;
#[cfg(not(target_arch = "wasm32"))]
mod native;
pub mod geometry;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod paint;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod personal;
pub mod query;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod scripts;
#[cfg(test)]
mod tests;
#[cfg(all(test,not(target_arch="wasm32")))]
mod workspace_tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Rounded,
    Capsule,
    Bevel,
    Circle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Division {
    #[default]
    Row,
    Column,
    Wedges,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Binding {
    pub command: String,
    pub secondary: String,
    pub hold: String,
    pub wheel_up: String,
    pub wheel_down: String,
    pub shortcut: String,
}

impl Binding {
    pub fn actions(&self) -> [&str; 5] {
        [
            &self.command,
            &self.secondary,
            &self.hold,
            &self.wheel_up,
            &self.wheel_down,
        ]
    }

    pub fn wheel(&self, up: bool) -> &str {
        if up { &self.wheel_up } else { &self.wheel_down }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub shape: Shape,
    pub radius: u8,
    pub width: u16,
    pub height: u16,
    pub padding: u8,
    pub gap: u8,
    pub accent: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            shape: Shape::Rounded,
            radius: 6,
            width: 92,
            height: 26,
            padding: 4,
            gap: 2,
            accent: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Face {
    pub key: String,
    pub label: String,
    pub icon: String,
    pub binding: Binding,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub style: Style,
    pub division: Division,
    pub members: Vec<Face>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compass {
    #[serde(default)]
    pub division: Division,
    pub style: Option<Style>,
    pub back: Binding,
    pub forward: Binding,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub id: String,
    pub source: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub annotation: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panel {
    pub id: String,
    pub name: String,
    pub blocks: Vec<Placement>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Library {
    pub version: u32,
    pub revision: u64,
    pub definitions: BTreeMap<String, Group>,
    pub toolbar: Vec<Placement>,
    pub compass: Compass,
    pub queries: Vec<query::Query>,
    pub pane_queries: BTreeMap<String, Vec<query::Query>>,
    pub panels: Vec<Panel>,
    pub order: Vec<String>,
    /// Visibility in the host's home view, independent of search admission.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub rail: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workflows: Vec<workflows::Program>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub targets: BTreeMap<String, subjects::Target>,
    /// Legacy command keys point to durable owner contracts, never view instances.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    pub operations:BTreeMap<String,hest::declarations::Saved>,
}

pub fn key() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl Placement {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            id: key(),
            source: source.into(),
            title: String::new(),
            annotation: String::new(),
        }
    }
}

impl Library {
    pub fn occurrences(&self, id: &str) -> usize {
        self.toolbar
            .iter()
            .chain(self.panels.iter().flat_map(|p| &p.blocks))
            .filter(|p| p.source == id)
            .count()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported controls version".into());
        }
        let mut ids = BTreeSet::new();
        for id in self
            .toolbar
            .iter()
            .chain(self.panels.iter().flat_map(|p| &p.blocks))
            .map(|p| &p.id)
            .chain(self.panels.iter().map(|p| &p.id))
            .chain(
                self.queries
                    .iter()
                    .chain(self.pane_queries.values().flatten())
                    .map(|q| &q.id),
            )
        {
            if id.is_empty() || !ids.insert(id) {
                return Err("Missing or duplicate placement".into());
            }
        }
        self.validate_workflows()?;
        let mut chords = BTreeSet::new();
        for (id, group) in &self.definitions {
            if &group.id != id
                || group.members.is_empty()
                || group.members.len() > 12
                || !(24..=360).contains(&group.style.width)
                || !(20..=240).contains(&group.style.height)
            {
                return Err("Check group size and members".into());
            }
            for face in &group.members {
                if face.label.trim().is_empty()
                    || face.binding.command.is_empty()
                    || face.key.is_empty()
                    || !ids.insert(&face.key)
                {
                    return Err("Each button needs a name, a unique key and a command".into());
                }
                let chord = face.binding.shortcut.trim().to_ascii_lowercase();
                if !chord.is_empty() && !chords.insert(chord) {
                    return Err("Shortcut already used".into());
                }
            }
        }
        for q in self
            .queries
            .iter()
            .chain(self.pane_queries.values().flatten())
        {
            if q.name.trim().is_empty() || q.pins.iter().any(|k| q.excluded.contains(k)) {
                return Err("Name the query and check its pins".into());
            }
        }
        Ok(())
    }
}
