//! The same layout draft, placement identities and query scopes in both hosts.
use super::*;
use crate::controls::personal;
#[cfg(target_arch = "wasm32")]
use crate::controls::{query::*, *};
use cambium::TextInput;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

pub(crate) struct Bench {
    pub personal: personal::Personal,
    pub role: Option<crate::controls::places::Role>,
    pub circuit: workflow_ui::Editor,
    pub search: TextInput,
    pub name: TextInput,
    pub query: Query,
    pub advanced: bool,
    pub panel: String,
    pub editing_panel: bool,
    pub editing_view: String,
    pub adding_view: String,
    pub prose: BTreeMap<String, prose::Draft>,
    pub target: String,
    pub expanded: BTreeSet<String>,
    pub folded: BTreeSet<String>,
    pub previous: RefCell<BTreeMap<String, Vec<String>>>,
    pub focused: Option<String>,
    pub message: String,
    pub buttons: Option<buttons::Draft>,
    pub home: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    pub defaults: BTreeMap<String, SettingValue>,
}
impl Bench {
    #[cfg(not(target_arch = "wasm32"))]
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
            defaults,
            ..Self::empty(handle.personal())
        }
    }
    pub fn empty(personal: personal::Personal) -> Self {
        Self {
            personal,
            role: None,
            circuit: Default::default(),
            search: TextInput::new(""),
            name: TextInput::new(""),
            query: Query::default(),
            advanced: false,
            panel: String::new(),
            editing_panel: false,
            editing_view: String::new(),
            adding_view: String::new(),
            prose: Default::default(),
            target: String::new(),
            expanded: BTreeSet::new(),
            folded: BTreeSet::new(),
            previous: Default::default(),
            focused: None,
            message: String::new(),
            buttons: None,
            home: None,
            #[cfg(not(target_arch = "wasm32"))]
            defaults: Default::default(),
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

pub(crate) fn locate(entries: &mut [Entry], lib: &Library) {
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
