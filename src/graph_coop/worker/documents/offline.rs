//! Resolve only the current actor's sealed, retained copies. No query includes
//! a raw invitation or sends a retained reading to the collection.
use super::*;
use std::collections::VecDeque;
type Listing = BTreeMap<Key, eidetic::ManifestId>;

thread_local! {
    static LIST:RefCell<VecDeque<OfflineIndex>>=const{RefCell::new(VecDeque::new())};
}

pub(crate) struct OfflineIndex {
    pub scope: GuestScope,
    pub reply: PartReply<Listing>,
}
pub(crate) fn take_offline_index() -> Option<OfflineIndex> {
    LIST.with(|q| q.borrow_mut().pop_front())
}
pub(super) fn clear() {
    LIST.with(|q| q.borrow_mut().clear());
}

#[derive(Default)]
pub(super) struct Catalog {
    pending: Option<mpsc::Receiver<Result<Listing, String>>>,
    pub(super) allowed: Option<BTreeSet<Key>>,
}

impl DocumentPanel {
    pub(crate) fn bind_scope(&mut self, scope: Option<GuestScope>) {
        if self.scope == scope {
            return;
        }
        if self.scope.is_some() {
            let binding = self.binding.take();
            *self = Self {
                binding,
                ..Default::default()
            };
        }
        self.scope = scope;
        if scope.is_some() {
            let _ = self.reload_offline_index();
        }
    }
    pub fn reload_offline_index(&mut self) -> Result<(), String> {
        let scope = self.scope.ok_or("No verified invitation")?;
        if self.catalog.pending.is_some() {
            return Err("Offline list is loading".into());
        }
        if !self.current() {
            return Err("Profile changed".into());
        }
        let (tx, rx) = mpsc::channel();
        let reply = self.reply(tx)?;
        self.catalog.pending = Some(rx);
        LIST.with(|q| q.borrow_mut().push_back(OfflineIndex { scope, reply }));
        self.redraw_local();
        Ok(())
    }
    pub fn has_scope(&self) -> bool {
        self.scope.is_some()
    }
    pub(super) fn origin(&self, key: Key) -> Result<GuestClip, String> {
        Ok(GuestClip {
            scope: self.scope.ok_or("No verified contribution")?,
            key,
        })
    }
    pub(super) fn poll_offline_index(&mut self, status: &mut String) -> bool {
        let Some(rx) = &self.catalog.pending else {
            return false;
        };
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => *status = "Offline list unavailable".into(),
            Ok(Err(e)) => *status = e,
            Ok(Ok(listing)) => {
                // A retention completing while an earlier query was queued
                // wins. Never restore an entry an intervening view denied.
                for (key, id) in listing {
                    if self
                        .catalog
                        .allowed
                        .as_ref()
                        .is_none_or(|granted| granted.contains(&key))
                    {
                        self.offline.entry(key).or_insert(id);
                    }
                }
            },
        }
        self.catalog.pending = None;
        true
    }
}

pub(crate) struct Draft {
    pub origin: GuestClip,
    pub anchor: Anchor,
    pub text: String,
    pub(super) sent: Option<uuid::Uuid>,
}

impl DocumentPanel {
    pub const OFFLINE_PAGE: usize = 12;

    /// Offline navigation reads only the local approved copy. In particular,
    /// no local Point is ever queued for delivery on reconnect.
    pub fn local_point(&mut self, target: Anchor) -> Result<(), String> {
        let (key, body) = self.local.as_ref().ok_or("Reopen the offline selection")?;
        if !self.current() || target.key != *key || !body.resolves(&target.target) {
            return Err("Target is outside this retained selection".into());
        }
        let index = body
            .reading
            .parts
            .iter()
            .position(|p| p.id == target.target.part)
            .ok_or("Part unavailable")?;
        self.local_page = index / Self::OFFLINE_PAGE * Self::OFFLINE_PAGE;
        self.marker = Some(target);
        self.redraw_local();
        Ok(())
    }

    pub fn local_draft(&mut self, anchor: Anchor, note: &str) -> Result<(), String> {
        let text = note.trim();
        if text.is_empty() {
            return Err("Enter your note first".into());
        }
        if self.annotation.is_some() {
            return Err("Finish or discard the existing private draft".into());
        }
        self.local_point(anchor.clone())?;
        self.annotation = Some(Draft {
            origin: self.origin(anchor.key)?,
            anchor,
            text: text.to_owned(),
            sent: None,
        });
        Ok(())
    }

    pub fn offline_submission(&self, data: &Data) -> Result<&Draft, String> {
        let draft = self.annotation.as_ref().ok_or("No private draft")?;
        let key = draft.anchor.key;
        let view = data.parts()?;
        let origin = GuestClip {
            scope: GuestScope {
                graph: *data.graph.as_uuid(),
                owner: view.owner,
                recipient: view.actor,
            },
            key,
        };
        if !self.current() || origin != draft.origin || self.origin(key)? != origin {
            return Err("Reconnect under this draft's original guest identity".into());
        }
        if !view.permissions.annotate || !view.can_retain(key) || !view.item(key)?.available {
            return Err("You cannot annotate this revision now".into());
        }
        if !self
            .local
            .as_ref()
            .is_some_and(|(read, body)| *read == key && body.resolves(&draft.anchor.target))
        {
            return Err("Reopen this draft's approved revision first".into());
        }
        Ok(draft)
    }
}
impl Panel {
    pub fn submit_offline_draft(&mut self) -> Result<(), String> {
        let data = self.update.data.as_ref().ok_or("Reconnect first")?;
        let draft = self.documents.offline_submission(data)?;
        let cmd = data.part_command(Action::Associate {
            anchors: vec![draft.anchor.clone()],
            kind: Relation::Annotation(draft.text.clone()),
        })?;
        let id = cmd.request;
        if !self.send(Command::Parts(Box::new(cmd))) {
            return Err("Co-op worker stopped".into());
        }
        if let Some(draft) = &mut self.documents.annotation {
            draft.sent = Some(id);
        }
        Ok(())
    }
}
