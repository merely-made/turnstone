use super::Shell;
use super::clip_reading::PendingClipRead;
use crate::action::{Effect, Update};
use crate::retained_clip::owner_worker::{Custody, Pending};
use crate::shared_sessions::{Command, SharedCopies};
use eidetic::ManifestId;
use pandect::SessionId;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;

type Reader = (uuid::Uuid, String);
type Packing = (SessionId, ManifestId, Pending<Result<Vec<u8>, String>>);

#[derive(Default)]
pub(super) struct SharedClips {
    wanted: VecDeque<(SessionId, ManifestId)>,
    packing: Option<Packing>,
    readers: HashMap<ManifestId, Vec<Reader>>,
    fetched: HashSet<ManifestId>,
    arriving: Vec<(ManifestId, Pending<Result<(), String>>)>,
}

fn finished<T>(pending: &Pending<Result<T, String>>) -> Option<Result<T, String>> {
    match pending.try_recv() {
        Ok(response) => Some(response.into_inner()),
        Err(TryRecvError::Disconnected) => Some(Err("Retained clip owner stopped".into())),
        Err(TryRecvError::Empty) => None,
    }
}

impl Shell {
    fn clip_custody(&self) -> Result<Custody, String> {
        let root = self.app.clip_destination()?;
        let identity = self.app.identity.as_ref();
        let binding = self.custody_binding.as_ref();
        let (identity, binding) = identity.zip(binding).ok_or(crate::identity::PENDING)?;
        if !Arc::ptr_eq(identity, &binding.root) {
            return Err(crate::identity::PENDING.into());
        }
        let bound = binding.bound.clone();
        let epoch = bound.epoch().ok_or(crate::identity::PENDING)?;
        Ok(Custody {
            access: crate::research::ClipAccess::from_bound(root, bound),
            epoch,
            policy: crate::retained_clip::limits()?,
            limits: self.app.research.storage_limits()?,
        })
    }

    pub(super) fn want_shared_clips(&mut self, session: SessionId, clips: Vec<ManifestId>) {
        let clips = clips.into_iter().map(|id| (session, id));
        self.shared_clips.wanted.extend(clips);
    }

    pub(super) fn pump_shared_clips(&mut self) {
        self.pack_shared_clips();
        for (id, pending) in std::mem::take(&mut self.shared_clips.arriving) {
            match finished(&pending) {
                Some(kept) => self.shared_clip_arrived(id, kept),
                None => self.shared_clips.arriving.push((id, pending)),
            }
        }
    }

    fn pack_shared_clips(&mut self) {
        if let Some((session, id, pending)) = self.shared_clips.packing.take() {
            match finished(&pending) {
                None => self.shared_clips.packing = Some((session, id, pending)),
                Some(Ok(packed)) => {
                    if let Some(sender) = &self.shared_sessions {
                        sender.commands.command(Command::KeepClip {
                            local: session,
                            id,
                            packed,
                            now_ms: crate::denizen::now_ms(),
                        });
                    }
                },
                Some(Err(reason)) => tracing::info!(%reason, "a clip is not shared from here"),
            }
        }
        if self.shared_clips.packing.is_some() || self.shared_clips.wanted.is_empty() {
            return;
        }
        let Ok(custody) = self.clip_custody() else {
            return;
        };
        if let Some((session, id)) = self.shared_clips.wanted.pop_front() {
            match self.clip_owner.pack(id, custody) {
                Ok(pending) => self.shared_clips.packing = Some((session, id, pending)),
                Err(reason) => {
                    tracing::debug!(%reason, "a clip waits to be packed");
                    self.shared_clips.wanted.push_back((session, id));
                },
            }
        }
    }

    pub(super) fn shared_clip_was_read(&mut self, id: ManifestId) {
        self.shared_clips.fetched.remove(&id);
    }

    pub(super) fn fetch_shared_clip(&mut self, node: uuid::Uuid, read: &PendingClipRead) -> bool {
        let Some(sender) = &self.shared_sessions else {
            return false;
        };
        let session = self.app.session_id;
        if self.shared_clips.fetched.remove(&read.id)
            || !SharedCopies::under(&self.app.data_root).has(session)
        {
            return false;
        }
        let readers = self.shared_clips.readers.entry(read.id).or_default();
        if readers.is_empty() {
            sender
                .commands
                .command(Command::FetchClip(session, read.id));
        }
        readers.push((node, read.url.clone()));
        true
    }

    pub(super) fn shared_clip_fetched(&mut self, id: ManifestId, fetched: Result<Vec<u8>, String>) {
        let kept = fetched.and_then(|packed| {
            let custody = self.clip_custody()?;
            let now_ms = crate::denizen::now_ms();
            let unpacked = self.clip_owner.unpack(id, packed, now_ms, custody)?;
            Ok(unpacked)
        });
        match kept {
            Ok(pending) => self.shared_clips.arriving.push((id, pending)),
            Err(reason) => self.shared_clip_arrived(id, Err(reason)),
        }
    }

    fn shared_clip_arrived(&mut self, id: ManifestId, kept: Result<(), String>) {
        let readers = self.shared_clips.readers.remove(&id).unwrap_or_default();
        for (node, url) in readers {
            let canvases = &self.app.graph_runtimes;
            let shown = canvases
                .graph_containing_member(node)
                .and_then(|graph| canvases.canvas(graph))
                .is_some_and(|canvas| crate::browse::still_current(canvas, node, &url));
            if !shown {
                continue;
            }
            let effects = match &kept {
                Ok(()) => {
                    self.shared_clips.fetched.insert(id);
                    vec![Effect::SpawnContent { node, url }]
                },
                Err(reason) => self.app.apply_update(Update::ContentFailed {
                    node,
                    error: format!("This clip was kept on another device: {reason}"),
                }),
            };
            self.run_effects(effects);
        }
    }
}
