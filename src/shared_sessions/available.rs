//! Discover through the same serial worker that owns adoption. Listing
//! another Mere must not switch the working door or send pending changes.
use super::{Domain, Folders, Found, SessionId, SharedCopies, discover};
use domain_store::choices::Location;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

pub(super) type Connect = fn(Location) -> Result<Box<dyn Domain>, String>;

pub struct Listing {
    pub(crate) labels: Vec<(SessionId, String)>,
    pub(crate) message: String,
}

#[derive(Clone, Debug)]
pub struct Browse {
    pub(crate) here: Location,
    pub(crate) sender: mpsc::Sender<Listing>,
    pub(crate) ready: Arc<AtomicBool>,
}

pub(crate) struct Available {
    pub(crate) browse: Browse,
    pub(crate) found: Vec<Found>,
    pub(crate) local: Vec<SessionId>,
    pub(crate) message: String,
}

impl Browse {
    pub(super) fn load(
        self,
        connect: Connect,
        copies: &SharedCopies,
        folders: &Folders,
    ) -> Available {
        let loaded = connect(self.here)
            .and_then(|d| discover(d.as_ref(), copies, folders, self.here, false));
        let (found, mut message) = match loaded {
            Ok(found) => (found, String::new()),
            Err(error) => (
                Vec::new(),
                format!("Only local sessions are available: {error}"),
            ),
        };
        let local = match copies.all() {
            Ok(ids) => ids
                .into_iter()
                .filter(|id| {
                    copies.location(*id) == Ok(Some(self.here))
                        && copies.load(*id).is_ok_and(|copy| copy.is_some())
                })
                .collect(),
            Err(reason) => {
                message = reason;
                Vec::new()
            },
        };
        Available {
            browse: self,
            found,
            local,
            message,
        }
    }

    pub(crate) fn answer(self, labels: Vec<(SessionId, String)>, message: String) {
        let _ = self.sender.send(Listing { labels, message });
        self.ready.store(true, Ordering::Release);
    }
}

#[test]
fn when_offline_show_only_local_sessions_with_an_intact_matching_address() {
    let root = tempfile::tempdir().unwrap();
    let here = Location::personal(identity::PersonaId::new());
    let mut other = here;
    other.home.0 = uuid::Uuid::new_v4();
    let copies = SharedCopies::under(root.path());
    let id = SessionId::new();
    for (id, address) in [
        (id, here),
        (SessionId::new(), other),
        (
            SessionId::new(),
            Location::personal(identity::PersonaId::new()),
        ),
    ] {
        copies.bind(id, address).unwrap();
        copies.start(id).unwrap();
    }
    let request = Browse {
        here,
        sender: mpsc::channel().0,
        ready: Arc::new(AtomicBool::new(false)),
    };
    let folders = Folders {
        sessions: root.path().join("sessions"),
    };
    let answer = request.load(|_| Err("Offline".into()), &copies, &folders);
    assert_eq!(answer.local, vec![id]);
    assert!(answer.found.is_empty());
    assert!(answer.message.contains("Offline"));
}
