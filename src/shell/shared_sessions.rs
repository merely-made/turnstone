use super::Shell;
use super::session_saves::Save;
use crate::shared_sessions::{
    BinChange, Command, Exchange, LOOK_EVERY, Report, Sender, SharedCopies, bin_changed,
};
use browsing::{Browsing, DOMAIN, VOCABULARY};
use domain_store::{Attached, DomainUse, SessionDomain};
use kernel::graph::Graph;
use pandect::SessionId;
use std::path::Path;
use std::sync::Arc;

fn used() -> DomainUse<Browsing> {
    DomainUse {
        app: crate::identity::CUSTODY_APP,
        declaration: crate::identity::app_declaration(),
        domain: DOMAIN,
        title: "Browsing",
        vocabulary: VOCABULARY,
        rules: Browsing,
    }
}

pub(super) fn start(data_root: &Path, active: SessionId, wake: armillary::Wake) -> Option<Sender> {
    let own = std::env::var_os("TURNSTONE_ROOT").is_none();
    own.then(|| {
        let open = Box::new(|copies: &SharedCopies, local: SessionId| {
            let endpoint = ostiary::app_admission::configured_app_endpoint();
            let selected = copies.location(local)?;
            let workspace = SharedCopies::workspace(local);
            // Check the private working copy against its pointer before a
            // queued clip, source or graph can be sent through a new door.
            let copy = copies.load(local)?;
            let held = if selected.is_none() {
                copy.and_then(|copy| copy.held.map(|(id, _)| id))
            } else {
                None
            };
            let door = if let Some(id) = held {
                // Existing sessions predate choices and belong to the original
                // personal partition, never to a subsequently chosen default.
                let original = Attached::open(&used(), endpoint, None, None)?;
                if !original.sessions()?.iter().any(|s| s.id == id) {
                    return Err("Reopen the original persona to resume this session".into());
                }
                original
            } else {
                Attached::open_workspace(
                    &used(),
                    endpoint,
                    selected.map(|l| l.persona),
                    None,
                    &workspace,
                    selected,
                )?
            };
            let here = door.location()?;
            copies.bind(local, here)?;
            door.remember_workspace(&workspace)?;
            Ok((
                here,
                Box::new(door) as Box<dyn crate::shared_sessions::Domain>,
            ))
        });
        Sender::start(data_root, active, open, LOOK_EVERY, wake)
    })
}

impl Shell {
    pub(super) fn list_browsing_sessions(
        &mut self,
        origin: SessionId,
        request: crate::shared_sessions::Browse,
    ) {
        if origin == self.app.session_id
            && let Some(sender) = &self.shared_sessions
            && sender
                .commands
                .command(Command::Browse(request.clone(), |here| {
                    let endpoint = ostiary::app_admission::configured_app_endpoint();
                    let store =
                        Attached::open_in(&used(), endpoint, here.persona, here.home, None)?;
                    if store.location()? != here {
                        return Err("Browsing owner changed".into());
                    }
                    Ok(Box::new(store))
                }))
        {
            return;
        }
        request.answer(Vec::new(), "Browsing owner unavailable.".into());
        self.request_redraw();
    }

    fn sessions_listed(
        &mut self,
        answer: crate::shared_sessions::Available,
    ) -> Vec<crate::action::Effect> {
        let effects = self.app.add_found_sessions(answer.found);
        let mut labels = answer
            .local
            .into_iter()
            .filter_map(|id| {
                let manifest = self.app.sessions.get(id)?;
                let label = manifest
                    .display_name
                    .clone()
                    .unwrap_or_else(|| format!("Session {}", id.as_uuid()));
                Some((id, label))
            })
            .collect::<Vec<_>>();
        labels.sort_by(|a, b| a.1.cmp(&b.1));
        answer.browse.answer(labels, answer.message);
        effects
    }

    pub(super) fn send_saved_session(&mut self, local: SessionId, graph: Arc<Graph>) {
        if let Some(sender) = &self.shared_sessions
            && let Some(out) = self.app.outgoing_session(local, graph)
        {
            sender.commands.command(Command::Send(out));
        }
    }

    pub(super) fn save_shared_session(&mut self) {
        let shared = SharedCopies::under(&self.app.data_root).has(self.app.session_id);
        if shared && self.shared_sessions.is_some() && !self.app.session_load_refused() {
            self.session_saves.want(Save::Session);
        }
    }

    pub(super) fn look_at_shared_sessions(&self) {
        if let Some(sender) = &self.shared_sessions {
            sender.commands.command(Command::Look(self.app.session_id));
        }
    }

    pub(super) fn choose_shared_version(&mut self, session: SessionId, side: browsing::Side) {
        if let Some(sender) = &self.shared_sessions {
            sender.commands.command(Command::Choose(session, side));
        }
    }

    pub(super) fn pump_shared_sessions(&mut self) {
        self.pump_shared_clips();
        let Some(sender) = &self.shared_sessions else {
            return;
        };
        let reports = sender.reports.try_iter().collect::<Vec<_>>();
        for report in reports {
            let effects = match report {
                Report::Available(answer) => self.sessions_listed(answer),
                Report::Found(found) => self.app.add_found_sessions(found),
                Report::Exchanged(local, Exchange::Arrived { sent, now }) => {
                    self.app.shared_difference = None;
                    self.take_in_bin(local, &sent, &now);
                    match self.app.take_in_session(local, &sent, &now) {
                        Ok(effects) => effects,
                        Err(reason) => self.shared_session_waits("take-in-session", reason),
                    }
                },
                Report::Exchanged(local, Exchange::Differs(count)) => {
                    tracing::info!(
                        count,
                        "another device changed the same parts of this session"
                    );
                    self.app.ask_about_session(local)
                },
                Report::Exchanged(_, Exchange::Even | Exchange::Local) => {
                    self.app.shared_difference = None;
                    Vec::new()
                },
                Report::Exchanged(_, Exchange::Trashed) => self.shared_session_waits(
                    "share-session",
                    "it was closed on another device; this copy stays here".into(),
                ),
                Report::ClipsWanted(session, clips) => {
                    self.want_shared_clips(session, clips);
                    Vec::new()
                },
                Report::ClipFetched(id, fetched) => {
                    self.shared_clip_fetched(id, fetched);
                    Vec::new()
                },
                Report::SourcesOutstanding(outstanding) => {
                    self.sources_outstanding(outstanding);
                    Vec::new()
                },
                Report::SourceFetched(session, annotation, packed) => {
                    self.keep_fetched_source(session, annotation, packed);
                    Vec::new()
                },
                Report::Waiting(reason) => {
                    tracing::info!(%reason, "sessions wait to be shared");
                    Vec::new()
                },
            };
            self.run_effects(effects);
        }
    }

    fn take_in_bin(&mut self, local: SessionId, sent: &Graph, now: &Graph) {
        if local != self.app.session_id {
            return;
        }
        match bin_changed(sent, now) {
            Ok(change) if change == BinChange::default() => {},
            Ok(change) => {
                self.app.removed_in = None;
                let bin = crate::recycle::bin_dir(&self.app.session_dir());
                let change = crate::recycle::BinCommand::TakeIn(bin, change);
                self.bin_handle.command(change);
            },
            Err(reason) => tracing::warn!(%reason, "the other device's bin could not be read"),
        }
    }

    fn shared_session_waits(
        &mut self,
        what: &'static str,
        target: String,
    ) -> Vec<crate::action::Effect> {
        tracing::warn!(reason = %target, what, "a session is not shared");
        self.app
            .note(crate::observe::AppEvent::InteractionMissed { what, target });
        Vec::new()
    }
}
