use super::App;
use crate::action::Effect;
use crate::observe::AppEvent;
use crate::shared_sessions::{Found, Outgoing, SharedCopies, held_bin, take_in};
use browsing::Side;
use browsing::records::Session;
use kernel::graph::Graph;
use pandect::SessionId;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn milliseconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

impl App {
    pub(crate) fn outgoing_session(&self, local: SessionId, graph: Arc<Graph>) -> Option<Outgoing> {
        let manifest = self.sessions.get(local)?;
        Some(Outgoing {
            local,
            graph,
            session: Session {
                name: manifest.display_name.clone(),
                created_at_ms: milliseconds(manifest.created_at),
                changed_at_ms: milliseconds(SystemTime::now()),
                parent: manifest
                    .picked_from
                    .as_ref()
                    .map(|from| *from.session.as_uuid()),
            },
            bin: self.known_bin(),
            clips: Default::default(),
            sources: Default::default(),
        })
    }

    fn known_bin(&self) -> Option<browsing::beside::Bin> {
        let here = crate::recycle::bin_dir(&self.session_dir());
        (self.removed_in.as_ref() == Some(&here)).then(|| held_bin(&self.removed))
    }

    pub(super) fn share_bin(&self) -> Vec<Effect> {
        let shared = SharedCopies::under(&self.data_root).has(self.session_id);
        if shared && self.known_bin().is_some() && !self.session_load_refused() {
            vec![Effect::SaveSession, Effect::Redraw]
        } else {
            vec![Effect::Redraw]
        }
    }

    pub(crate) fn take_in_session(
        &mut self,
        local: SessionId,
        sent: &Graph,
        now: &Graph,
    ) -> Result<Vec<Effect>, String> {
        if local != self.session_id {
            return Ok(Vec::new());
        }
        let before = crate::session::web_facets::read_web_states(self.graph_runtimes.facets());
        let mut taken = Ok(());
        self.graph_runtimes
            .active_canvas_mut()
            .ingest_graph(|graph| {
                taken = take_in(graph, sent, now);
                taken.is_ok()
            });
        taken?;
        let after = crate::session::web_facets::read_web_states(self.graph_runtimes.facets());
        for (page, mut arrived) in after.nodes {
            if before.get(page) == Some(&arrived) {
                continue;
            }
            let here = self.browser.get(page);
            arrived.form_draft = here.and_then(|here| here.form_draft.clone());
            arrived.content_on = here.is_some_and(|here| here.content_on);
            self.browser.nodes.insert(page, arrived);
        }
        for origin in before.sites.keys().chain(after.sites.keys()) {
            let arrived = after.sites.get(origin);
            if before.sites.get(origin) != arrived {
                let arrived = arrived.cloned().unwrap_or_default();
                self.browser.edit_site(origin, |site| *site = arrived);
            }
        }
        self.spare_sites();
        let (was, name) = (browsing::about(sent)?, browsing::about(now)?);
        let (was, name) = (
            was.and_then(|held| held.name),
            name.and_then(|held| held.name),
        );
        if was != name {
            self.sessions.update(local, |manifest| {
                if manifest.display_name == was {
                    manifest.display_name = name;
                }
            });
            self.sessions
                .flush_dirty()
                .map_err(|error| error.to_string())?;
        }
        self.events.push(AppEvent::SessionChangesArrived);
        Ok(vec![Effect::SaveSession, Effect::Redraw])
    }

    pub(crate) fn add_found_sessions(&mut self, found: Vec<Found>) -> Vec<Effect> {
        for Found { id, session } in found {
            if self.sessions.get(id).is_some() {
                continue;
            }
            let mut manifest = pandect::GraphSessionManifest::new(id, crate::panes::GraphId::new());
            manifest.storage_path = Some(crate::session::session_dir(&self.data_root, id));
            manifest.display_name = session.name;
            manifest.created_at = UNIX_EPOCH + Duration::from_millis(session.created_at_ms);
            manifest.updated_at = UNIX_EPOCH + Duration::from_millis(session.changed_at_ms);
            self.sessions.insert(manifest);
            self.events
                .push(AppEvent::SessionFound(self.session_label(id)));
        }
        if let Err(error) = self.sessions.flush_dirty() {
            tracing::warn!(%error, "a session from another device could not be listed");
        }
        vec![Effect::Redraw]
    }

    pub(crate) fn ask_about_session(&mut self, local: SessionId) -> Vec<Effect> {
        if local != self.session_id || self.shared_difference == Some(local) {
            return Vec::new();
        }
        self.shared_difference = Some(local);
        self.events.push(AppEvent::SessionDiffers);
        self.summon_pane(crate::panes::PaneKindId::new(crate::panes::kind::COMMS))
    }

    pub(super) fn choose_session_version(&mut self, side: Side) -> Vec<Effect> {
        match self.shared_difference.take() {
            Some(session) if session == self.session_id => {
                vec![
                    Effect::ChooseSessionVersion { session, side },
                    Effect::Redraw,
                ]
            },
            _ => vec![Effect::Redraw],
        }
    }
}

#[cfg(test)]
#[path = "shared_session_tests.rs"]
mod tests;
