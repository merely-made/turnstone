use super::*;
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};

thread_local! {
    static BINDINGS:RefCell<Vec<Weak<BindingInner>>>=const{RefCell::new(Vec::new())};
    static SOURCE:RefCell<Option<SourceRequest>>=const{RefCell::new(None)};
}

pub(crate) struct SourceRequest {
    pub origin: crate::document_parts::associations::ReturnRequest,
    pub reply: PartReply<String>,
}

pub(crate) fn take_source() -> Option<SourceRequest> {
    SOURCE.with(|slot| slot.take()).filter(|r| {
        r.reply
            .binding
            .upgrade()
            .is_some_and(|b| b.active.load(Ordering::Acquire))
    })
}

impl Panel {
    pub fn show_original(&mut self, id: uuid::Uuid, endpoint: &Anchor) -> Result<(), String> {
        if !self.documents.current() {
            return Err("Profile changed".into());
        }
        let view = self
            .update
            .data
            .as_ref()
            .ok_or("Collection closed")?
            .parts()?;
        let body = self
            .documents
            .open
            .get(&endpoint.key)
            .ok_or("Reveal the approved selection first")?;
        let origin = crate::document_parts::associations::ReturnRequest::association(
            view, id, endpoint, body,
        )?;
        let (tx, rx) = mpsc::channel();
        let reply = self.documents.reply(tx)?;
        SOURCE.with(|slot| {
            if self.documents.source.is_some() || slot.borrow().is_some() {
                return Err("Wait for the private Map".into());
            }
            self.documents.source = Some(rx);
            slot.replace(Some(SourceRequest { origin, reply }));
            self.documents.redraw_local();
            Ok(())
        })
    }
}

struct BindingInner {
    active: AtomicBool,
    wake: armillary::Wake,
    stop: Option<mpsc::Sender<(u64, Command)>>,
}
pub(super) struct Binding(Arc<BindingInner>);
pub(crate) struct PartReply<T> {
    sender: mpsc::Sender<Result<T, String>>,
    binding: Weak<BindingInner>,
}
impl<T> PartReply<T> {
    pub fn send(self, value: Result<T, String>) -> Result<(), mpsc::SendError<Result<T, String>>> {
        let Some(binding) = self
            .binding
            .upgrade()
            .filter(|b| b.active.load(Ordering::Acquire))
        else {
            return Err(mpsc::SendError(value));
        };
        self.sender.send(value)?;
        (binding.wake)();
        Ok(())
    }
}

/// Invalidate first, then wake all existing surfaces. Results from an old
/// custodian cannot become visible in the next profile on this thread.
pub(crate) fn clear_pending() {
    INBOX.with(|slot| slot.take());
    RETAIN.with(|slot| slot.take());
    REOPEN.with(|slot| slot.take());
    SOURCE.with(|slot| slot.take());
    offline::clear();
    let retired = BINDINGS.with(|items| items.take());
    for binding in retired.into_iter().filter_map(|item| item.upgrade()) {
        binding.active.store(false, Ordering::Release);
        if let Some(tx) = &binding.stop {
            let _ = tx.send((0, Command::Stop));
        }
        (binding.wake)();
    }
}

impl DocumentPanel {
    pub fn bind(wake: armillary::Wake, stop: Option<mpsc::Sender<(u64, Command)>>) -> Self {
        let inner = Arc::new(BindingInner {
            active: AtomicBool::new(true),
            stop,
            wake,
        });
        BINDINGS.with(|items| {
            let mut items = items.borrow_mut();
            items.retain(|item| item.strong_count() > 0);
            items.push(Arc::downgrade(&inner));
        });
        Self {
            binding: Some(Binding(inner)),
            ..Default::default()
        }
    }
    pub fn current(&self) -> bool {
        self.binding
            .as_ref()
            .is_some_and(|b| b.0.active.load(Ordering::Acquire))
    }
    pub fn redraw_local(&mut self) {
        if let Some(binding) = self.binding.as_ref() {
            self.local_dirty = true;
            (binding.0.wake)();
        }
    }
    pub fn retire(&mut self) {
        *self = Self::default()
    }
    pub(super) fn reply<T>(
        &self,
        sender: mpsc::Sender<Result<T, String>>,
    ) -> Result<PartReply<T>, String> {
        let binding = self.binding.as_ref().ok_or("profile changed")?;
        Ok(PartReply {
            sender,
            binding: Arc::downgrade(&binding.0),
        })
    }
}
