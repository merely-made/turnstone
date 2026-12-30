use super::{GraphId, WorkspaceRecord};
use crate::application::Application;
use platen::Workbench;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::Write as ArrangementWrite;
pub mod history;
mod editor;
mod opening;
mod placement;
pub use editor::view;
pub use opening::Opening;
use placement::Placement;
pub use placement::{Restored, Workspace};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Create(String),
    Open(String),
    Edit(String),
    Capture,
    OpensOn(Opening),
    Undo,
    Redo,
    Discard,
    Apply,
}

impl cambium::Action for Command {}

pub enum Outcome {
    Changed,
    Save(Value),
    Open(Box<Restored>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    names: Vec<(String, Option<String>)>,
    choices: Vec<(Opening, &'static str)>,
    draft: Option<Preview>,
    notice: Option<String>,
    busy: bool,
    broken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Preview {
    name: String,
    opening: Opening,
    undo: bool,
    redo: bool,
    changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    version: u32,
    workspace: String,
    graph: GraphId,
    layouts: BTreeMap<String, Placement>,
}

fn decode(value: &Value) -> Result<Catalog, String> {
    let saved: Catalog = serde_json::from_value(value.clone())
        .map_err(|e| format!("Cannot read named arrangements: {e}"))?;
    if saved.version != 1 {
        return Err("Unrecognized named arrangement version".into());
    }
    Ok(saved)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Draft {
    name: String,
    previous: Vec<Placement>,
    current: Placement,
    next: Vec<Placement>,
    baseline: Option<Placement>,
}

impl Draft {
    fn replace(&mut self, next: Placement) {
        if self.current != next {
            self.previous
                .push(std::mem::replace(&mut self.current, next));
            self.next.clear();
        }
    }

    fn undo(&mut self, redo: bool) {
        let (take, keep) = if redo {
            (&mut self.next, &mut self.previous)
        } else {
            (&mut self.previous, &mut self.next)
        };
        if let Some(step) = take.pop() {
            keep.push(std::mem::replace(&mut self.current, step));
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Editor {
    draft: Option<Draft>,
    notice: Option<String>,
    saving: bool,
}

impl Editor {
    pub fn controls(&self, saved: Option<&Value>, app: &Application) -> Controls {
        let mut result = Controls {
            choices: Opening::choices(app),
            busy: self.saving,
            notice: self.notice.clone(),
            draft: self.draft.as_ref().map(|draft| Preview {
                name: draft.name.clone(),
                opening: draft.current.opening(),
                undo: !draft.previous.is_empty(),
                redo: !draft.next.is_empty(),
                changed: draft.baseline.as_ref() != Some(&draft.current),
            }),
            ..Default::default()
        };
        if let Some(value) = saved {
            match value.get("layouts").and_then(Value::as_object) {
                Some(layouts) if value["version"] == 1 => {
                    for (name, layout) in layouts {
                        // Warn before Open can replace the Arrange pane itself.
                        let warning = layout
                            .get("opens_on")
                            .and_then(|value| serde_json::from_value::<Opening>(value.clone()).ok())
                            .and_then(|choice| choice.warning(&result.choices));
                        result.names.push((name.clone(), warning));
                    }
                },
                _ => {
                    result.broken = true;
                    result.notice = Some("Cannot read the saved arrangements".into());
                },
            }
        }
        result
    }

    pub fn notice(&mut self, message: String) {
        self.notice = Some(message);
    }

    pub fn finish_save(&mut self, result: Result<(), String>) {
        if !self.saving {
            return;
        }
        self.saving = false;
        match result {
            Ok(()) => {
                self.draft = None;
                self.notice("Arrangement saved".into());
            },
            Err(error) => self.notice(format!("Could not save arrangement: {error}")),
        }
    }

    pub fn command(
        &mut self,
        command: Command,
        saved: Option<&Value>,
        context: Workspace<'_>,
    ) -> Result<Outcome, String> {
        let result = self.update(command, saved, &context);
        if let Err(error) = &result {
            self.notice(error.clone());
        }
        result
    }

    fn update(
        &mut self,
        command: Command,
        saved: Option<&Value>,
        context: &Workspace<'_>,
    ) -> Result<Outcome, String> {
        if self.saving {
            return Err("Waiting for the previous arrangement write".into());
        }
        self.notice = None;
        if command == Command::Discard {
            self.draft = None;
            return Ok(Outcome::Changed);
        }
        let mut catalog = match saved {
            Some(data) => decode(data)?,
            None => Catalog {
                version: 1,
                workspace: context.app.workspace_key(),
                graph: context.graph,
                layouts: BTreeMap::new(),
            },
        };
        if catalog.workspace != context.app.workspace_key() || catalog.graph != context.graph {
            return Err("Arrangements belong to another workspace or graph".into());
        }
        if let Some(draft) = &mut self.draft {
            match command {
                Command::Undo | Command::Redo => draft.undo(command == Command::Redo),
                Command::Capture => {
                    let mut next = context.capture()?;
                    next.opens_on = Some(draft.current.opening());
                    draft.replace(next);
                },
                Command::OpensOn(choice) => {
                    if let Some(reason) = choice.warning(&Opening::choices(context.app)) {
                        return Err(reason);
                    }
                    if choice != draft.current.opening() {
                        let mut next = draft.current.clone();
                        next.opens_on = Some(choice);
                        draft.replace(next);
                    }
                },
                Command::Apply => {
                    if catalog.layouts.get(&draft.name) != draft.baseline.as_ref() {
                        return Err("The saved arrangement changed during this edit".into());
                    }
                    context.open(&draft.current)?;
                    catalog
                        .layouts
                        .insert(draft.name.clone(), draft.current.clone());
                    let value = serde_json::to_value(catalog).map_err(|e| e.to_string())?;
                    self.saving = true;
                    self.notice("Saving arrangement…".into());
                    return Ok(Outcome::Save(value));
                },
                _ => return Err("Apply or discard the active draft first".into()),
            }
        } else {
            let opening = matches!(&command, Command::Open(_));
            let (name, baseline, current) = match command {
                Command::Create(name) => {
                    let name = name.trim().to_owned();
                    if name.is_empty() || name.chars().any(char::is_control) {
                        return Err("Enter an arrangement name".into());
                    }
                    if catalog.layouts.contains_key(&name) {
                        return Err(format!("Use Edit to change {name}"));
                    }
                    (name, None, context.capture()?)
                },
                Command::Edit(name) | Command::Open(name) => {
                    let layout = catalog
                        .layouts
                        .remove(&name)
                        .ok_or_else(|| format!("No arrangement named {name}"))?;
                    if opening {
                        let mut restored = context.open(&layout)?;
                        self.notice = context.choose_opening(&layout, &mut restored.frame)?;
                        return Ok(Outcome::Open(Box::new(restored)));
                    }
                    (name, Some(layout.clone()), layout)
                },
                _ => return Err("Choose an arrangement to edit first".into()),
            };
            self.draft = Some(Draft {
                name,
                baseline,
                current,
                previous: Vec::new(),
                next: Vec::new(),
            });
        }
        Ok(Outcome::Changed)
    }
}

#[cfg(test)]
mod tests;
