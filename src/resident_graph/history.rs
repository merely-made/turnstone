// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use cambium::{TextInput, button, el, lens, text_field_typed};
use chirograph::{CarrierRequestBody, CarrierResponseBody, IntentInvocation, IntentResult};
use graphshell_door::projection::AppBrokerClient;
use mere_overmap::graph_history::{
    FOLLOW_LIVE_INTENT, GraphRevisionSelectionV1, SHOW_GRAPH_REVISION_INTENT,
};
use mere_overmap::route_session::MereRouteSession;
use scenotime::EngineRevision;

use super::{GraphView, State, worker};

pub(super) const CSS: &str = "
.resident-graph-history { box-sizing: border-box; padding: 4px 8px; height: 80px; flex-shrink: 0; overflow: auto; font-size: 12px; }
.resident-graph-history p { margin: 0 0 4px; overflow-wrap: anywhere; }
.resident-graph-history-picker, .resident-graph-history-picker label { display: flex; align-items: center; gap: 6px; }
.resident-graph-history-picker { margin-bottom: 4px; }
.resident-graph-history-identity { font-size: 11px; line-height: 13px; }
.resident-graph-history input { width: 64px; background: var(--tabard-color-surface, #22262c); color: inherit; }
";

pub(super) enum Request {
    Show(GraphRevisionSelectionV1),
    Live,
}

#[derive(Clone, Default)]
pub(super) struct Reading {
    pub(super) revision: Option<EngineRevision>,
    pub(super) pinned: bool,
    pub(super) generation: u64,
}

#[derive(Default)]
pub(super) struct HistoryState {
    open: bool,
    pub(super) reading: Reading,
    cursor: TextInput,
}

impl HistoryState {
    pub(super) fn is_pinned(&self) -> bool {
        self.reading.pinned
    }

    pub(super) fn is_open(&self) -> bool {
        self.open || self.is_pinned()
    }

    pub(super) fn context_generation(&self) -> u64 {
        self.reading.generation
    }

    pub(super) fn reset(&mut self) {
        self.reading = Reading::default();
    }

    pub(super) fn accept(&mut self, reading: Reading) {
        self.reading = reading;
    }

    pub(super) fn toggle(&mut self) {
        self.open = !self.open;
        if self.open
            && let Some(revision) = &self.reading.revision
        {
            self.cursor = TextInput::new(&revision.cursor.saturating_sub(1).to_string());
        }
    }
}

pub(super) fn toolbar(state: &State) -> Vec<GraphView> {
    let mut buttons: Vec<GraphView> = vec![Box::new(button(
        "Return to Live",
        |state: &mut State, _| {
            state.send(worker::Request::History(Request::Live));
        },
    ))];
    if state.saved_revision != state.history.reading.revision {
        buttons.push(Box::new(button("Save revision", |state: &mut State, _| {
            if state.requested == state.completed
                && state.history.is_pinned()
                && let Some(revision) = state.history.reading.revision.clone()
            {
                (state.save_revision)(super::source_at(&state.domain, Some(revision)));
            }
        })));
    }
    buttons
}

pub(super) fn view(state: &State) -> GraphView {
    let Some(revision) = &state.history.reading.revision else {
        return Box::new(el("div", ()));
    };
    let mode = if state.history.is_pinned() {
        "Historical revision"
    } else {
        "Live revision"
    };
    let picker = el(
        "div",
        (
            el(
                "label",
                (
                    "Journal cursor",
                    lens(
                        |input: &mut TextInput| {
                            text_field_typed(input).attr("aria-label", "Journal cursor")
                        },
                        |state: &mut State| &mut state.history.cursor,
                    ),
                ),
            ),
            button("Show revision", |state: &mut State, _| {
                let Some(revision) = &state.history.reading.revision else {
                    return;
                };
                let Ok(session) = uuid::Uuid::parse_str(&revision.session) else {
                    return;
                };
                let Ok(cursor) = state.history.cursor.text().trim().parse() else {
                    state.model.notice = Some("Enter a journal cursor as a whole number.".into());
                    return;
                };
                state.send(worker::Request::History(Request::Show(
                    GraphRevisionSelectionV1 {
                        session: pandect::SessionId(session),
                        cursor,
                        digest: None,
                    },
                )));
            }),
        ),
    )
    .attr("class", "resident-graph-history-picker");
    let identity = state.history.is_pinned().then(|| {
        el(
            "p",
            format!("Session {} · Digest {}", revision.session, revision.digest),
        )
        .attr("class", "resident-graph-history-identity")
    });
    Box::new(
        el::<_, State, ()>(
            "section",
            (
                el("p", format!("{mode} {}", revision.cursor)).attr("role", "status"),
                picker,
                identity,
            ),
        )
        .attr("aria-label", "Graph history")
        .attr("class", "resident-graph-history"),
    )
}

pub(super) fn reopen(revision: EngineRevision) -> Result<Request, String> {
    let session = uuid::Uuid::parse_str(&revision.session)
        .map_err(|_| "The saved graph revision has an invalid session.")?;
    Ok(Request::Show(GraphRevisionSelectionV1 {
        session: pandect::SessionId(session),
        cursor: revision.cursor,
        digest: Some(revision.digest),
    }))
}

pub(super) async fn invoke(
    client: &mut AppBrokerClient,
    panel: &mut MereRouteSession,
    request: Request,
) -> Result<bool, String> {
    let mounted = panel
        .primary()
        .ok_or("The resident graph is not mounted.")?;
    let pinned = matches!(&request, Request::Show(_));
    let (intent, payload) = match request {
        Request::Show(selection) => (
            SHOW_GRAPH_REVISION_INTENT,
            chirograph::wire::encode(&selection).map_err(|error| error.to_string())?,
        ),
        Request::Live => (FOLLOW_LIVE_INTENT, Vec::new()),
    };
    let reply = client
        .request_body(CarrierRequestBody::Intent(IntentInvocation {
            session: chirograph::ProjectionSession(mere_overmap::wire::MERE_GRAPH.into()),
            target: sceno::InstanceId(0),
            observed_epoch: mounted.scene.epoch,
            observed_revision: mounted.scene.revision,
            intent: intent.into(),
            payload,
        }))
        .await
        .map_err(|error| error.to_string())?;
    match reply {
        CarrierResponseBody::Intent(IntentResult::Accepted) => {
            panel.request(mere_view::MereViewRequest::Host("refresh".into()))?;
            Ok(pinned)
        },
        CarrierResponseBody::Intent(IntentResult::Rejected { reason }) => Err(reason),
        CarrierResponseBody::Intent(IntentResult::Stale { .. }) => {
            Err("The resident scene moved. Refresh and try again.".into())
        },
        _ => Err("The resident did not answer the graph history request.".into()),
    }
}
