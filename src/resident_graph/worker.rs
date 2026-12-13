// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::{sync::Arc, time::Duration};

use chirograph::{
    CapabilityProfile, CarrierNotice, CarrierOutput, CarrierRequest, CarrierRequestBody,
    CarrierResponse, CarrierResponseBody, IntentInvocation, IntentResult, PortableCardV1,
    PresentationCapability, ProtocolVersion, ResourceResponse, SessionOpen,
};
use graphshell_client::ItemDriven;
use graphshell_door::projection::AppBrokerClient;
use mere_overmap::route_session::MereRouteSession;
use mere_overmap::wire::{MERE_GRAPH, MERE_NOTES};
use mere_view::{MereViewModel, MereViewRequest, ViewStatus};
use ostiary::app_admission::{AppAdmissionError, AppId, AppRouteId};
use ostiary::app_client::AppClientError;
use tokio::sync::{mpsc, watch};

use super::{actions, history, kept};

const DEADLINE: Duration = Duration::from_secs(15);

fn observe_offer<T: PartialEq>(previous: &mut Option<T>, generation: &mut uuid::Uuid, current: T) {
    if previous.as_ref() != Some(&current) {
        *generation = uuid::Uuid::new_v4();
        *previous = Some(current);
    }
}

#[cfg(test)]
mod offer_generation_tests {
    use super::observe_offer;

    #[test]
    fn unchanged_observation_survives_but_coalesced_aba_does_not() {
        let mut previous = None;
        let mut generation = uuid::Uuid::new_v4();
        observe_offer(&mut previous, &mut generation, "a");
        let offered = generation;
        observe_offer(&mut previous, &mut generation, "a");
        assert_eq!(generation, offered);
        observe_offer(&mut previous, &mut generation, "b");
        observe_offer(&mut previous, &mut generation, "a");
        assert_ne!(generation, offered);
    }
}

pub(super) enum Request {
    Linked(super::linked::Packet),
    Graph(MereViewRequest),
    Kept(kept::Request),
    Action(Box<actions::Command>),
    History(history::Request),
}

pub(super) struct Connection {
    pub requests: mpsc::Sender<Request>,
    pub updates: watch::Receiver<Update>,
}

#[derive(Clone)]
pub(super) enum Update {
    Opening,
    Failed(String),
    Read(Box<Reading>),
}

#[derive(Clone)]
pub(super) struct Reading {
    pub model: MereViewModel,
    pub focused: Option<String>,
    pub record: Option<PortableCardV1>,
    pub completed: u64,
    pub kept: Option<Arc<kept::Reply>>,
    pub offers: Option<actions::Offers>,
    pub offer_generation: uuid::Uuid,
    pub action: Option<actions::Reply>,
    pub history: history::Reading,
}

impl Connection {
    pub(super) fn start(
        route: AppRouteId,
        wake: armillary::Wake,
        saved_revision: Option<scenotime::EngineRevision>,
    target: Option<super::source::Destination>,
    ) -> Result<Self, String> {
        let (requests, incoming) = mpsc::channel(1);
        let (outgoing, updates) = watch::channel(Update::Opening);
        std::thread::Builder::new()
            .name("turnstone-resident-graph".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| error.to_string())
                    .and_then(|runtime| {
                        runtime.block_on(run(&route, incoming, &outgoing, &wake, saved_revision, target))
                    });
                if let Err(reason) = result
                    && outgoing
                        .send(Update::Failed(format!("{route}: {reason}")))
                        .is_ok()
                {
                    wake();
                }
            })
            .map_err(|error| format!("Could not start the resident graph reader: {error}"))?;
        Ok(Self { requests, updates })
    }
}

async fn run(
    route: &AppRouteId,
    mut incoming: mpsc::Receiver<Request>,
    outgoing: &watch::Sender<Update>,
    wake: &armillary::Wake,
    saved_revision: Option<scenotime::EngineRevision>,
    target: Option<super::source::Destination>,
) -> Result<(), String> {
    let application = crate::identity::CUSTODY_APP;
    let opened = async {
        let mut client = AppBrokerClient::open_declared_route(
            AppId::new(application),
            route.clone(),
            crate::identity::app_declaration(),
        )
        .await
        .map_err(open_error)?;
        let profile = CapabilityProfile::new([PresentationCapability::PortableCard]);
        let reply = client
            .request_body(CarrierRequestBody::Open(Box::new(SessionOpen {
                version: ProtocolVersion::V1,
                capabilities: profile.clone(),
            })))
            .await
            .map_err(|error| error.to_string())?;
        let CarrierResponseBody::Opened(opened) = reply else {
            return Err("The resident did not open the graph route.".into());
        };
        let graph = opened
            .descriptor
            .projections
            .iter()
            .map(|offer| &offer.request.session)
            .find(|session| session.0 == MERE_GRAPH)
            .cloned();
        let mut panel = MereRouteSession::from_descriptor(opened.descriptor, profile, application)?;
        settle(&mut client, &mut panel, None).await?;
        if let Some(target) = target {
            if let Some(attach) = target.attach(panel.model())? {
                panel.request(attach)?;
                settle(&mut client, &mut panel, None).await?;
                if target.attach(panel.model())?.is_some() {
                    return Err("Turnstone could not attach the requested session.".into());
                }
            }
            if let Some(record) = target.record {
                panel.inspect_record(&record.to_string())?;
            }
        }
        let mut history = history::Reading::default();
        if let Some(revision) = saved_revision {
            let request = history::reopen(revision.clone())?;
            history.pinned = history::invoke(&mut client, &mut panel, request)
                .await
                .map_err(|reason| format!("Could not reopen the saved graph revision: {reason}"))?;
            settle(&mut client, &mut panel, None).await?;
            let shown = panel
                .primary()
                .and_then(|mounted| mounted.scene.engine_revision.as_ref());
            if shown != Some(&revision) {
                return Err("The resident did not return the saved graph revision.".into());
            }
            history.generation = 1;
        }
        Ok::<_, String>((client, panel, graph, history))
    };
    let (mut client, mut panel, graph, mut history) = tokio::select! {
        _ = outgoing.closed() => return Ok(()),
        result = tokio::time::timeout(DEADLINE, opened) => {
            result.map_err(|_| "Opening the resident graph timed out.".to_owned())??
        }
    };

    let mut completed = 0;
    let mut kept: Option<Arc<kept::Reply>> = None;
    let mut action = None;
    let mut previous_offer = None;
    let mut offer_generation = uuid::Uuid::new_v4();
    let mut notices = tokio::time::interval(Duration::from_millis(500));
    notices.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let mut model = panel.model().clone();
        model.hide_graph = false;
        if history.pinned {
            model.sessions.clear();
            model.archive = None;
            model.merge = None;
            model.can_mint = false;
        }
        let focused = panel.focus_key();
        let record = focused
            .as_ref()
            .and_then(|key| panel.records().get(key))
            .cloned();
        history.revision = panel
            .primary()
            .and_then(|mounted| mounted.scene.engine_revision.clone());
        let offers = if history.pinned {
            None
        } else {
            focused
                .as_ref()
                .and_then(|key| panel.record_actions(key).ok())
        };
        let observation = (focused.clone(), record.clone(), offers.clone());
        observe_offer(&mut previous_offer, &mut offer_generation, observation);
        if outgoing
            .send(Update::Read(Box::new(Reading {
                model,
                focused,
                record,
                completed,
                kept: kept.clone(),
                offers,
                offer_generation,
                action: action.clone(),
                history: history.clone(),
            })))
            .is_err()
        {
            break;
        }
        wake();

        // The broker notice call owns the same framed stream as requests.
        // Poll only while idle, and never cancel it to send a request mid-frame.
        let mut expected = None;
        loop {
            tokio::select! {
                biased;
                request = incoming.recv() => {
                    let Some(request) = request else {
                        let _ = tokio::time::timeout(DEADLINE, client.close()).await;
                        return Ok(());
                    };
                    kept = None;
                    action = None;
                    match request {
                        Request::Linked(packet) if history.pinned => {
                            packet.reject_history();
                        },
                        Request::Linked(packet) => {
                            let session = panel.model().sessions.iter()
                                .find(|s| s.attached && !s.trashed).map(|s| s.id);
                            packet.complete(&mut client, session).await?;
                        },
                        Request::Graph(request) => {
                            if let Err(reason) = panel.request(request) {
                                panel.show_notice(reason);
                            }
                        },
                        Request::Kept(request) => {
                            let quiet = matches!(request, kept::Request::Read);
                            let reply = Arc::new(tokio::select! {
                                _ = outgoing.closed() => return Ok(()),
                                result = tokio::time::timeout(DEADLINE, kept::run(&mut client, graph.as_ref(), request)) => {
                                    result.map_err(|_| "The kept-page request timed out.".to_owned())?
                                }
                            });
                            // Published controls carry no text: the result of
                            // a keeping request shows on the pane's notice line.
                            if !quiet {
                                panel.show_notice(reply.message().unwrap_or_default());
                            }
                            kept = Some(reply);
                        },
                        Request::History(request) => match tokio::time::timeout(
                            DEADLINE, history::invoke(&mut client, &mut panel, request),
                        ).await {
                            Ok(Ok(pinned)) => {
                                history.pinned = pinned;
                                history.generation = history.generation.wrapping_add(1);
                            },
                            Ok(Err(reason)) => panel.show_notice(reason),
                            Err(_) => return Err("The resident graph history request timed out.".into()),
                        },
                        Request::Action(command) if !command.current_for(history.generation, offer_generation) => {
                            action = Some(actions::Reply::new(
                                "The resident graph history changed. Reopen the action to try again.".into(),
                            ));
                        },
                        Request::Action(command) if !history.pinned => match command.queue(&mut panel) {
                            Ok(bound) => expected = Some(bound),
                            Err(reason) => action = Some(actions::Reply::new(reason)),
                        },
                        Request::Action(_) => {
                            action = Some(actions::Reply::new("This graph revision is read-only.".into()));
                        },
                    };
                    completed += 1;
                    break;
                }
                _ = notices.tick() => {
                    let notice = tokio::time::timeout(DEADLINE, client.take_notice())
                        .await
                        .map_err(|_| "Reading resident notices timed out.".to_owned())?
                        .map_err(|error| error.to_string())?;
                    if let Some(notice) = notice.filter(graph_view_notice) {
                        feed(&mut panel, CarrierOutput::Notice(notice))?;
                        break;
                    }
                }
            }
        }
        let result = tokio::select! {
            _ = outgoing.closed() => return Ok(()),
            result = tokio::time::timeout(DEADLINE, settle(
                &mut client, &mut panel, expected.as_ref().map(|(intent, _)| intent),
            )) => {
                result.map_err(|_| "The resident graph request timed out.".to_owned())??
            }
        };
        if let Some((_, address)) = expected {
            let result = result.ok_or("The resident did not answer the record action.")?;
            action = Some(actions::Reply::from_intent(result, address));
        }
    }
    let _ = tokio::time::timeout(DEADLINE, client.close()).await;
    Ok(())
}

fn graph_view_notice(notice: &CarrierNotice) -> bool {
    // The same resident route also offers Notes. MereRouteSession drives the
    // sessions, graph and archive projections, with no Notes subscription.
    notice.session.0 != MERE_NOTES
}

#[cfg(test)]
#[test]
fn resident_graph_updates_ignore_notes_notices_only() {
    use chirograph::ProjectionSession;
    use mere_overmap::wire::{MERE_ARCHIVE, MERE_GRAPH, MERE_SESSIONS};
    use scenotime::{Revision, SceneEpoch};

    let mut notice = CarrierNotice {
        session: ProjectionSession(MERE_NOTES.into()),
        epoch: SceneEpoch(2),
        revision: Revision(1),
    };
    assert!(!graph_view_notice(&notice));
    for role in [MERE_GRAPH, MERE_SESSIONS, MERE_ARCHIVE, "unexpected"] {
        notice.session = ProjectionSession(role.into());
        assert!(graph_view_notice(&notice));
    }
}

pub(super) fn open_error(error: AppClientError) -> String {
    match error {
        AppClientError::Admission(AppAdmissionError::RouteNotGranted { .. }) => {
            "Djinn has no grant for Turnstone on this graph, or the graph is not served.".into()
        },
        AppClientError::Admission(AppAdmissionError::NotAllowed(_)) => {
            "Djinn has not admitted Turnstone. If you approve its request, choose Reconnect.".into()
        },
        AppClientError::Io(error) if error.kind() == std::io::ErrorKind::NotFound => {
            "Djinn is unavailable at the configured application endpoint.".into()
        },
        AppClientError::Closed => {
            "Djinn closed the connection before opening the graph. Check Turnstone’s route grant and reconnect.".into()
        },
        other => other.to_string(),
    }
}

async fn settle(
    client: &mut AppBrokerClient,
    panel: &mut MereRouteSession,
    expected: Option<&IntentInvocation>,
) -> Result<Option<IntentResult>, String> {
    let mut outcome = None;
    loop {
        let outgoing = panel.take_outgoing();
        if outgoing.is_empty() {
            if panel.in_flight() {
                return Err("The resident graph is waiting without a request.".into());
            }
            return match &panel.model().status {
                ViewStatus::Unavailable(note) => Err(note.message.clone()),
                _ => Ok(outcome),
            };
        }
        for item in outgoing {
            let request = chirograph::wire::decode::<CarrierRequest>(&item)
                .map_err(|error| error.to_string())?;
            let bound = matches!((&request.body, expected),
                (CarrierRequestBody::Intent(actual), Some(expected)) if actual == expected);
            let body = match request.body {
                CarrierRequestBody::Resource(request) => {
                    let bytes = client
                        .resource(request.session.clone(), request.resource)
                        .await
                        .map_err(|error| error.to_string())?;
                    CarrierResponseBody::Resource(ResourceResponse::new(request.session, bytes))
                },
                body => client
                    .request_body(body)
                    .await
                    .map_err(|error| error.to_string())?,
            };
            if bound && let CarrierResponseBody::Intent(result) = &body {
                outcome = Some(result.clone());
            }
            // The application door correlates its own frames. Preserve the view driver's id.
            feed(
                panel,
                CarrierOutput::Response(CarrierResponse {
                    id: request.id,
                    body: Ok(body),
                }),
            )?;
        }
    }
}

fn feed(panel: &mut MereRouteSession, output: CarrierOutput) -> Result<(), String> {
    let item = chirograph::wire::encode(&output).map_err(|error| error.to_string())?;
    ItemDriven::on_item(panel, &item)
}
