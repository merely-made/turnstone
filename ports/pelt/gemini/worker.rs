//! Serialize network operations on the window's trust store. Superseded
//! replies still have to pass the host's exact request ID check.

use fetch::{Access, Change, Policy, Report};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

struct Job {
    id: u64,
    url: String,
    change: Option<Change>,
    stop: Arc<AtomicBool>,
}

pub(super) struct Worker {
    send: mpsc::Sender<Job>,
    pub results: mpsc::Receiver<(u64, Report)>,
    stop: Option<Arc<AtomicBool>>,
}

impl Worker {
    pub fn new(pins: PathBuf, policy: Policy) -> Self {
        let (send, jobs) = mpsc::channel::<Job>();
        let (replies, results) = mpsc::channel();
        std::thread::spawn(move || {
            for job in jobs {
                if job.stop.load(Ordering::Acquire) {
                    continue;
                }
                let report = fetch::load(
                    &job.url,
                    &pins,
                    &job.stop,
                    job.change.as_ref(),
                    policy,
                    |_| Access::Allowed,
                );
                if replies.send((job.id, report)).is_err() {
                    break;
                }
            }
        });
        Self {
            send,
            results,
            stop: None,
        }
    }

    pub fn start(&mut self, id: u64, url: String, change: Option<Change>) -> bool {
        self.cancel();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        self.send
            .send(Job {
                id,
                url,
                change,
                stop,
            })
            .is_ok()
    }

    pub fn cancel(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Release);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
    }
}
