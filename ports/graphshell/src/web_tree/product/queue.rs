use super::*;
use crate::web_follower_edit as wire;
use graphshell::follower_edit::{
    Admissions, Edit, Reply, Request, Status, Verdict, answer, apply, base_of, normalized,
};
use graphshell::signed_clip::Words;

const MAX_SENT: usize = 8;

struct Sent {
    id: String,
    what: String,
}

pub(super) struct Queue {
    sent: Vec<Sent>,
    replies: Option<wire::Inbox<Reply>>,
    requests: Option<wire::Inbox<Request>>,
    admissions: Admissions,
    admitting: Option<Request>,
    words: Option<wire::Inbox<Words>>,
    _listeners: (wire::Listener, Option<wire::Listener>),
    wake: wire::Wake,
}

impl Queue {
    pub(super) fn new(following: bool) -> Result<Self, String> {
        let wake = wire::Wake::default();
        let (replies, requests, words, listeners) = if following {
            let (inbox, listener) = wire::listen_for_replies(wake.clone())?;
            (Some(inbox), None, None, (listener, None))
        } else {
            let (inbox, listener) = wire::listen_for_requests(wake.clone())?;
            let (words, heard) = wire::listen_for_words(wake.clone())?;
            (None, Some(inbox), Some(words), (listener, Some(heard)))
        };
        Ok(Self {
            sent: Vec::new(),
            replies,
            requests,
            admissions: Admissions::new(),
            admitting: None,
            words,
            _listeners: listeners,
            wake,
        })
    }
}

fn refused(id: String, reason: String) -> Reply {
    Reply {
        id,
        view: String::new(),
        status: Status::Refused,
        reason,
        member: None,
    }
}

impl SavedProduct {
    pub(super) fn take_words(&mut self) -> bool {
        let words = self.queue.as_ref().and_then(|queue| {
            let mut words = queue.words.as_ref()?.borrow_mut();
            words.pop_front()
        });
        let Some(words) = words else {
            return false;
        };
        self.sign_words(words.map_err(|(_, error)| error));
        true
    }

    pub(in crate::web_tree) fn bind_queue_wake(&mut self, wake: &cambium_rootstock::HostWake) {
        if let Some(queue) = &self.queue {
            *queue.wake.borrow_mut() = Some(wake.clone());
        }
    }

    pub(super) fn spawn_storage_task(&self, task: impl Future<Output = ()> + 'static) {
        let wake = self
            .queue
            .as_ref()
            .and_then(|queue| queue.wake.borrow().clone());
        wasm_bindgen_futures::spawn_local(async move {
            task.await;
            if let Some(wake) = wake {
                wake.wake();
            }
        });
    }

    fn send_edit(&mut self, edit: Edit, what: String) -> Result<(), String> {
        let app = self
            .app
            .as_ref()
            .ok_or("The graph is being read again · try again")?;
        let queue = self.queue.as_mut().ok_or(follow::VIEW_ONLY)?;
        if queue.sent.len() >= MAX_SENT {
            return Err("Edits are still waiting for the view that edits".into());
        }
        let request = Request {
            id: Uuid::new_v4().to_string(),
            view: wire::view_id(),
            base: base_of(app),
            edit,
        };
        wire::submit(&request)?;
        queue.sent.push(Sent {
            id: request.id,
            what: what.clone(),
        });
        self.status = format!("Sent to the view that edits · waiting · {what}");
        Ok(())
    }

    pub(super) fn queue_address(&mut self) {
        let address = self.intake_address.text().trim().to_owned();
        if address.is_empty() {
            self.status = "Enter an address before adding an object".into();
            return;
        }
        let title = self.intake_title.text().trim().to_owned();
        match self.send_edit(
            Edit::AddNode {
                address: address.clone(),
                title,
            },
            format!("add {address}"),
        ) {
            Ok(()) => {
                self.intake_address = TextInput::new("");
                self.intake_title = TextInput::new("");
            },
            Err(error) => self.status = error,
        }
    }

    pub(super) fn queue_metadata(&mut self) {
        let Some(member) = self.selected else {
            self.status = "Select an object before saving".into();
            return;
        };
        let held = match self.app.as_ref().map(|app| metadata(app, member)) {
            Some(Ok(held)) => held,
            Some(Err(error)) => {
                self.status = error;
                return;
            },
            None => {
                self.status = "The graph is being read again · try again".into();
                return;
            },
        };
        let title = self.title.text().trim().to_owned();
        let tags = normalized(
            &self
                .tags
                .text()
                .split(',')
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        );
        if let Err(error) = self.send_edit(
            Edit::EditNode {
                member,
                title: title.clone(),
                tags,
                was_title: held.title,
                was_tags: held.tags,
            },
            format!(
                "save {}",
                if title.is_empty() {
                    &held.address
                } else {
                    &title
                }
            ),
        ) {
            self.status = error;
        }
    }

    pub(in crate::web_tree) fn queue_ready(&self) -> bool {
        let Some(queue) = &self.queue else {
            return false;
        };
        let answers = queue
            .replies
            .as_ref()
            .is_some_and(|inbox| !inbox.borrow().is_empty());
        let edits = queue
            .requests
            .as_ref()
            .is_some_and(|inbox| !inbox.borrow().is_empty());
        let words = queue
            .words
            .as_ref()
            .is_some_and(|inbox| !inbox.borrow().is_empty());
        answers
            || words
            || (edits
                && queue.admitting.is_none()
                && !self.following()
                && !self.selection_locked()
                && self.app.is_some())
    }

    pub(super) fn collect_replies(&mut self) -> bool {
        let Some(inbox) = self.queue.as_ref().and_then(|queue| queue.replies.clone()) else {
            return false;
        };
        let mut changed = false;
        let mut reread = false;
        while let Some(next) = inbox.borrow_mut().pop_front() {
            let queue = self.queue.as_mut().expect("queue");
            match next {
                Ok(reply) => {
                    let Some(at) = queue.sent.iter().position(|sent| sent.id == reply.id) else {
                        continue;
                    };
                    let sent = queue.sent.remove(at);
                    self.status = match reply.status {
                        Status::Admitted => format!("Admitted · {}", sent.what),
                        Status::Refused => {
                            reread = true;
                            format!("Refused · {} · {}", sent.what, reply.reason)
                        },
                    };
                },
                Err((_, error)) => self.status = format!("Unreadable answer · {error}"),
            }
            changed = true;
        }
        if reread {
            self.reread();
        }
        changed
    }

    pub(super) fn admit_next(&mut self) -> bool {
        if self.following() || self.selection_locked() || self.app.is_none() {
            return false;
        }
        let Some(queue) = self.queue.as_mut() else {
            return false;
        };
        let Some(inbox) = queue.requests.clone() else {
            return false;
        };
        if queue.admitting.is_some() {
            return false;
        }
        let Some(next) = inbox.borrow_mut().pop_front() else {
            return false;
        };
        let announce = |reply: &Reply| {
            if let Err(error) = wire::admitted(reply) {
                web_sys::console::error_1(&error.into());
            }
        };
        let request = match next {
            Ok(request) => request,
            Err((id, error)) => {
                if !id.is_empty() {
                    announce(&refused(id, error));
                }
                return true;
            },
        };
        let app = self.app.as_ref().expect("checked above");
        match queue.admissions.check(app, &request) {
            Verdict::Answered(reply) => {
                announce(&reply);
                return true;
            },
            Verdict::Proceed => {},
        }
        let mut app = self.app.take().expect("checked above");
        let edit = request.edit.clone();
        queue.admitting = Some(request);
        self.saving = true;
        self.save_state = "saving";
        self.status = "Saving an edit from another view…".into();
        let completed = self.completed.clone();
        self.spawn_storage_task(async move {
            let result = match apply(&mut app, &edit, now_secs()).await {
                Ok(Some(member)) => metadata(&app, member),
                Ok(None) => Err("the edit named no object".into()),
                Err(error) => Err(error),
            };
            *completed.borrow_mut() = Some((app, CompletedEdit::Admitted, result));
        });
        true
    }

    pub(super) fn finish_admission(&mut self, result: Result<NodeMetadata, String>) {
        let Some(queue) = self.queue.as_mut() else {
            return;
        };
        let Some(request) = queue.admitting.take() else {
            return;
        };
        let reply = answer(&request, result.map(|saved| Some(saved.member)));
        let reply = queue.admissions.record(reply);
        if let Err(error) = wire::admitted(&reply) {
            web_sys::console::error_1(&error.into());
        }
        let (status, state) = match reply.status {
            Status::Admitted => ("Saved an edit from another view".to_owned(), "saved"),
            Status::Refused => (
                format!(
                    "An edit from another view was not stored · {} · any change stays pending here and the next save stores it",
                    reply.reason
                ),
                "error",
            ),
        };
        self.status = status;
        self.save_state = state;
    }
}
