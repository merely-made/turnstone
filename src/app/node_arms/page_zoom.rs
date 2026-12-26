use super::*;
use crate::action::{PageZoomAsk, PageZoomTarget};
use crate::content::PageZoomFacts;

/// The page a zoom control speaks for. A page that navigates is another subject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ZoomSubject {
    pub target: PageZoomTarget,
    pub address: String,
}

/// What was asked for and what the engine last said, kept apart.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ZoomReading {
    pub subject: ZoomSubject,
    pub name: String,
    pub offered: bool,
    pub requested: f32,
    pub confirmed: Option<PageZoomFacts>,
}

impl ZoomReading {
    /// The engine has not yet answered the latest request.
    pub(crate) fn pending(&self) -> bool {
        self.confirmed
            .is_some_and(|zoom| (zoom.requested - self.requested).abs() > PAGE_ZOOM_RUNG_EPSILON)
    }
}

/// The page in use, held while a zoom dial has the focus.
#[derive(Debug, Default)]
pub(crate) struct ZoomFollow {
    target: Option<PageZoomTarget>,
    /// The page the app would name while the dial has the focus. When it changes, so does ours.
    beside: Option<Option<Uuid>>,
}

impl App {
    fn page_zoom_target(&self, member: Uuid) -> PageZoomTarget {
        PageZoomTarget {
            member,
            session: self.focused_surface_session(member),
        }
    }

    fn session_zooms(&self, session: Uuid) -> bool {
        matches!(
            self.content.get(session),
            Some(crate::content::NodeContent::Live)
        ) && self.content.offers(session, inker::webcue::Feature::Zoom)
    }

    pub(crate) fn page_zoom_offered(&self, member: Uuid) -> bool {
        self.session_zooms(self.focused_surface_session(member))
    }

    pub(crate) fn requested_page_scale(&self, member: Uuid) -> f32 {
        self.page_scale(self.focused_surface_session(member))
    }

    pub(crate) fn follow_zoom_subject(&mut self) {
        let now = self
            .browser_command_target()
            .map(|(member, _)| self.page_zoom_target(member));
        let on_dial = matches!(self.focus, FocusTarget::Pane(pane)
            if self.pane_content(pane).is_some_and(|content| {
                content.kind_id().as_str() == crate::zoom_dial::PANE_KIND
            }));
        let beside = on_dial.then(|| now.map(|target| target.member));
        let held = beside.is_some()
            && (self.zoom_follow.beside.is_none() || self.zoom_follow.beside == beside)
            && self.zoom_follow.target.is_some_and(|target| {
                self.member_address(target.member).is_some()
                    && (target.session == target.member
                        || self.content.get(target.session).is_some())
            });
        self.zoom_follow.beside = beside;
        if !held {
            self.zoom_follow.target = now;
        }
    }

    pub(crate) fn zoom_reading(&self) -> Option<ZoomReading> {
        let target = self.zoom_follow.target?;
        let address = self.content_address(target.session)?.to_owned();
        let title = self
            .graph_runtimes
            .graph_containing_member(target.member)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .and_then(|canvas| canvas.graph().get_node_by_id(target.member))
            .map(|(_, node)| node.title.trim())
            .filter(|title| !title.is_empty());
        Some(ZoomReading {
            name: title.unwrap_or(&address).to_owned(),
            offered: self.session_zooms(target.session),
            requested: self.page_scale(target.session),
            confirmed: self.content.page_zoom(target.session),
            subject: ZoomSubject { target, address },
        })
    }

    pub(in super::super) fn page_zoom(
        &mut self,
        target: PageZoomTarget,
        ask: PageZoomAsk,
    ) -> Vec<Effect> {
        if !self.refuse_unzoomable(target.session) {
            return vec![Effect::Redraw];
        }
        let now = self.page_scale(target.session);
        let (rung, refusal) = match ask {
            PageZoomAsk::Reset => return self.set_page_scale(target, None),
            PageZoomAsk::In => (
                next_page_zoom(now, true),
                "already at the ladder's largest scale",
            ),
            PageZoomAsk::Out => (
                next_page_zoom(now, false),
                "already at the ladder's smallest scale",
            ),
            PageZoomAsk::To(rung) => (
                PAGE_ZOOM_LADDER.get(rung).copied(),
                "the ladder has no such step",
            ),
        };
        let Some(rung) = rung else {
            self.note_page_zoom_refusal(refusal);
            return vec![Effect::Redraw];
        };
        if (rung - now).abs() <= PAGE_ZOOM_RUNG_EPSILON {
            return vec![Effect::Redraw];
        }
        self.set_page_scale(target, Some(rung))
    }

    pub(in super::super) fn page_zoom_in(&mut self, member: Uuid) -> Vec<Effect> {
        self.page_zoom(self.page_zoom_target(member), PageZoomAsk::In)
    }

    pub(in super::super) fn page_zoom_out(&mut self, member: Uuid) -> Vec<Effect> {
        self.page_zoom(self.page_zoom_target(member), PageZoomAsk::Out)
    }

    pub(in super::super) fn page_zoom_reset(&mut self, member: Uuid) -> Vec<Effect> {
        self.page_zoom(self.page_zoom_target(member), PageZoomAsk::Reset)
    }

    fn set_page_scale(&mut self, target: PageZoomTarget, scale: Option<f32>) -> Vec<Effect> {
        let PageZoomTarget { member, session } = target;
        if let Some(view) = self.content.live_views.get_mut(&session) {
            view.scale = scale;
        } else {
            self.browser.entry(member).page_scale = scale;
        }
        let scale = self.page_scale(session);
        self.events.push(AppEvent::PageZoomChanged {
            node: member,
            percent: super::super::page_zoom_percent(Some(scale)),
        });
        vec![
            Effect::ScaleContent {
                node: session,
                scale,
            },
            Effect::SaveSession,
            Effect::Redraw,
        ]
    }
}
