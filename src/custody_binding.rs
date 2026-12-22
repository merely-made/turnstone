use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
};
use std::time::Duration;

pub use knot_versions::custody::{
    BindingAuthority, BoundSealer, Event, PublicationClaim, Root, Watcher, advance_generation,
};

use crate::identity::RootIdentity;

impl BindingAuthority for RootIdentity {
    fn custody_epoch(&self) -> Option<u64> {
        self.custody_epoch()
    }
    fn check_bound_status(&self) -> bool {
        match self {
            Self::Custody(custody) => custody.check_bound_status(),
            #[cfg(test)]
            Self::Local(_) => true,
        }
    }
}

impl Root for RootIdentity {
    fn principal(&self) -> Option<[u8; 32]> {
        match self {
            Self::Custody(custody) => custody.principal(),
            #[cfg(test)]
            Self::Local(_) => Some(identity::IdentityProvider::master_public_key(self).to_bytes()),
        }
    }
}

pub enum SetupEvent {
    Ready {
        root: Arc<crate::identity::RootIdentity>,
        bound: Arc<BoundSealer>,
        watcher: Watcher,
        events: mpsc::Receiver<Event>,
    },
    Refused,
}
pub struct Setup {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Setup {
    pub fn is_finished(&self) -> bool {
        self.thread
            .as_ref()
            .is_none_or(std::thread::JoinHandle::is_finished)
    }
    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
    pub fn connect(
        host: Arc<AtomicU64>,
        wake: Arc<dyn Fn() + Send + Sync>,
        device_label: Option<String>,
    ) -> std::io::Result<(Self, mpsc::Receiver<SetupEvent>)> {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let thread = std::thread::Builder::new()
            .name("turnstone-custody-connect".into())
            .spawn(move || {
                let event = loop {
                    if cancelled.load(Ordering::SeqCst) {
                        return;
                    }
                    if host.load(Ordering::SeqCst) == 0 {
                        break SetupEvent::Refused;
                    }
                    let Some(root) = crate::identity::bind_timeout(Duration::from_secs(2), device_label.clone()) else {
                        std::thread::sleep(Duration::from_millis(250));
                        continue;
                    };
                    if cancelled.load(Ordering::SeqCst) {
                        return;
                    }
                    let authority: Arc<dyn BindingAuthority> = root.clone();
                    match BoundSealer::bind(authority, host.clone()) {
                        Ok(bound) => {
                            break match Watcher::start(bound.clone(), wake.clone()) {
                                Ok((watcher, events)) => SetupEvent::Ready {
                                    root,
                                    bound,
                                    watcher,
                                    events,
                                },
                                Err(_) => {
                                    bound.retire();
                                    SetupEvent::Refused
                                },
                            };
                        },
                        Err(_) => std::thread::sleep(Duration::from_millis(250)),
                    }
                };
                if cancelled.load(Ordering::SeqCst) {
                    return;
                }
                let _ = tx.send(event);
                wake();
            })?;
        Ok((
            Self {
                stop,
                thread: Some(thread),
            },
            rx,
        ))
    }

    pub fn start(
        root: Arc<crate::identity::RootIdentity>,
        host: Arc<AtomicU64>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> std::io::Result<(Self, mpsc::Receiver<SetupEvent>)> {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let thread = std::thread::Builder::new()
            .name("turnstone-custody-bind".into())
            .spawn(move || {
                let authority: Arc<dyn BindingAuthority> = root.clone();
                let event = loop {
                    if cancelled.load(Ordering::SeqCst) {
                        return;
                    }
                    if host.load(Ordering::SeqCst) == 0 {
                        break SetupEvent::Refused;
                    }
                    match BoundSealer::bind(authority.clone(), host.clone()) {
                        Ok(bound) => {
                            break match Watcher::start(bound.clone(), wake.clone()) {
                                Ok((watcher, events)) => SetupEvent::Ready {
                                    root,
                                    bound,
                                    watcher,
                                    events,
                                },
                                Err(_) => {
                                    bound.retire();
                                    SetupEvent::Refused
                                },
                            };
                        },
                        Err(_) => std::thread::sleep(Duration::from_millis(250)),
                    }
                };
                if cancelled.load(Ordering::SeqCst) {
                    return;
                }
                let _ = tx.send(event);
                wake();
            })?;
        Ok((
            Self {
                stop,
                thread: Some(thread),
            },
            rx,
        ))
    }
}
impl Drop for Setup {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
