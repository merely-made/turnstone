#![allow(clippy::missing_errors_doc)]

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use document_host::mod_loader::{ModCapability, ModManifest, admit_wasm, capability_name};
use document_host::runtime::DocumentScriptRuntime;
use document_host::DocumentScript;
use mod_host::{ModKind, ParserHost, ViewerHost};
use serde::{Deserialize, Serialize};

pub use crate::command_packs::Level;
pub use guests::{ParseRefusal, ParsedPage};
pub use listing::{ProjectListing, ProjectRow};
pub use network::ModNetwork;
pub use page::{LivePage, PageBinding, livery_dom};
pub use turns::TurnEnd;

mod authoring;
mod build;
mod doc;
mod files;
mod fixtures_run;
mod guests;
mod listing;
mod manifest;
mod network;
#[cfg(test)]
mod network_tests;
mod page;
mod turns;
mod uninstall;
#[cfg(test)]
mod authoring_tests;
#[cfg(test)]
mod guests_tests;
#[cfg(test)]
mod page_tests;
#[cfg(test)]
mod tests;

pub const PROJECTS_DIR: &str = "mod-projects";
const LIST_FILE: &str = "installed.json";
const HISTORY: usize = 8;
const LOG_TAIL: usize = 6;
const LAST_GOOD: &str = "last-good.wasm";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Installed {
    root: PathBuf,
    level: Level,
    #[serde(default)]
    granted: Vec<String>,
    #[serde(default)]
    sites: Vec<String>,
    #[serde(default)]
    claimed: Vec<String>,
}

impl Installed {
    fn fresh(root: &Path, level: Level) -> Self {
        Self {
            root: root.to_path_buf(),
            level,
            granted: Vec::new(),
            sites: Vec::new(),
            claimed: Vec::new(),
        }
    }
}

struct Project {
    root: PathBuf,
    level: Level,
    manifest: ModManifest,
    kind: ModKind,
    media_types: Vec<String>,
    claimed_on: Vec<String>,
    parser: Option<ParserHost>,
    viewer: Option<ViewerHost>,
    version: String,
    component: PathBuf,
    document: PathBuf,
    granted: Vec<ModCapability>,
    granted_sites: Vec<String>,
    script: Option<DocumentScript>,
    page: Option<page::PageAttach>,
    running: Option<turns::Running>,
    gate: Option<network::NetGate>,
    detached: Option<String>,
    check_note: Option<String>,
    build_note: Option<String>,
    last_trap: Option<String>,
    last_turn: Option<String>,
    fixtures: Vec<String>,
    logs: Vec<String>,
    failure: Option<String>,
    building: bool,
    changes: Option<authoring::Changes>,
}

impl Project {
    fn keep_logs(&mut self, logs: &[String]) {
        let from = logs.len().saturating_sub(LOG_TAIL);
        self.logs = logs[from..].to_vec();
    }
}

#[derive(Default)]
struct State {
    projects: BTreeMap<String, Project>,
    refusals: VecDeque<String>,
}

pub struct ModProjectHost {
    directory: PathBuf,
    runtime: DocumentScriptRuntime,
    cargo: PathBuf,
    toolchain: OnceLock<bool>,
    state: Mutex<State>,
    guests: OnceLock<guests::GuestRuntime>,
    notes: Mutex<BTreeMap<String, (String, String)>>,
    network: OnceLock<Arc<ModNetwork>>,
    on_turn: OnceLock<turns::OnTurn>,
    tickets: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ModProjectHost {
    pub fn open(data_root: &Path) -> Self {
        Self::open_with(data_root, "cargo")
    }

    pub fn open_with(data_root: &Path, cargo: impl Into<PathBuf>) -> Self {
        let host = Self {
            directory: data_root.join(PROJECTS_DIR),
            runtime: DocumentScriptRuntime::new(Vec::new()),
            cargo: cargo.into(),
            toolchain: OnceLock::new(),
            state: Mutex::new(State::default()),
            guests: OnceLock::new(),
            notes: Mutex::new(BTreeMap::new()),
            network: OnceLock::new(),
            on_turn: OnceLock::new(),
            tickets: AtomicU64::new(0),
        };
        host.load_list();
        host
    }

    fn list_path(&self) -> PathBuf {
        self.directory.join(LIST_FILE)
    }

    fn load_list(&self) {
        let Ok(bytes) = std::fs::read(self.list_path()) else {
            return;
        };
        match serde_json::from_slice::<Vec<Installed>>(&bytes) {
            Ok(list) => {
                for project in list {
                    if let Err(error) = self.try_open(&project) {
                        self.note(format!("startup: {error}"));
                    }
                }
            },
            Err(error) => self.note(format!("startup: {LIST_FILE} unreadable: {error}")),
        }
    }

    fn save_list(&self, state: &State) {
        let list: Vec<Installed> = state
            .projects
            .values()
            .map(|p| Installed {
                root: p.root.clone(),
                level: p.level,
                granted: p.granted.iter().map(|c| capability_name(*c).into()).collect(),
                sites: p.granted_sites.clone(),
                claimed: p.claimed_on.clone(),
            })
            .collect();
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(&self.directory)?;
            std::fs::write(self.list_path(), serde_json::to_vec_pretty(&list)?)
        };
        if let Err(error) = write() {
            tracing::warn!(%error, "could not save the mod project list");
        }
    }

    fn note(&self, line: String) {
        Self::note_in(&mut lock(&self.state), line);
    }

    fn note_in(state: &mut State, line: String) {
        state.refusals.push_front(line);
        state.refusals.truncate(HISTORY);
    }

    pub fn open_project(&self, root: &Path, level: Level) -> Result<String, String> {
        let result = self.try_open(&Installed::fresh(root, level));
        if let Err(line) = &result {
            self.note(line.clone());
        }
        result
    }

    fn try_open(&self, installed: &Installed) -> Result<String, String> {
        let Installed { root, level, granted, sites, claimed } = installed;
        let level = *level;
        let spec = manifest::read(root).map_err(|e| format!("open {}: {e}", root.display()))?;
        self.runtime
            .admit(&spec.manifest, &spec.version, &spec.component, level.admission(), true)
            .map_err(|e| format!("open {}: {}", spec.manifest.mod_id, e.words()))?;
        let id = spec.manifest.mod_id.clone();
        let mut project = Project {
            root: root.clone(),
            level,
            granted_sites: sites.clone(),
            granted: granted.iter().filter_map(|n| manifest::capability(n).ok()).collect(),
            manifest: spec.manifest,
            kind: spec.kind,
            claimed_on: claimed.iter().filter(|m| spec.media_types.contains(m)).cloned().collect(),
            media_types: spec.media_types,
            parser: None,
            viewer: None,
            version: spec.version,
            component: spec.component,
            document: spec.document,
            script: None,
            page: None,
            running: None,
            gate: None,
            detached: None,
            check_note: None,
            build_note: None,
            last_trap: None,
            last_turn: None,
            fixtures: Vec::new(),
            logs: Vec::new(),
            failure: None,
            building: false,
            changes: None,
        };
        project.prune_grants();
        project.changes = authoring::scan(&project);
        let mut state = lock(&self.state);
        state.projects.insert(id.clone(), project);
        self.save_list(&state);
        Ok(id)
    }

    pub fn create(&self, from: Option<&Path>) -> Result<String, String> {
        let result = files::create(&self.directory, from)
            .and_then(|root| self.try_open(&Installed::fresh(&root, Level::Conformant)));
        if let Err(line) = &result {
            self.note(format!("create: {line}"));
        }
        result
    }

    fn with<T>(
        &self,
        id: &str,
        run: impl FnOnce(&mut Project, &mut State) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut guard = lock(&self.state);
        let state = &mut *guard;
        let mut project = state
            .projects
            .remove(id)
            .ok_or_else(|| format!("no mod project {id}"))?;
        let result = run(&mut project, state);
        project.changes = authoring::scan(&project);
        state.projects.insert(id.to_string(), project);
        result
    }

    pub fn check(&self, id: &str) -> Result<(), String> {
        self.with(id, |p, state| {
            self.check_in(id, p, state)?;
            if fixture_files(p).is_empty() {
                promote(p);
            }
            Ok(())
        })
    }

    fn check_in(&self, id: &str, p: &mut Project, state: &mut State) -> Result<(), String> {
        let report = document_host::check(&p.component, &p.grant(), &p.kind.world())
            .map_err(|e| e.words());
        let words = match report {
            Ok(report) => {
                p.check_note = Some(report.words());
                if report.ok() {
                    match self.check_guest(p) {
                        Ok(()) => return Ok(()),
                        Err(why) => {
                            let why = format!("check failed: {why}");
                            p.check_note = Some(why.clone());
                            why
                        },
                    }
                } else {
                    report.words()
                }
            },
            Err(why) => {
                p.check_note = Some(why.clone());
                why
            },
        };
        let line = format!("{id}: {words}");
        Self::note_in(state, line.clone());
        p.failure = Some(words);
        Err(line)
    }

    pub fn attach(&self, id: &str) -> Result<(), String> {
        self.with(id, |p, state| {
            if p.kind != ModKind::Document {
                return Err(format!(
                    "{id} is a {}: it takes pages by media type, not an attach",
                    p.kind.as_str()
                ));
            }
            if p.attached() {
                return Err(format!("{id} is already attached; reload or detach it"));
            }
            self.check_in(id, p, state)?;
            let record = self
                .runtime
                .record(id)
                .ok_or_else(|| format!("{id} is not admitted"))?;
            let tree = match std::fs::read_to_string(&p.document) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => doc::DEFAULT_DOCUMENT.into(),
                Err(e) => return Err(format!("{}: {e}", p.document.display())),
            };
            let dom = doc::parse(&tree)?;
            let net = self.net_access(p);
            let attached = DocumentScript::attach_pinned(
                &p.component,
                &record,
                dom,
                &p.grant(),
                self.quota(),
                net.fetcher,
                net.sites,
            );
            match attached {
                Ok(script) => {
                    p.keep_logs(script.guest_logs());
                    p.script = Some(script);
                    p.gate = net.gate;
                    p.failure = None;
                    Ok(())
                },
                Err(e) => {
                    let why = format!("attach: {e:#}");
                    p.last_trap = Some(why.clone());
                    p.failure = Some(why.clone());
                    Self::note_in(state, format!("{id}: {why}"));
                    Err(format!("{id}: {why}"))
                },
            }
        })
    }

    pub fn detach(&self, id: &str) -> Result<(), String> {
        self.with(id, |p, _| {
            if !p.release() {
                return Err(format!("{id} is not attached"));
            }
            p.detached = None;
            Ok(())
        })
    }

    pub fn reload(&self, id: &str) -> Result<String, String> {
        self.with(id, |p, state| self.reload_in(id, p, state))
    }

    fn reload_in(&self, id: &str, p: &mut Project, state: &mut State) -> Result<String, String> {
        p.settled()?;
        let spec = manifest::read(&p.root).map_err(|e| format!("{id}: {e}"))?;
        p.manifest = spec.manifest;
        p.kind = spec.kind;
        p.claimed_on.retain(|m| spec.media_types.contains(m));
        p.media_types = spec.media_types;
        p.parser = None;
        p.viewer = None;
        p.version = spec.version;
        p.component = spec.component;
        p.document = spec.document;
        p.prune_grants();
        self.check_in(id, p, state)?;
        let admit = |p: &Project| {
            self.runtime
                .admit(&p.manifest, &p.version, &p.component, p.level.admission(), true)
                .map_err(|e| format!("{id}: {}", e.words()))
        };
        if p.page.is_some() {
            return Err(format!(
                "{id} is attached to a page; detach it and attach again to reload"
            ));
        }
        let Some(mut script) = p.script.take() else {
            admit(p)?;
            p.failure = None;
            return Ok("re-admitted; nothing attached".into());
        };
        let mut record =
            admit_wasm(&p.manifest, &p.version, &p.component, p.level.admission(), &[], None)
                .map_err(|e| format!("{id}: {}", e.words()));
        let net = self.net_access(p);
        let result = match &mut record {
            Ok(record) => script
                .reload(&p.component, &p.grant(), self.quota(), net.fetcher, net.sites, Some(record))
                .map_err(|e| format!("reload: {}", e.words())),
            Err(why) => Err(why.clone()),
        };
        let logs = script.guest_logs().to_vec();
        p.keep_logs(&logs);
        p.script = Some(script);
        match result {
            Ok(()) => {
                p.gate = net.gate;
                admit(p)?;
                p.failure = None;
                Ok("reloaded on the same document".into())
            },
            Err(why) => {
                if let Some(trap) = record.ok().and_then(|r| r.last_trap) {
                    p.last_trap = Some(trap.note);
                }
                p.failure = Some(why.clone());
                Self::note_in(state, format!("{id}: {why}"));
                Err(format!("{id}: {why}; the old instance stays attached"))
            },
        }
    }

    pub fn set_level(&self, id: &str, level: Level) -> Result<(), String> {
        self.with(id, |p, _| {
            self.runtime
                .admit(&p.manifest, &p.version, &p.component, level.admission(), true)
                .map_err(|e| format!("{id}: {}", e.words()))?;
            p.level = level;
            Ok(())
        })?;
        self.save_list(&lock(&self.state));
        Ok(())
    }

    #[cfg(test)]
    fn pinned(&self, id: &str) -> Option<String> {
        self.runtime.record(id).map(|r| r.source_hash)
    }
}

fn fixture_files(p: &Project) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(p.root.join("fixtures"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|path| path.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    files
}

fn promote(p: &Project) {
    if let Err(error) = std::fs::copy(&p.component, p.root.join(LAST_GOOD)) {
        tracing::warn!(%error, "could not keep the last good component");
    }
    authoring::snapshot(p);
}
