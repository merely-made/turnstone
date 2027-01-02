use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    #[default]
    Settings,
    Here,
    Library,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Section,
    Name,
    Provider,
    Subject,
    Scope,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presentation {
    #[default]
    Controls,
    Outline,
    Table,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Query {
    pub id: String,
    pub name: String,
    pub terms: String,
    pub scope: Scope,
    /// Empty means the application's Settings layout, not the last focused pane.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub panel: String,
    pub order: Order,
    pub display: Presentation,
    pub changed: bool,
    pub pins: Vec<String>,
    pub excluded: BTreeSet<String>,
}

/// The host must apply disclosure before constructing an entry. Never index values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub section: String,
    pub description: String,
    pub provider: String,
    pub subject: String,
    pub scope: String,
    pub kind: String,
    pub changed: Option<bool>,
    pub here: bool,
    pub panels: BTreeSet<String>,
    pub available: bool,
    pub rank: u32,
}

impl Entry {
    pub fn group(&self, order: Order) -> &str {
        match order {
            Order::Section => &self.section,
            Order::Name => "",
            Order::Provider => &self.provider,
            Order::Subject => &self.subject,
            Order::Scope => &self.scope,
        }
    }
    fn hits(&self, term: &str) -> bool {
        let contains = |s: &str| s.to_lowercase().contains(term);
        if let Some((kind, needed)) = term.split_once(':') {
            let field = match kind {
                "provider" => &self.provider,
                "section" => &self.section,
                "scope" => &self.scope,
                "subject" => &self.subject,
                "kind" => &self.kind,
                "id" => &self.id,
                _ => return contains(&self.id),
            };
            return field.to_lowercase().contains(needed);
        }
        [
            &self.label,
            &self.section,
            &self.description,
            &self.subject,
            &self.id,
            &self.provider,
            &self.scope,
            &self.kind,
        ]
        .into_iter()
        .any(|s| contains(s))
    }
}
impl Query {
    pub fn toggle_pin(&mut self, id: &str) {
        self.excluded.remove(id);
        if let Some(i) = self.pins.iter().position(|p| p == id) {
            self.pins.remove(i);
        } else {
            self.pins.push(id.into());
        }
    }
    pub fn toggle_exclusion(&mut self, id: &str) {
        self.pins.retain(|p| p != id);
        if !self.excluded.remove(id) {
            self.excluded.insert(id.into());
        }
    }
    pub fn in_scope(&self, e: &Entry) -> bool {
        match self.scope {
            Scope::Settings => matches!(e.kind.as_str(), "setting" | "section" | "explanation"),
            Scope::Here if self.panel.is_empty() => e.here,
            Scope::Here => e.panels.contains(&self.panel),
            Scope::Library => true,
        }
    }
    pub fn select<'a>(&self, entries: &'a [Entry]) -> Vec<&'a Entry> {
        let terms = self.terms.to_lowercase();
        let mut result = entries
            .iter()
            .filter(|e| {
                self.in_scope(e)
                    && !self.excluded.contains(&e.id)
                    && (!self.changed || e.changed == Some(true))
                    && terms.split_whitespace().all(|w| e.hits(w))
            })
            .collect::<Vec<_>>();
        result.sort_by_cached_key(|e| {
            (
                self.pins
                    .iter()
                    .position(|p| p == &e.id)
                    .unwrap_or(usize::MAX),
                e.group(self.order).to_lowercase(),
                if self.order == Order::Section {
                    e.rank
                } else {
                    0
                },
                e.label.to_lowercase(),
                e.id.clone(),
            )
        });
        result
    }
}

/// The slot being edited survives a rank change, but not a loss of disclosure.
pub fn stabilize(keys: &mut Vec<String>, previous: &[String], retained: impl Fn(&str) -> bool) {
    for (index, id) in previous.iter().enumerate() {
        if retained(id) {
            keys.retain(|other| other != id);
            keys.insert(index.min(keys.len()), id.clone());
        }
    }
}

pub const FORMS: [(&str, &str, &str); 8] = [
    ("engines", "Engines", "packs viewers enable web rendering"),
    ("access", "Let in", "permissions access devices"),
    (
        "packs",
        "Command packs",
        "scripts updates grants permissions",
    ),
    ("projects", "Mod projects", "extensions viewers Lua commands scripts"),
    ("storage", "Site data", "cookies clear storage"),
    ("network", "Network", "connections proxy traffic downloads"),
    ("filters", "Filter lists", "content blocking hosts easylist"),
    ("sites", "Sites", "permissions exceptions"),
];
