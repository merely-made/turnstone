use super::*;
use crate::web_follower_edit::{announce_words_kept, announce_words_unsigned};
use graphshell::signed_clip::{Words, kept_file, kept_on, signed_here, to_keep};

const MAX_ANSWER_BYTES: usize = 1024 * 1024;

/// A clip's address, and what came of the last thing asked about it.
type Answer = (String, String);

#[derive(Default)]
pub(super) struct Signing {
    asked: Option<String>,
    keeping: Option<String>,
    download: Rc<RefCell<Option<String>>>,
    answer: Rc<RefCell<Option<Answer>>>,
    said: Option<Answer>,
}

impl Drop for Signing {
    fn drop(&mut self) {
        if let Some(url) = self.download.borrow_mut().take() {
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    }
}

impl Signing {
    pub(super) fn answered(&self) -> bool {
        self.answer.borrow().is_some()
    }

    /// False when nothing new was said.
    pub(super) fn hear(&mut self) -> bool {
        let answer = self.answer.borrow_mut().take();
        let heard = answer.is_some();
        self.said = answer.or(self.said.take());
        heard
    }

    pub(super) fn said_of(&self, address: &str) -> Option<String> {
        let (about, words) = self.said.as_ref()?;
        (about == address).then(|| words.clone())
    }

    /// Says so beside the words. False when no signature was asked for.
    pub(super) fn failed(&mut self, problem: &str) -> bool {
        let Some(id) = self.asked.take() else {
            return false;
        };
        let _ = announce_words_unsigned(&id, &format!("Not signed: {problem}"));
        true
    }

    pub(super) fn keep(&mut self) {
        self.keeping = self.asked.take();
    }

    pub(super) fn kept(&mut self, problem: Option<&String>) {
        if let Some(id) = self.keeping.take() {
            let _ = match problem {
                None => announce_words_kept(&id),
                Some(problem) => {
                    announce_words_unsigned(&id, &format!("Signed, but not saved: {problem}"))
                },
            };
        }
    }
}

impl SavedProduct {
    pub(in crate::web_tree) fn sign_words(&mut self, words: Result<Words, String>) {
        self.smolweb.quiet();
        let words = match words {
            Ok(words) => words,
            Err(problem) => {
                let _ = announce_words_unsigned("", &format!("Not signed: {problem}"));
                return;
            },
        };
        self.smolweb.signing.asked = Some(words.id.clone());
        let started = words.clip().and_then(|clip| {
            let text = serde_json::to_string(&clip).map_err(|error| error.to_string())?;
            let page = services()?.share_page;
            let abort = web_sys::AbortController::new()
                .map_err(|_| "this browser cannot stop a signature")?;
            Ok((clip, text, page, abort))
        });
        let (clip, text, page, abort) = match started {
            Ok(started) => started,
            Err(problem) => {
                self.smolweb.signing.failed(&problem);
                return;
            },
        };
        let request = next_fetch_request_id();
        self.smolweb.load.begin(request);
        self.smolweb.asking = Some(Asking {
            request,
            plan: None,
            address: clip.source_url.clone(),
            doing: "Asking this computer to sign your words…".into(),
            from: None,
            abort: abort.clone(),
            timer: None,
        });
        let inbox = self.smolweb.inbox.clone();
        self.spawn_storage_task(async move {
            let signed = sign_through_device(&text, MAX_ANSWER_BYTES, &abort.signal())
                .await
                .and_then(|answer| signed_here(&clip, &answer, page));
            inbox
                .borrow_mut()
                .push_back((request, Arrival::Clip(signed)));
        });
    }

    pub(super) fn keep_elsewhere(&mut self, address: String) {
        let Some(app) = &self.app else {
            return;
        };
        let store = app.host.store();
        let outcome = self.smolweb.signing.answer.clone();
        self.smolweb.signing.said = Some((
            address.clone(),
            "Asking your other computers to keep this clip…".into(),
        ));
        self.spawn_storage_task(async move {
            let kept = match kept_file(&store, &address).await {
                Ok((_, file)) => keep_through_device(&to_keep(&address, &file)).await,
                Err(error) => Err(error.to_string()),
            };
            let said = kept
                .and_then(|answer| kept_on(&answer))
                .unwrap_or_else(|problem| format!("No other computer kept this clip · {problem}"));
            *outcome.borrow_mut() = Some((address, said));
        });
    }

    pub(super) fn save_clip_file(&mut self, address: String) {
        let Some(app) = &self.app else {
            return;
        };
        let store = app.host.store();
        let outcome = self.smolweb.signing.answer.clone();
        let held = self.smolweb.signing.download.clone();
        self.spawn_storage_task(async move {
            let saved = match kept_file(&store, &address).await {
                Ok((name, bytes)) => crate::web_tree::download::export_material(
                    &bytes,
                    "application/octet-stream",
                    &name,
                )
                .map(|url| (name, url)),
                Err(error) => Err(error.to_string()),
            };
            let said = match saved {
                Ok((name, url)) => {
                    if let Some(old) = held.borrow_mut().replace(url) {
                        let _ = web_sys::Url::revoke_object_url(&old);
                    }
                    format!("Saved {name} to your downloads")
                },
                Err(error) => format!("The file was not saved · {error}"),
            };
            *outcome.borrow_mut() = Some((address, said));
        });
    }
}
