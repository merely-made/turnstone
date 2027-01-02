//! One device-local definition set per Mere, application and persona.
//! Never persist a document, an offer, generated results or keyboard focus.
use super::{
    Library,
    chords::{BrowserChords, ChordKey, KeyChord, NamedChordKey},
    scripts::Script,
};
use muniment::{Backend, IndexedDbBackend, WriteOp};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Location {
    pub titles: bool,
    pub compact: bool,
}
impl Default for Location {
    fn default() -> Self {
        Self {
            titles: true,
            compact: false,
        }
    }
}
impl Location {
    pub fn limit(self) -> usize {
        if self.compact { 4 } else { 8 }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Record {
    #[serde(default)]
    location: Location,
    layout: Rc<Library>,
    scripts: BTreeMap<String, Script>,
}
impl Default for Record {
    fn default() -> Self {
        Self {
            location: Location::default(),
            layout: Rc::new(Library {
                version: 1,
                ..Default::default()
            }),
            scripts: Default::default(),
        }
    }
}
#[derive(Default)]
struct Store {
    desk: crate::controls::workflows::Desk,
    owner: Option<(IndexedDbBackend, String)>,
    current: Record,
    commands: BTreeMap<String, String>,
    undo: Vec<Rc<Library>>,
    pending: bool,
    complete: Option<Result<(Record, bool), String>>,
    error: Option<String>,
}
#[derive(Clone, Default)]
pub(crate) struct Personal(Rc<RefCell<Store>>);

impl Script {
    pub(crate) fn read(personal: &Personal, id: &str) -> Result<Self, String> {
        personal
            .0
            .borrow()
            .current
            .scripts
            .get(id)
            .cloned()
            .ok_or_else(|| "Only personal scripts are editable".to_owned())
    }
}

fn check_script(s: &Script) -> Result<(), String> {
    if !s
        .id
        .strip_prefix("personal-")
        .and_then(|v| v.strip_suffix(":run"))
        .is_some_and(|v| v.len() == 32 && v.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("Invalid personal command identity".into());
    }
    s.validate()
}

fn validate(layout: &Library) -> Result<(), String> {
    layout.validate()?;
    let mut keys = Vec::new();
    let builtin = BrowserChords::default();
    for b in layout
        .definitions
        .values()
        .flat_map(|g| g.members.iter().map(|m| &m.binding))
        .chain([&layout.compass.back, &layout.compass.forward])
    {
        if b.shortcut.trim().is_empty() {
            continue;
        }
        let c = KeyChord::parse(&b.shortcut).ok_or("Use a shortcut like Ctrl+Alt+K")?;
        if !c.alt && !c.ctrl && !matches!(c.key, ChordKey::Named(NamedChordKey::F(_))) {
            return Err("Use Ctrl or Alt so typing and navigation still work".into());
        }
        if builtin.command_for(c).is_some()
            || keys.contains(&c)
            || c == KeyChord::parse("Shift+F10").unwrap()
        {
            return Err("Shortcut already in use".into());
        }
        keys.push(c);
    }
    Ok(())
}

async fn read(store: &IndexedDbBackend, key: &str) -> Result<Record, String> {
    let Some(bytes) = store.get(key).await.map_err(|e| e.to_string())? else {
        return Ok(Record::default());
    };
    let mut value: Record = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Rc::make_mut(&mut value.layout).restore_operations();
    validate(&value.layout)?;
    for (id, s) in &value.scripts {
        if id != &s.id {
            return Err("Mismatched personal command ID".into());
        }
        check_script(s)?;
    }
    Ok(value)
}
impl Personal {
    pub(crate) fn desk<T>(&self, f: impl FnOnce(&mut crate::controls::workflows::Desk) -> T) -> T {
        f(&mut self.0.borrow_mut().desk)
    }
    pub(crate) fn presented(&self) -> Rc<Library> {
        let lib = self.library();
        if lib.targets.is_empty() && !lib.has_unavailable_operations() {
            lib
        } else {
            self.desk(|d| Rc::new(lib.presented(&d.sources)))
        }
    }

    pub(crate) async fn load(
        owner: Option<(IndexedDbBackend, String)>,
        commands: BTreeMap<String, String>,
    ) -> Self {
        let mut state = Store {
            commands,
            ..Default::default()
        };
        if let Some((db, key)) = owner {
            match read(&db, &key).await {
                Ok(record) => {
                    state.current = record;
                    state.owner = Some((db, key));
                },
                Err(why) => {
                    state.error = Some(format!(
                        "Cannot load personal controls: {why}. Saved data retained."
                    ))
                },
            }
        }
        Self(Rc::new(RefCell::new(state)))
    }
    pub fn commands(&self) -> BTreeMap<String, String> {
        let s = self.0.borrow();
        let mut c = s.commands.clone();
        if c.contains_key("ui:customize") {
            let read = c.contains_key("pane:zoom-dial");
            c.extend(s.current.layout.published().into_iter().filter(|(id, _)| {
                read || !id.ends_with(super::places::DIAL)
            }));
        }
        c.extend(
            s.current
                .scripts
                .iter()
                .map(|(id, x)| (id.clone(), x.name.clone())),
        );
        c
    }
    pub fn location(&self) -> Location {
        self.0.borrow().current.location
    }
    pub fn edit_location(&self, f: impl FnOnce(&mut Location)) -> Result<(), String> {
        let mut next = self.0.borrow().current.clone();
        f(&mut next.location);
        self.save(next, false)
    }
    pub fn scripts(&self) -> Vec<Script> {
        self.0.borrow().current.scripts.values().cloned().collect()
    }
    pub fn check(&self, l: &Library) -> Result<(), String> {
        validate(l)
    }
    pub fn library(&self) -> Rc<Library> {
        self.0.borrow().current.layout.clone()
    }
    pub fn error(&self) -> Option<String> {
        let s = self.0.borrow();
        if s.pending {
            Some("Saving personal controls…".into())
        } else {
            s.error.clone()
        }
    }
    pub fn ready(&self) -> bool {
        self.0.borrow().complete.is_some()
    }
    pub fn complete(&self) -> bool {
        let mut s = self.0.borrow_mut();
        let Some(result) = s.complete.take() else {
            return false;
        };
        s.pending = false;
        match result {
            Err(why) => {
                s.error = Some(format!(
                    "Not saved: {why}. Previous controls remain active."
                ));
                false
            },
            Ok((next, undo)) => {
                let old = std::mem::replace(&mut s.current, next);
                if undo {
                    s.undo.pop();
                } else if old.layout != s.current.layout
                    && old.location.titles == s.current.location.titles
                    && old.location.compact == s.current.location.compact
                {
                    if s.undo.len() >= 32 {
                        s.undo.remove(0);
                    }
                    s.undo.push(old.layout);
                }
                s.error = None;
                true
            },
        }
    }
    pub fn change(&self, f: impl FnOnce(&mut Library)) -> Result<(), String> {
        let mut next = self.0.borrow().current.clone();
        f(Rc::make_mut(&mut next.layout));
        self.save(next, false)
    }
    pub fn undo(&self) -> Result<(), String> {
        let mut next = self.0.borrow().current.clone();
        let revision = next.layout.revision;
        next.layout = self
            .0
            .borrow()
            .undo
            .last()
            .cloned()
            .ok_or("Nothing to undo")?;
        Rc::make_mut(&mut next.layout).revision = revision;
        self.save(next, true)
    }
    pub fn apply_button(
        &self,
        layout: Library,
        script: Option<Script>,
        old: Option<&Script>,
    ) -> Result<(), String> {
        let mut next = self.0.borrow().current.clone();
        next.layout = Rc::new(layout);
        if let Some(s) = script {
            check_script(&s)?;
            if next.scripts.get(&s.id) != old {
                return Err("The script has changed. Reopen it.".into());
            }
            for grant in s.grants.split_whitespace() {
                if !self.0.borrow().commands.contains_key(grant)
                    && !(grant == turnstone::controls::page_zoom::SET && self.0.borrow().commands.contains_key("page:zoom-reset")) {
                    return Err(format!("Unavailable permission: {grant}"));
                }
            }
            next.scripts.insert(s.id.clone(), s);
        }
        self.save(next, false)
    }
    fn save(&self, mut next: Record, undo: bool) -> Result<(), String> {
        Rc::make_mut(&mut next.layout).restore_operations();
        validate(&next.layout)?;
        let mut s = self.0.borrow_mut();
        let (db, key) = s.owner.clone().ok_or("No writable personal store")?;
        if db.is_read_only() {
            return Err("Read-only workspace".into());
        }
        if s.pending {
            return Err("An edit is still saving".into());
        }
        let revision = s.current.layout.revision;
        if next.layout.revision != revision {
            return Err("Layout changed. Reopen this edit.".into());
        }
        Rc::make_mut(&mut next.layout).revision =
            revision.checked_add(1).ok_or("Revision exhausted")?;
        let bytes = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
        let personal = self.clone();
        s.pending = true;
        // The workspace writer lease serializes the revision check and this
        // single record commit. Secondary windows submit to the same owner.
        wasm_bindgen_futures::spawn_local(async move {
            let result = async {
                if read(&db, &key).await?.layout.revision != revision {
                    return Err("Layout changed in another window. Reload before saving.".into());
                }
                db.apply(&[WriteOp::Put { key, value: bytes }])
                    .await
                    .map_err(|e| e.to_string())?;
                Ok((next, undo))
            }
            .await;
            personal.0.borrow_mut().complete = Some(result);
        });
        Ok(())
    }
}
