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
