use std::collections::HashMap;

use inker::flip::api::FlipDonor;
use inker::flip::genet::GenetDonor;
use inker::flip::orchestrator::capture_for;
use inker::flip::scry::{RestoreReport, RestoreStep, ScryForward};
use inker::{WebRequestId, WebSurfaceEvent};
use uuid::Uuid;

use super::{NodeSessions, NodeSurfaces, Shell};
use crate::observe::AppEvent;

/// Cookie requests count up from one on the same surface.
const RESTORE: WebRequestId = WebRequestId::new(u64::MAX);

/// Pages between two engines. Held in memory only, since they hold typed text.
#[derive(Default)]
pub(crate) struct CarriedPages(HashMap<Uuid, Carried>);

struct Carried {
    flip: ScryForward,
    donor_closed: bool,
}

impl CarriedPages {
    fn hold(&mut self, node: Uuid, flip: ScryForward) {
        let donor_closed = false;
        self.0.insert(node, Carried { flip, donor_closed });
    }

    /// The first close is the old engine's. Any later one is the person closing the page.
    pub(super) fn closed(&mut self, node: Uuid) {
        if let Some(carried) = self.0.get_mut(&node)
            && !std::mem::replace(&mut carried.donor_closed, true)
        {
            return;
        }
        self.0.remove(&node);
    }

    pub(super) fn take(&mut self, node: Uuid) -> Option<ScryForward> {
        let mut flip = self.0.remove(&node)?.flip;
        flip.loading();
        Some(flip)
    }
}

fn outcome(report: RestoreReport) -> String {
    let RestoreReport {
        restored,
        kept,
        missing,
        scrolled,
    } = report;
    format!("restored={restored} kept={kept} missing={missing} scrolled={scrolled}")
}

impl Shell {
    pub(super) fn carry_page(&mut self, node: Uuid) {
        self.content_sessions.carried.take(node);
        let Some(page) = self.content_sessions.session(&node).and_then(|session| {
            session
                .as_any_ref()
                .downcast_ref::<genet_documents::LiveryDocumentSession>()
        }) else {
            return;
        };
        let Ok(address) = url::Url::parse(page.address()) else {
            return;
        };
        let document = page.document();
        let donor = GenetDonor::new(document.dom())
            .with_url(address)
            .with_scroll(document.scroll());
        let flip = ScryForward::new(capture_for(&donor, ScryForward::RECEIVES));
        self.content_sessions.carried.hold(node, flip);
    }

    pub(super) fn advance_page_flip(&mut self, node: Uuid, event: &WebSurfaceEvent) {
        let Some(mut flip) = self
            .content_sessions
            .hosted
            .get_mut(&node)
            .and_then(|state| state.flip.take())
        else {
            return;
        };
        let outcome = match event {
            WebSurfaceEvent::Navigation(event) => {
                let Some(web) = self
                    .content_sessions
                    .surface_mut(&node)
                    .and_then(|producer| producer.as_web_surface())
                else {
                    return;
                };
                match flip.on_navigation(event, web, RESTORE) {
                    RestoreStep::Waiting | RestoreStep::Restoring => None,
                    RestoreStep::Elsewhere => Some("another address opened".to_owned()),
                    RestoreStep::Failed(reason) => Some(format!("failed: {reason}")),
                }
            },
            WebSurfaceEvent::ScriptCompleted { id, result } => {
                flip.on_script(*id, result).map(|result| match result {
                    Ok(report) => self::outcome(report),
                    Err(reason) => format!("failed: {reason}"),
                })
            },
            _ => None,
        };
        if let Some(outcome) = outcome {
            tracing::info!(%node, %outcome, "page carried between engines");
            self.app.note(AppEvent::PageCarried { node, outcome });
            self.run_effects(Vec::new());
        }
        if !flip.is_done()
            && let Some(state) = self.content_sessions.hosted.get_mut(&node)
        {
            state.flip = Some(flip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inker::flip::api::PortableViewState;

    fn page() -> ScryForward {
        ScryForward::new(PortableViewState {
            url: Some("https://example.test/".into()),
            ..PortableViewState::default()
        })
    }

    #[test]
    fn a_carried_page_outlives_only_its_own_engine() {
        let node = Uuid::from_u128(1);
        let mut pages = CarriedPages::default();
        pages.hold(node, page());
        pages.closed(node);
        assert!(pages.take(node).is_some_and(|flip| !flip.is_done()));
        assert!(pages.take(node).is_none());

        pages.hold(node, page());
        pages.closed(node);
        pages.closed(node);
        assert!(pages.take(node).is_none());
    }
}
