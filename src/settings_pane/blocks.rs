//! Search is a projection, not an edit to the accepted Cambium composition.
use super::*;
use crate::controls::{query::*, *};
use cambium::{
    TextInput,
    composition::{ComponentDescriptor, ComponentKey},
};
use std::collections::{BTreeMap, BTreeSet};
use surface_api::settings::SettingsProvider;

pub(super) const FORMS: [(&str, &str, &str); 8] = [
    ("engines", "Engines", "packs viewers enable web rendering"),
    ("access", "Let in", "permissions access devices"),
    (
        "packs",
        "Command packs",
        "scripts updates grants permissions",
    ),
    ("projects", "Mod projects", "extensions viewers"),
    ("storage", "Site data", "cookies clear storage"),
    ("network", "Network", "connections proxy traffic downloads"),
    ("filters", "Filter lists", "content blocking hosts easylist"),
    ("sites", "Sites", "permissions exceptions"),
];

pub(super) struct Bench {
    pub personal: personal::Personal,
    pub search: TextInput,
    pub name: TextInput,
    pub query: Query,
    pub advanced: bool,
    pub panel: String,
    pub editing_panel: bool,
    pub prose: BTreeMap<String, super::prose::Draft>,
    pub target: String,
    pub expanded: BTreeSet<String>,
    pub folded: BTreeSet<String>,
    pub previous: RefCell<BTreeMap<String, Vec<String>>>,
    pub focused: Option<String>,
    pub message: String,
    pub buttons: Option<super::buttons::Draft>,
    pub home: Option<String>,
    pub defaults: BTreeMap<String, SettingValue>,
}
impl Bench {
    pub fn new(handle: &LiveSettingsHandle) -> Self {
        let provider = ApplicationSettingsProvider::from_settings(
            PathBuf::new(),
            ApplicationSettings::default(),
        );
        let defaults = provider
            .describe(&SettingsRef(APPLICATION_REFERENCE.into()))
            .unwrap_or_default()
            .into_iter()
            .map(|s| (s.id, s.value))
            .collect();
        Self {
            personal: handle.personal(),
            search: TextInput::new(""),
            name: TextInput::new(""),
            query: Query::default(),
            advanced: false,
            panel: String::new(),
            editing_panel: false,
            prose: Default::default(),
            target: String::new(),
            expanded: BTreeSet::new(),
            folded: BTreeSet::new(),
            previous: Default::default(),
            focused: None,
            message: String::new(),
            buttons: None,
            home: None,
            defaults,
        }
    }
    pub fn open(&mut self, q: Query) {
        self.search = TextInput::new(&q.terms);
        self.name = TextInput::new(&q.name);
        self.query = q;
        self.advanced = false;
        self.message.clear();
        self.panel.clear();
        self.editing_panel = false;
        self.home = None;
        self.expanded.clear();
    }
    pub fn current(&self) -> Query {
        Query {
            terms: self.search.text().trim().to_owned(),
            name: self.name.text().trim().to_owned(),
            ..self.query.clone()
        }
    }
    pub fn active(&self) -> bool {
        self.advanced
            || !self.query.id.is_empty()
            || !self.search.text().trim().is_empty()
            || !self.panel.is_empty()
            || self.home.is_some()
    }
    pub fn clear(&mut self) {
        self.open(Query::default());
    }
    pub fn change(&mut self, f: impl FnOnce(&mut Library)) {
        self.message = self.personal.change(f).err().unwrap_or_default();
    }
    pub fn add(&mut self, source: String) {
        let mut target = self.target.clone();
        self.change(|lib| {
            if !lib.panels.iter().any(|p| p.id == target) {
                target = key();
                lib.panels.push(Panel {
                    id: target.clone(),
                    name: "My controls".into(),
                    blocks: vec![],
                });
            }
            if let Some(p) = lib.panels.iter_mut().find(|p| p.id == target) {
                p.blocks.push(Placement::new(source));
            }
        });
        if self.message.is_empty() {
            self.target = target;
            self.message = "Added a separate placement".into();
        }
    }
}

pub(super) fn section(id: &str) -> String {
    let name = id
        .split(['.', ':', '/'])
        .next()
        .unwrap_or(id)
        .replace(['_', '-'], " ");
    let mut letters = name.chars();
    match letters.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), letters.as_str()),
        None => "General".into(),
    }
}
fn identity(reference: &str, id: &str) -> String {
    format!("setting:{reference}/{id}")
}
pub(super) fn label(spec: &SettingSpec) -> String {
    match spec.id.as_str() {
        "omnibar.enter.page" => "While reading".into(),
        "omnibar.enter.map" => "On the map".into(),
        _ => spec.label.clone(),
    }
}
pub(super) fn index(s: &SettingsState) -> Vec<Entry> {
    let b = &s.bench;
    let model = s.arrangement.accepted();
    let mut entries = vec![];
    let mut sections = BTreeSet::new();
    for (reference, snapshot) in &s.snapshots {
        for (rank, record) in snapshot.specs.iter().enumerate() {
            let spec = &record.spec;
            let id = identity(reference, &spec.id);
            let section = section(&spec.id);
            let here = model.components.iter().any(|c| {
                !model.unplaced.contains(&c.key)
                    && source_sync::target(c)
                        .is_some_and(|(r, k)| r.0 == *reference && k == spec.id)
            });
            let mut description = spec.label.clone();
            if section == "Omnibar" {
                description.push_str(" address bar location search provider Enter");
            }
            let changed = (reference == APPLICATION_REFERENCE)
                .then(|| b.defaults.get(&spec.id))
                .flatten()
                .map(|v| *v != spec.value);
            sections.insert(section.clone());
            entries.push(Entry {
                id,
                label: label(spec),
                section,
                description,
                provider: reference.clone(),
                subject: spec.id.clone(),
                scope: format!("{:?}", spec.scope),
                kind: "setting".into(),
                rank: rank as u32,
                changed,
                here,
                panels: Default::default(),
                available: true,
            });
        }
    }
    for (key, name, keywords) in FORMS {
        entries.push(Entry {
            id: format!("form:{key}"),
            label: name.into(),
            section: name.into(),
            description: keywords.into(),
            provider: APPLICATION_REFERENCE.into(),
            kind: "section".into(),
            here: true,
            available: true,
            ..Default::default()
        });
    }
    for section in sections {
        entries.push(Entry {
            id: format!("block:{section}"),
            label: section.clone(),
            section,
            provider: APPLICATION_REFERENCE.into(),
            kind: "block".into(),
            available: true,
            ..Default::default()
        });
    }
    for (id, label) in b.personal.commands() {
        entries.push(Entry {
            provider: id.split(':').next().unwrap_or("").into(),
            id: format!("command:{id}"),
            description: label.clone(),
            label,
            section: "Commands".into(),
            kind: "command".into(),
            available: true,
            ..Default::default()
        });
    }
    for (id, g) in &b.personal.library().definitions {
        entries.push(Entry {
            id: id.clone(),
            label: g.name.clone(),
            section: "Buttons".into(),
            kind: "button".into(),
            provider: "Personal".into(),
            available: true,
            ..Default::default()
        });
    }
    locate(&mut entries, &b.personal.library());
    entries
}

/// Propagate membership over admitted definitions, never generated rows.
/// Cycles with no manual or external input stay empty. Each pass can only
/// add (source, pane) pairs, so a loop through all panes is the longest path.
fn locate(entries: &mut [Entry], lib: &Library) {
    for _ in 0..lib.panels.len() {
        let mut changed = false;
        for panel in &lib.panels {
            let mut included = BTreeSet::new();
            for p in &panel.blocks {
                included.insert(p.source.clone());
                if let Some(q) = lib.queries.iter().find(|q| q.id == p.source) {
                    included.extend(q.select(entries).iter().map(|e| e.id.clone()));
                }
            }
            for e in &mut *entries {
                if included.contains(&e.id)
                    || (e.kind == "setting" && included.contains(&format!("block:{}", e.section)))
                {
                    changed |= e.panels.insert(panel.id.clone());
                }
            }
        }
        if !changed {
            break;
        }
    }
}

pub(super) fn row_key(s: &SettingsState, e: &Entry, instance: &str) -> Option<ComponentKey> {
    let key = s
        .arrangement
        .accepted()
        .components
        .iter()
        .find(|c| source_sync::target(c).is_some_and(|(r, id)| identity(&r.0, &id) == e.id))?
        .key
        .clone();
    Some(if instance.is_empty() {
        key
    } else {
        ComponentKey(format!("personal:{instance}:{}", key.0))
    })
}

/// Create independent sessions only for live occurrences. Reconcile even a
/// temporarily nonmatching draft until it has settled, never after withdrawal.
pub(super) fn extra(s: &SettingsState) -> Vec<ComponentDescriptor> {
    let lib = s.bench.personal.library();
    if lib.panels.is_empty() {
        return vec![];
    }
    let entries = index(s);
    let mut definitions = BTreeMap::new();
    for descriptor in &s.arrangement.accepted().components {
        if let Some((reference, id)) = source_sync::target(descriptor) {
            definitions
                .entry(identity(&reference.0, &id))
                .or_insert(descriptor);
        }
    }
    let mut out = vec![];
    for p in lib.panels.iter().flat_map(|p| &p.blocks) {
        let q = lib.queries.iter().find(|q| q.id == p.source);
        let matches = q
            .map(|q| {
                q.select(&entries)
                    .into_iter()
                    .map(|e| e.id.as_str())
                    .collect::<BTreeSet<_>>()
            })
            .unwrap_or_default();
        for e in entries.iter().filter(|e| e.kind == "setting") {
            let Some(&descriptor) = definitions.get(&e.id) else {
                continue;
            };
            let k = ComponentKey(format!("personal:{}:{}", p.id, descriptor.key.0));
            let section = format!("block:{}", e.section);
            if p.source != e.id
                && p.source != section
                && !matches.contains(e.id.as_str())
                && !matches.contains(section.as_str())
                && !s
                    .bench
                    .expanded
                    .contains(&format!("{}:{}", p.id, e.section))
                && !s.rows.get(&k).is_some_and(|r| {
                    r.session.snapshot().is_unsettled() || s.bench.focused.as_ref() == Some(&k.0)
                })
            {
                continue;
            }
            let mut c = descriptor.clone();
            c.key = k;
            out.push(c);
        }
    }
    out
}

pub(super) fn results(
    s: &SettingsState,
    q: &Query,
    entries: &[Entry],
    instance: &str,
) -> Vec<String> {
    let b = &s.bench;
    let mut keys = q
        .select(entries)
        .into_iter()
        .map(|e| e.id.clone())
        .collect::<Vec<_>>();
    let mut previous = b.previous.borrow_mut();
    let old = previous.entry(format!("{}:{instance}", q.id)).or_default();
    stabilize(&mut keys, old, |id| {
        let Some(e) = entries.iter().find(|e| e.id == id && q.in_scope(e)) else {
            return false;
        };
        let Some(k) = row_key(s, e, instance) else {
            return false;
        };
        b.focused.as_ref() == Some(&k.0)
            || s.rows
                .get(&k)
                .is_some_and(|row| row.session.snapshot().is_unsettled())
    });
    old.clone_from(&keys);
    keys
}

impl SettingsPane {
    pub(super) fn result_focus(&self) -> Option<String> {
        use layout_dom_api::{LocalName, Namespace};
        let dom = self.dom.borrow();
        std::iter::successors(self.runner.focus(), |n| dom.parent(*n)).find_map(|n| {
            dom.attribute(
                n,
                &Namespace::default(),
                &LocalName::from("data-setting-instance"),
            )
            .map(str::to_owned)
        })
    }
}
