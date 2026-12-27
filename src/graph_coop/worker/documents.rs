use super::*;
use crate::retained_clip::parts::{GuestClip, GuestScope};
use parts::{Action, Anchor, Key, Mode, Relation, Selection, Terms};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

mod custody;
mod offline;
pub(crate) use offline::take_offline_index;
mod placements;
mod projection;
mod window;
pub(crate) use projection::guest_reading;
use projection::{contribution, node};
#[cfg(test)]
mod tests;
pub(crate) use custody::{PartReply, clear_pending};
pub(crate) use custody::take_source;
thread_local! {
    static INBOX:RefCell<Option<Selection>>=const {RefCell::new(None)};
    static RETAIN:RefCell<Option<Retention>>=const {RefCell::new(None)};
    static REOPEN:RefCell<Option<Reopen>>=const {RefCell::new(None)};
}
pub(crate) struct Retention {
    pub origin: GuestClip,
    pub selection: Selection,
    pub reply: PartReply<eidetic::ManifestId>,
}
pub(crate) struct Reopen {
    pub origin: GuestClip,
    pub id: eidetic::ManifestId,
    pub reply: PartReply<Selection>,
}
pub(crate) fn take_retention() -> Option<Retention> {
    RETAIN.with(|slot| slot.take())
}
pub(crate) fn take_reopen() -> Option<Reopen> {
    REOPEN.with(|slot| slot.take())
}

/// The user must still select a destination, review the actual disclosed
/// inventory and confirm. This transfer never chooses a graph or an audience.
pub(crate) fn bring_selection(selection: Selection) -> Result<(), String> {
    selection.validate()?;
    INBOX.with(|slot| {
        if slot.borrow().is_some() {
            return Err("Review or cancel the pending clip at its destination first".into());
        }
        slot.replace(Some(selection));
        Ok(())
    })
}

#[derive(Default)]
pub(crate) struct DocumentPanel {
    source: Option<mpsc::Receiver<Result<String, String>>>,
    binding: Option<custody::Binding>,
    local_dirty: bool,
    positions: HashMap<String, (uuid::Uuid, (f32, f32))>,
    pub open: BTreeMap<Key, Selection>,
    /// The contributor's own reviewed inventory, never a guest cache.
    pub serving: BTreeMap<Key, Selection>,
    publishing: Option<(uuid::Uuid, Key, Selection)>,
    pub draft: Option<parts::Preview>,
    pub attention: parts::Attention,
    pub first: Option<Anchor>,
    windows: BTreeMap<Key, window::Window>,
    pub reveal: Option<Anchor>,
    pub range: Option<Anchor>,
    pub offline: BTreeMap<Key, eidetic::ManifestId>,
    pub local: Option<(Key, Selection)>,
    pub marker: Option<Anchor>,
    pub annotation: Option<offline::Draft>,
    pub local_page: usize,
    pub approved: Vec<parts::Approval>,
    scope: Option<GuestScope>,
    catalog: offline::Catalog,
    copy: Option<(uuid::Uuid, Key, Option<PathBuf>)>,
    retaining: Option<(Key, mpsc::Receiver<Result<eidetic::ManifestId, String>>)>,
    reopening: Option<(Key, mpsc::Receiver<Result<Selection, String>>)>,
}
impl DocumentPanel {
    pub fn refresh(&mut self, data: Option<&Data>, reading: Option<(Key, Selection)>) {
        let Some((data, view)) = data.and_then(|d| Some((d, d.parts.as_ref()?))) else {
            self.open.clear();
            self.windows.clear();
            self.reveal = None;
            self.positions.clear();
            self.first = None;
            self.range = None;
            self.draft = None;
            self.attention.following = None;
            self.copy = None;
            return;
        };
        self.bind_scope(Some(GuestScope {
            graph: *data.graph.as_uuid(),
            owner: view.owner,
            recipient: view.actor,
        }));
        self.catalog.allowed = Some(
            view.items
                .iter()
                .filter(|item| view.can_retain(item.key))
                .map(|item| item.key)
                .collect(),
        );
        self.windows
            .retain(|key, _| view.item(*key).is_ok_and(|i| i.available));
        self.serving.retain(|key, _| {
            view.item(*key)
                .is_ok_and(|item| item.terms.mode == Mode::Live && item.contributor == view.actor)
        });
        self.positions
            .retain(|_, (id, _)| view.associations.iter().any(|a| a.id == *id));
        self.open
            .retain(|key, _| view.item(*key).is_ok_and(|i| i.available));
        self.range = self.range.take().filter(|a| self.open.contains_key(&a.key));
        self.offline.retain(|key, _| view.can_retain(*key));
        self.retaining = self
            .retaining
            .take()
            .filter(|(key, _)| view.can_retain(*key));
        self.reopening = self
            .reopening
            .take()
            .filter(|(key, _)| view.can_retain(*key));
        self.marker = self.marker.take().filter(|a| view.can_retain(a.key));
        self.annotation = self
            .annotation
            .take()
            .filter(|draft| view.can_retain(draft.anchor.key));
        if self
            .local
            .as_ref()
            .is_some_and(|(k, _)| !view.can_retain(*k))
        {
            self.local = None
        }
        if let Some((key, selection)) = reading
            && view.item(key).is_ok_and(|i| i.available)
        {
            self.open.insert(key, selection);
            if let Some(a) = self.reveal.take().filter(|a| a.key == key) {
                self.reveal_point(&a);
            }
        }
        if let Some(a) = self.attention.followed(view, coop::now_ms()) {
            self.reveal_point(a);
        }
        if self
            .first
            .as_ref()
            .is_some_and(|a| !self.open.contains_key(&a.key))
        {
            self.first = None;
        }
    }
    pub fn focused(&self, data: &Data) -> Option<String> {
        let a = self
            .attention
            .followed(data.parts.as_ref()?, coop::now_ms())?;
        Some(if self.open.contains_key(&a.key) {
            node(a.key, &a.target.part)
        } else {
            contribution(a.key)
        })
    }
    pub fn poll(&mut self, status: &mut String) -> bool {
        if let Some(rx) = &self.source {
            match rx.try_recv() {
                Ok(reply) => *status = reply.unwrap_or_else(|error| error),
                Err(mpsc::TryRecvError::Disconnected) => *status = "Map changed".into(),
                Err(mpsc::TryRecvError::Empty) => return false,
            }
            self.source = None;
            return true;
        }
        if self.poll_offline_index(status) {
            return true;
        }
        if std::mem::take(&mut self.local_dirty) {
            return true;
        }
        if let Some((key, rx)) = &self.retaining
            && let Ok(result) = rx.try_recv()
        {
            match result {
                Ok(id) => {
                    self.offline.insert(*key, id);
                    *status = "Kept for offline reading".into()
                },
                Err(e) => *status = e,
            }
            self.retaining = None;
            return true;
        }
        if let Some((key, rx)) = &self.reopening
            && let Ok(result) = rx.try_recv()
        {
            match result {
                Ok(body) => {
                    self.local_page = 0;
                    self.marker = None;
                    self.local = Some((*key, body));
                    *status = "Offline reading".into()
                },
                Err(e) => *status = e,
            }
            self.reopening = None;
            return true;
        }
        false
    }
    pub fn reopen(&mut self, key: Key) -> Result<(), String> {
        let id = *self.offline.get(&key).ok_or("not retained")?;
        let (reply, rx) = mpsc::channel();
        REOPEN.with(|slot| {
            if slot.borrow().is_some() || self.reopening.is_some() {
                return Err("Another offline read is pending".into());
            }
            let reply = self.reply(reply)?;
            slot.replace(Some(Reopen {
                origin: self.origin(key)?,
                id,
                reply,
            }));
            self.reopening = Some((key, rx));
            Ok(())
        })
    }
    pub fn acknowledge(&mut self, update: &mut Update) {
        if update.authorized.is_none() {
            return;
        }
        if self
            .annotation
            .as_ref()
            .is_some_and(|draft| draft.sent == update.authorized)
        {
            self.annotation = None;
            update.status = "Annotation submitted".into();
        }
        if let Some((id, key, selected)) = self.publishing.take()
            && update.authorized == Some(id)
            && let Some(view) = update.data.as_ref().and_then(|data| data.parts.as_ref())
            && view
                .item(key)
                .is_ok_and(|item| item.contributor == view.actor && item.terms.mode == Mode::Live)
        {
            self.serving.insert(key, selected);
        }
        let Some((expected, key, path)) = self.copy.take() else {
            return;
        };
        if update.authorized != Some(expected) {
            return;
        }
        let result = (|| {
            let view = update.data.as_ref().ok_or("graph unavailable")?.parts()?;
            let selected = self.open.get(&key).ok_or("selection unavailable")?;
            if let Some(path) = path {
                if !view.can_export(key) {
                    return Err("export no longer allowed".into());
                }
                let file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .map_err(|e| e.to_string())?;
                serde_json::to_writer(&file, selected).map_err(|e| e.to_string())?;
                file.sync_all().map_err(|e| e.to_string())?;
                update.status = "Exported the approved selection".into();
                return Ok(());
            }
            if !view.can_retain(key) {
                return Err("retention no longer allowed".into());
            }
            let selection = selected.clone();
            let (reply, rx) = mpsc::channel();
            RETAIN.with(|slot| {
                if slot.borrow().is_some() || self.retaining.is_some() {
                    return Err("Another retention is pending".into());
                }
                slot.replace(Some(Retention {
                    origin: self.origin(key)?,
                    selection,
                    reply: self.reply(reply)?,
                }));
                self.retaining = Some((key, rx));
                Ok(())
            })
        })();
        if let Err(e) = result {
            update.status = e
        }
    }
}

impl Panel {
    pub(crate) fn preview_parts(&mut self, selection: Selection) -> Result<(), String> {
        if !self.documents.current() {
            return Err("Profile changed".into());
        }
        let data = self
            .update
            .data
            .as_ref()
            .ok_or("Choose a connected graph")?;
        let view = data.parts()?;
        self.documents.draft = Some(data.preview(
            selection,
            Terms {
                mode: Mode::Live,
                point: false,
                retain: false,
                export: false,
            },
            BTreeSet::from([view.actor, view.owner]),
            None,
        )?);
        Ok(())
    }
    pub fn pending_clip(&self) -> bool {
        self.documents.current() && INBOX.with(|slot| slot.borrow().is_some())
    }

    pub fn cancel_pending_clip(&mut self) -> Result<(), String> {
        if !self.pending_clip() {
            return Err("No pending clip for this profile".into());
        }
        INBOX.with(|slot| slot.take());
        self.update.status = "Clip kept private".into();
        Ok(())
    }

    pub fn bring(&mut self, replaces: Option<Key>) -> Result<(), String> {
        if self.documents.draft.is_some() {
            return Err("Finish the current review".into());
        }
        INBOX.with(|slot| {
            let selection = slot.borrow().clone().ok_or("Select a clip on Map first")?;
            self.preview_parts(selection)?;
            if replaces.is_some() {
                self.revise(|p| p.replaces = replaces)?;
            }
            slot.take();
            Ok(())
        })
    }
    pub fn revise(&mut self, edit: impl FnOnce(&mut parts::Publication)) -> Result<(), String> {
        let mut publication = self
            .documents
            .draft
            .as_ref()
            .ok_or("preview unavailable")?
            .publication()
            .clone();
        edit(&mut publication);
        let data = self.update.data.as_ref().ok_or("graph unavailable")?;
        self.documents.draft = Some(data.preview(
            publication.selection,
            publication.terms,
            publication.audience,
            publication.replaces,
        )?);
        Ok(())
    }
    pub fn confirm(&mut self) -> Result<(), String> {
        let command = self
            .documents
            .draft
            .take()
            .ok_or("Review the selection")?
            .confirm(self.update.data.as_ref().ok_or("graph unavailable")?)?;
        self.documents.publishing = match &command.action {
            Action::Publish(p) if p.terms.mode == Mode::Live => {
                Some((command.request, p.key, p.selection.clone()))
            },
            _ => None,
        };
        self.send(Command::Parts(Box::new(command)));
        Ok(())
    }
    pub fn part(&mut self, action: Action) -> Result<(), String> {
        let cmd = self
            .update
            .data
            .as_ref()
            .ok_or("graph unavailable")?
            .part_command(action)?;
        if let Action::Authorize { key, export } = cmd.action {
            self.documents.copy = Some((
                cmd.request,
                key,
                export.then(|| PathBuf::from(self.inputs[5].text())),
            ));
        }
        self.send(Command::Parts(Box::new(cmd)));
        Ok(())
    }
}

pub(super) type ReadingResult = Result<(Data, Option<(Key, Selection)>), String>;
pub(super) async fn owner_send(
    client: &mut AppBrokerClient,
    session: &chirograph::ProjectionRequest,
    observed: &mut (scenotime::SceneEpoch, scenotime::Revision),
    command: parts::Command,
) -> ReadingResult {
    let mut last = None;
    for packet in parts::packets(&command, session.session.clone())? {
        let request = control::Request::Packet {
            graph: pandect::SessionId::from_uuid(command.graph),
            packet,
        };
        last = Some(owner_call(client, session, request, observed).await?.data);
    }
    Ok((last.ok_or("empty transfer")?, None))
}
pub(super) async fn owner_read(
    client: &mut AppBrokerClient,
    session: &chirograph::ProjectionRequest,
    observed: &mut (scenotime::SceneEpoch, scenotime::Revision),
    graph: pandect::SessionId,
    key: Key,
) -> ReadingResult {
    let entry = owner_call(client, session, control::Request::Read { graph }, observed).await?;
    let mut download =
        parts::Download::new(session.session.clone(), entry.data.parts()?.item(key)?)?;
    loop {
        let request = control::Request::Chunk {
            graph,
            request: download.next_request(),
        };
        let reply = owner_call(client, session, request, observed).await?;
        if let Some(selection) = download.accept(&reply.chunk.ok_or("missing reading chunk")?)? {
            return Ok((reply.data, Some((key, selection))));
        }
    }
}
