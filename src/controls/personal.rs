//! Personal placements are device-local. Only a command ID crosses this boundary.
use super::*;
use crate::{
    action::Action,
    command_packs::{APP_TARGET, PackHost},
    shell_services::KeyChord,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Origin {
    session: crate::panes::SessionId,
    pane: Option<crate::panes::PaneId>,
    tile: Option<uuid::Uuid>,
    cursor: Option<usize>,
}
#[derive(Default)]
struct State {
    desk: crate::controls::workflows::Desk,
    offers: BTreeMap<String, String>,
    path: Option<PathBuf>,
    current: Arc<Library>,
    previous: Vec<Arc<Library>>,
    error: Option<String>,
    packs: Option<Arc<PackHost>>,
    reserved: Vec<KeyChord>,
    history: Option<(bool, Origin)>,
    editing: Option<String>,
}

#[derive(Clone)]
pub(crate) struct Personal(Arc<Mutex<State>>);
impl Default for Personal {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(State {
            current: Arc::new(Library {
                version: 1,
                ..Default::default()
            }),
            ..Default::default()
        })))
    }
}
impl Personal {
    pub(crate) fn desk<T>(&self, f: impl FnOnce(&mut crate::controls::workflows::Desk) -> T) -> T {
        f(&mut self.0.lock().unwrap().desk)
    }
    pub(crate) fn presented(&self) -> Arc<Library> {
        let lib = self.library();
        if lib.targets.is_empty() && !lib.has_unavailable_operations() {
            lib
        } else {
            self.desk(|d| Arc::new(lib.presented(&d.sources)))
        }
    }

    pub fn open(root: &Path) -> Self {
        let handle = Self::default();
        let path = root.join("personal-controls");
        let mut state = handle.0.lock().unwrap();
        match read(&path) {
            Ok(Some(value)) => state.current = Arc::new(value),
            Ok(None) => {},
            Err(e) => state.error = Some(format!("Personal controls unavailable: {e}")),
        }
        state.path = Some(path);
        drop(state);
        handle
    }
    pub fn connect(&self, packs: Option<Arc<PackHost>>, reserved: Vec<KeyChord>) {
        let mut s = self.0.lock().unwrap();
        s.packs = packs;
        s.reserved = reserved;
    }
    pub fn same_profile(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn library(&self) -> Arc<Library> {
        self.0.lock().unwrap().current.clone()
    }
    pub fn error(&self) -> Option<String> {
        self.0.lock().unwrap().error.clone()
    }
    pub fn packs(&self) -> Option<Arc<PackHost>> {
        self.0.lock().unwrap().packs.clone()
    }
    pub fn root(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap()
            .path
            .as_ref()?
            .parent()
            .map(Path::to_owned)
    }
    pub fn history(&self, forward: bool, origin: Origin) {
        self.0.lock().unwrap().history = Some((forward, origin));
    }
    pub fn take_history(&self) -> Option<(bool, Origin)> {
        self.0.lock().unwrap().history.take()
    }
    pub fn edit(&self, id: String) {
        self.0.lock().unwrap().editing = Some(id);
    }
    pub fn take_edit(&self) -> Option<String> {
        self.0.lock().unwrap().editing.take()
    }
    pub fn refresh_offers(&self, app: &crate::app::App) {
        let mut offers: BTreeMap<_, _> = app
            .available_actions()
            .into_iter()
            .filter_map(|(label, a)| Some((crate::action::placement_id(&a)?, label)))
            .collect();
        for entry in crate::panes::activity_entries(&app.project) {
            if let crate::panes::RailCommand::Pane(role) = entry.command {
                offers.insert(
                    format!("activity:{role}"),
                    format!("Switch to {}", entry.name),
                );
            }
        }
        self.0.lock().unwrap().offers = offers;
    }
    pub fn commands(&self) -> BTreeMap<String, String> {
        let mut commands: BTreeMap<_, _> = crate::action::palette_actions()
            .iter()
            .filter_map(|(label, action)| {
                Some((crate::action::placement_id(action)?, label.clone()))
            })
            .collect();
        for (title, kind) in crate::panes::runtime_palette_entries() {
            commands.insert(format!("pane:{}", kind.as_str()), title);
        }
        commands.extend(self.0.lock().unwrap().offers.clone());
        commands.extend(self.library().published());
        for id in ["page:zoom-in", "page:zoom-out", "page:zoom-reset"] {
            commands.insert(
                id.into(),
                super::operations::definition(id)
                    .expect("zoom command")
                    .label
                    .clone(),
            );
        }
        if let Some(packs) = self.packs() {
            for c in packs.commands_for(APP_TARGET) {
                commands.entry(c.id).or_insert(c.label);
            }
        }
        commands
    }
    pub fn shortcut(&self, chord: KeyChord) -> Option<String> {
        self.presented()
            .definitions
            .values()
            .flat_map(|g| &g.members)
            .find(|m| KeyChord::parse(&m.binding.shortcut) == Some(chord))
            .map(|m| m.binding.command.clone())
    }
    pub fn check(&self, next: &Library) -> Result<(), String> {
        next.validate()?;
        let mut chords = self.0.lock().unwrap().reserved.clone();
        for m in next.definitions.values().flat_map(|g| &g.members) {
            if m.binding.shortcut.trim().is_empty() {
                continue;
            }
            let c = KeyChord::parse(&m.binding.shortcut).ok_or("Use a shortcut like Ctrl+Alt+K")?;
            if chords.contains(&c) {
                return Err("Shortcut already in use".into());
            }
            chords.push(c);
        }
        Ok(())
    }
    pub fn change(&self, edit: impl FnOnce(&mut Library)) -> Result<(), String> {
        let mut next = (*self.library()).clone();
        edit(&mut next);
        self.save(next, false)
    }
    pub fn undo(&self) -> Result<(), String> {
        let state = self.0.lock().unwrap();
        let mut next = (**state.previous.last().ok_or("Nothing to undo")?).clone();
        next.revision = state.current.revision;
        drop(state);
        self.save(next, true)
    }
    fn save(&self, mut next: Library, undo: bool) -> Result<(), String> {
        next.restore_operations();
        self.check(&next)?;
        let mut s = self.0.lock().unwrap();
        if let Some(e) = &s.error {
            return Err(e.clone());
        }
        let current = s.current.clone();
        if next.revision != current.revision {
            return Err("Layout changed. Reopen this edit.".into());
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or("Layout revision exhausted")?;
        if let Some(path) = &s.path {
            let root = path.parent().ok_or("Missing settings directory")?;
            std::fs::create_dir_all(root).map_err(err)?;
            let guard = std::fs::File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(path.with_extension("guard"))
                .map_err(err)?;
            guard.try_lock().map_err(err)?;
            if read(path)?
                .as_ref()
                .map_or(current.revision != 0, |v| v != current.as_ref())
            {
                return Err("Layout changed in another window. Reload before saving.".into());
            }
            write(path, &next)?;
        }
        if undo {
            s.previous.pop();
        } else {
            if s.previous.len() >= 32 {
                s.previous.remove(0);
            }
            s.previous.push(current);
        }
        s.current = Arc::new(next);
        Ok(())
    }
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
// A local Mere facet set belongs to this profile, never to a shared browsing
// session. Placements refer to widget nodes; grants and live offers stay out.
use pandect::facet_store::{self, AcceptAll, FacetId, NodeFacetStore};
const SURFACE: uuid::Uuid = uuid::Uuid::from_u128(0xe917bb076c654c40bbcc31a22e67fb38);
fn write(path: &Path, library: &Library) -> Result<(), String> {
    let mut index = library.clone();
    let widgets = std::mem::take(&mut index.definitions);
    let mut store = NodeFacetStore::new();
    for (id, widget) in &widgets {
        let node = uuid::Uuid::parse_str(id).map_err(err)?;
        store
            .set(
                node,
                FacetId::new("turnstone.widget"),
                serde_json::to_value(widget).map_err(err)?,
                &AcceptAll,
            )
            .map_err(|e| format!("Widget rejected: {e:?}"))?;
    }
    let value = serde_json::json!({"layout":index,"widgets":widgets.keys().collect::<Vec<_>>()});
    store
        .set(
            SURFACE,
            FacetId::new("turnstone.controls"),
            value,
            &AcceptAll,
        )
        .map_err(|e| format!("Layout rejected: {e:?}"))?;
    std::fs::create_dir_all(path).map_err(err)?;
    facet_store::save_node_facets(path, &store).map_err(err)
}
fn read(path: &Path) -> Result<Option<Library>, String> {
    let Some(store) = facet_store::load_node_facets(path).map_err(err)? else {
        return Ok(None);
    };
    let data = store
        .get(&SURFACE, &FacetId::new("turnstone.controls"))
        .ok_or("Missing layout")?;
    let mut lib: Library = serde_json::from_value(data["layout"].clone()).map_err(err)?;
    for id in data["widgets"].as_array().ok_or("Missing widget index")? {
        let key = id.as_str().ok_or("Invalid widget key")?;
        let node = uuid::Uuid::parse_str(key).map_err(err)?;
        let widget = store
            .get(&node, &FacetId::new("turnstone.widget"))
            .ok_or("Missing widget")?;
        if lib
            .definitions
            .insert(
                key.into(),
                serde_json::from_value(widget.clone()).map_err(err)?,
            )
            .is_some()
        {
            return Err("Duplicate widget".into());
        }
    }
    lib.restore_operations();
    lib.validate()?;
    Ok(Some(lib))
}

impl crate::app::App {
    pub(crate) fn navigation_origin(&self) -> Origin {
        let nav = &self.reading.scope.navigation;
        Origin {
            session: self.session_id,
            pane: self.active_pane,
            tile: self.active_pane.and_then(|p| self.active_tile(p)),
            cursor: nav
                .current()
                .and_then(|c| nav.visits().position(|v| std::ptr::eq(v, c))),
        }
    }

    pub(crate) fn surface_action(&self, id: &str) -> Option<Action> {
        self.personal.library().check_operation(id).ok()?;
        if id.starts_with("bound:") {
            return self.targeted(id);
        }
        if let Some(name) = id.strip_prefix("activity:") {
            return crate::panes::activity_entries(&self.project)
                .into_iter()
                .find_map(|e| match e.command {
                    crate::panes::RailCommand::Pane(role) if role == name => Some(
                        Action::Activity(role.into(), crate::panes::ActivityPlacement::Base),
                    ),
                    _ => None,
                });
        }
        if let Some(key) = id.strip_prefix("workflow:") {
            self.personal.library().workflow(key).ok()?;
        }
        if id.starts_with("workflow:") || id.starts_with("circuit:") {
            return Some(Action::InvokeNamed(id.into()));
        }
        if let Some(ask) = super::native::zoom(id) {
            let member = self.browser_command_target()?.0;
            if !self.page_zoom_offered(member) {
                return None;
            }
            return Some(Action::PageZoomSet {
                target: crate::action::PageZoomTarget {
                    member,
                    session: self.focused_surface_session(member),
                },
                ask,
            });
        }
        if let Some((role, placement)) = self.personal.library().view_command(id) {
            return Some(Action::Activity(role, placement));
        }
        let catalog = self.command_catalog();
        let command = catalog.set.get(id)?;
        if command.disabled_reason.is_some()
            || !super::operations::accepts_offer(id, command.effect, command.destructive)
        {
            return None;
        }
        let action = catalog.action(id)?;
        if matches!(action,Action::RunPackCommand{id:pack} if pack==id && super::operations::definition(id).is_none())
            || crate::action::placement_id(action).as_deref() == Some(id)
        {
            Some(action.clone())
        } else {
            None
        }
    }
}
