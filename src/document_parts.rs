//! Per-Map appearances. A reader owns the bytes and a saved association owns
//! only its exact target. Unfolding and moving do not edit the graph.
use crate::panes::PaneId;
use cartography::{
    canvas::{BoardRect, Canvas},
    document_map::{DocumentMap, DropResult, Labels, Layout, Mark, Offer},
};
pub use chirograph::document::{Reading, Selector, Target};
#[cfg(target_arch = "wasm32")]
pub use document_readers::{Source, native, reveal_in_session, session_targets, with_document};
pub mod observation;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};
use uuid::Uuid;
mod accessible;
mod actions;
pub use actions::{link_address, selected_text};
pub mod associations;
pub mod citation;
mod commands;
mod lifetime;
mod policy;
pub use policy::{Limits, capabilities};
pub mod guest_target;
pub mod media;
#[cfg(test)]
mod occurrence_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod crossing_tests;
mod painting;
mod read_selection;
pub use read_selection::native_reveal_candidate;
pub mod retention;
mod reveal;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod scale;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug)]
pub enum Job {
    Expand(Uuid, bool),
    Clip(Vec<Target>, Option<String>),
    Crop(media::Crop),
    Link(Target, Target),
    OpenLink(Target),
    Tag(Target, String),
    Note(Target, String),
    Copy(Vec<Target>),
    Read(Uuid, Option<Target>),
    FromRead(Uuid),
    Insert(Target),
    #[cfg(target_arch = "wasm32")]
    EditNote(Uuid, Target),
    #[cfg(all(feature = "authoring", not(target_arch = "wasm32")))]
    Pair(Uuid),
    Return(Uuid),
    Group(Vec<Uuid>),
    Members(Uuid, bool),
    Ungroup(Uuid),
    ClipsHere(Uuid),
    Browse(Uuid),
    Visit(Uuid),
    Undo(Uuid),
    Remember(Uuid),
}
#[derive(Default)]
pub struct Views {
    panes: HashMap<PaneId, View>,
}
impl Views {
    pub fn remove(&mut self, pane: PaneId) {
        self.panes.remove(&pane);
    }
    pub fn take(&mut self, pane: PaneId) -> View {
        self.panes.remove(&pane).unwrap_or_default()
    }
    pub fn put(&mut self, pane: PaneId, view: View) {
        self.panes.insert(pane, view);
    }
    pub fn get(&mut self, pane: PaneId) -> &mut View {
        self.panes.entry(pane).or_default()
    }
    pub fn drain(&mut self) -> Vec<(PaneId, Job)> {
        let mut jobs = Vec::new();
        for (pane, view) in &mut self.panes {
            jobs.extend(view.jobs.drain(..).map(|job| (*pane, job)))
        }
        jobs
    }
    pub fn press(&mut self, pane: PaneId, x: f32, y: f32) -> bool {
        let v = self.get(pane);
        let Some(action) = v.pick(x, y) else {
            return v.selection_reader.is_some();
        };
        v.drag = Some((action, [x, y], [x, y]));
        true
    }
    pub fn cancel(&mut self, pane: PaneId) -> bool {
        self.get(pane).drag.take().is_some()
    }
    pub fn moved(&mut self, pane: PaneId, x: f32, y: f32) -> bool {
        if self.reading_selection(pane) {
            return true;
        }
        if let Some((_, _, to)) = &mut self.get(pane).drag {
            *to = [x, y];
            true
        } else {
            false
        }
    }
    pub fn release(&mut self, pane: PaneId, x: f32, y: f32) -> bool {
        let v = self.get(pane);
        let Some((action, [sx, sy], _)) = v.drag.take() else {
            return v.selection_reader.is_some();
        };
        if (x - sx).hypot(y - sy) > 5. {
            if let Hit::Item(member, o) = action
                && let Some(m) = v.maps.get_mut(&member)
            {
                let (w, h) = v.size;
                let accepted = x >= 0. && y >= 0. && x < w && y < h;
                match m.release(&o, x, y, accepted) {
                    DropResult::Clip(target) => {
                        if v.ordered.contains(&target) {
                            v.command(member, "Clip")
                        } else if let Some(exact) = m.target(&o, v.this_use) {
                            v.jobs.push(Job::Clip(vec![exact], None))
                        } else {
                            v.status = "This use requires a specific inclusion".into();
                        }
                    },
                    DropResult::Move => {
                        v.status = "Position pinned in this view".into();
                        v.jobs.push(Job::Remember(member));
                    },
                    DropResult::Cancel => v.status = "Drop cancelled".into(),
                }
            }
        } else if v.pick(x, y).as_ref() == Some(&action) {
            v.activate(action)
        }
        true
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hit {
    Open(Uuid),
    Item(Uuid, Offer),
    Command(Uuid, &'static str),
}
#[derive(Default)]
pub struct View {
    pub maps: BTreeMap<Uuid, DocumentMap>,
    bindings: BTreeMap<Uuid, lifetime::MemberBinding>,
    visible: Vec<Uuid>,
    closed: Vec<Uuid>,
    pub limits: Limits,
    active: Option<Uuid>,
    selection_reader: Option<read_selection::Selection>,
    generation: u64,
    ordered: Vec<Target>,
    current: Option<Offer>,
    buttons: Vec<(BoardRect, Hit)>,
    drag: Option<(Hit, [f32; 2], [f32; 2])>,
    labels: Option<Labels>,
    pub status: String,
    pub jobs: Vec<Job>,
    pub size: (f32, f32),
    toolbar: usize,
    extend: bool,
    this_use: bool,
    pub following: bool,
    pub crossing: BTreeMap<Uuid, Vec<(Target, Target)>>,
    annotations: BTreeMap<Uuid, associations::Notes>,
    #[cfg(target_arch = "wasm32")]
    pub references: BTreeMap<Uuid, (usize, chirograph::document::Bound, Option<Target>)>,
    #[cfg(target_arch = "wasm32")]
    pub reference_cursor: Option<Uuid>,
    input: Option<(&'static str, String)>,
}
impl View {
    pub fn install(&mut self, member: Uuid, r: Reading) -> Result<(), String> {
        self.generation += 1;
        let mut map = DocumentMap::new(Arc::new(r), self.generation)?;
        map.depth_limit = self.limits.depth;
        if let [root] = map.reading().roots.as_slice() {
            map.arrangement
                .expanded
                .insert(cartography::document_map::Placement {
                    root: root.clone(),
                    path: vec![],
                });
        }
        self.retire_selection(member);
        if let Some(old) = self.maps.insert(member, map) {
            self.ordered.retain(|t| &t.edition != old.edition());
        }
        self.activate_member(member);
        let reading = self.maps[&member].reading();
        self.status = format!(
            "{} part{} · {}{}",
            reading.parts.len(),
            if reading.parts.len() == 1 { "" } else { "s" },
            reading.edition.representation,
            reading
                .limitations
                .first()
                .map_or(String::new(), |s| format!(" · Partial: {s}"))
        );
        Ok(())
    }
    fn activate_member(&mut self, member: Uuid) {
        self.current = None;
        self.active = Some(member);
        self.closed.retain(|m| *m != member);
        self.visible.retain(|m| *m != member);
        self.visible.push(member);
    }
    fn pick(&self, x: f32, y: f32) -> Option<Hit> {
        self.buttons
            .iter()
            .rev()
            .find(|(b, _)| x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height)
            .map(|(_, h)| h.clone())
            .or_else(|| {
                if self.selection_reader.is_some() {
                    return None;
                }
                self.visible
                    .iter()
                    .rev()
                    .find_map(|m| self.maps.get(m)?.hit(x, y).map(|o| Hit::Item(*m, o)))
            })
    }
    fn activate(&mut self, hit: Hit) {
        if self.selection_reader.is_some() {
            if let Hit::Command(_, name) = hit {
                self.read_command(name);
            }
            return;
        }
        match hit {
            Hit::Open(id) => {
                if self.maps.contains_key(&id) {
                    self.activate_member(id)
                } else {
                    self.jobs.push(Job::Expand(id, false))
                }
            },
            Hit::Command(id, cmd) => {
                self.active = Some(id);
                self.command(id, cmd)
            },
            Hit::Item(id, offer) => {
                if !self.visible.contains(&id)
                    || !self.maps.get(&id).is_some_and(|map| map.current(&offer))
                {
                    self.status = "Part appearance changed · choose again".into();
                    return;
                }
                self.active = Some(id);
                if self.current.as_ref() == Some(&offer) && !self.extend {
                    self.command(id, "Expand");
                    return;
                }
                if !self.extend {
                    self.ordered.clear();
                    for m in self.maps.values_mut() {
                        m.selected.clear()
                    }
                }
                let Some(map) = self.maps.get_mut(&id) else {
                    return;
                };
                let Some(t) = map.target(&offer, self.this_use) else {
                    self.status = "This use requires a specific inclusion".into();
                    return;
                };
                map.select(&offer, self.this_use, self.extend);
                if let Some(i) = self.ordered.iter().position(|k| k == &t) {
                    self.ordered.remove(i);
                } else {
                    self.ordered.push(t);
                }
                self.current = Some(offer.clone());
                if let Some(p) = map.part(&offer.target) {
                    self.status = format!(
                        "{} · {} · {} · {} selected · {}",
                        if self.this_use { "This use" } else { "Part" },
                        p.kind,
                        p.id,
                        self.ordered.len(),
                        p.text.as_deref().unwrap_or(&p.label)
                    );
                }
            },
        }
    }
    pub fn key(&mut self, focus: Option<Uuid>, key: &str) -> bool {
        if self.read_key(key) {
            return true;
        }
        if let Some((name, field)) = &mut self.input {
            match key {
                "Escape" => self.input = None,
                "Backspace" => {
                    field.pop();
                },
                "Enter" => {
                    let (name, value) = self.input.take().unwrap();
                    if let Err(e) = self.submit(name, &value) {
                        self.status = e
                    }
                },
                s if s.chars().count() == 1 && field.len() < 8192 => field.push_str(s),
                _ => {
                    let _ = name;
                },
            }
            return true;
        }
        if key == "Parts" || key.eq_ignore_ascii_case("p") {
            if let Some(m) = focus {
                self.activate(Hit::Open(m));
                return true;
            }
            return false;
        }
        let Some(id) = self.active else { return false };
        let Some(map) = self.maps.get(&id) else {
            return false;
        };
        match key {
            "Down" | "Up" => {
                let i = self
                    .current
                    .as_ref()
                    .and_then(|o| map.rows.iter().position(|r| r.place == o.place));
                let i = match key {
                    "Up" => i.map_or(map.rows.len().saturating_sub(1), |n| n.saturating_sub(1)),
                    _ => i.map_or(0, |n| n + 1),
                };
                if let Some(row) = map.rows.get(i) {
                    self.activate(Hit::Item(id, map.offer(row)))
                }
            },
            "Escape" => {
                if self.drag.take().is_none() {
                    self.command(id, "Close")
                }
            },
            "Enter" => self.command(id, "Expand"),
            " " => self.command(id, "Multi"),
            "c" => self.command(id, "Clip"),
            "s" => self.command(id, "Share"),
            "l" => self.command(id, "Link"),
            "m" => self.command(id, "Mix"),
            "/" => self.command(id, "Find"),
            _ => return false,
        }
        true
    }
}
