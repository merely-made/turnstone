// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use crate::identity_inspection::{
    AcquiredDocument, AcquisitionPolicy, DocumentKind, Inputs, Pair, PairResult, Report,
    SourceRequest,
};
use std::sync::{Arc, mpsc};

static ACTIVE_INSPECTIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const MAX_ACTIVE_INSPECTIONS: usize = 2;

/// The native scenario wire is opt-in and maps only the two fixed HTTPS
/// fixture origins. Ordinary sessions keep the standard TLS transport.
pub(crate) fn transport_from_environment() -> Arc<dyn netfetcher::Transport> {
    let fixture_dir = if std::env::var_os("TURNSTONE_SCENARIO").is_some() {
        match (
            std::env::var_os("TURNSTONE_SCENARIO_IDENTITY_FIXTURE_DIR"),
            std::env::var("TURNSTONE_SCENARIO_IDENTITY_CASE").ok(),
        ) {
            (Some(dir), Some(case))
                if matches!(case.as_str(), "positive" | "missing-link" | "did-key") =>
            {
                Some((std::path::PathBuf::from(dir), case))
            },
            _ => None,
        }
    } else {
        None
    };
    if let Some((dir, case)) = fixture_dir {
        eprintln!(
            "IDENTITY_FIXTURE_TRANSPORT enabled case={case} dir={}",
            dir.display()
        );
        return Arc::new(IdentityFixtureTransport {
            dir,
            case,
            requests: std::sync::atomic::AtomicUsize::new(0),
        });
    }
    netfetcher::FetchContext::permissive().transport
}

struct IdentityFixtureTransport {
    dir: std::path::PathBuf,
    case: String,
    requests: std::sync::atomic::AtomicUsize,
}

impl netfetcher::Transport for IdentityFixtureTransport {
    fn send(&self, request: netfetcher::WireRequest) -> netfetcher::TransportFuture<'_> {
        use std::sync::atomic::Ordering;
        let count = self.requests.fetch_add(1, Ordering::SeqCst) + 1;
        let host = request.url.host_str().unwrap_or("<invalid>").to_owned();
        let path = request.url.path().to_owned();
        let anonymous = !request.headers.iter().any(|(name, _)| {
            name.eq_ignore_ascii_case("cookie") || name.eq_ignore_ascii_case("authorization")
        });
        eprintln!(
            "IDENTITY_FIXTURE_REQUEST count={count} host={host} path={path} anonymous={anonymous}"
        );
        let (status, headers, body) = if !anonymous
            || request.url.scheme() != "https"
            || request.method != netfetcher::Method::Get
        {
            return Box::pin(async { None });
        } else {
            match (host.as_str(), path.as_str()) {
                ("example.com", "/.well-known/did.json") => (
                    302,
                    vec![("location".into(), "/fixture/did.json".into())],
                    bytes::Bytes::new(),
                ),
                ("example.com", "/fixture/did.json") => {
                    match std::fs::read(self.dir.join("did-web.json")) {
                        Ok(body) => (
                            200,
                            vec![("content-type".into(), "application/did+json".into())],
                            body.into(),
                        ),
                        Err(_) => return Box::pin(async { None }),
                    }
                },
                ("alice.example", "/profile") => (
                    302,
                    vec![("location".into(), "/fixture/profile.ttl".into())],
                    bytes::Bytes::new(),
                ),
                ("alice.example", "/fixture/profile.ttl") => {
                    let name = if self.case == "positive" {
                        "identity-profile.ttl"
                    } else if self.case == "did-key" {
                        "identity-profile-did-key.ttl"
                    } else {
                        "identity-profile-missing-link.ttl"
                    };
                    match std::fs::read(self.dir.join(name)) {
                        Ok(body) => (
                            200,
                            vec![("content-type".into(), "text/turtle".into())],
                            body.into(),
                        ),
                        Err(_) => return Box::pin(async { None }),
                    }
                },
                _ => return Box::pin(async { None }),
            }
        };
        Box::pin(async move { Some(netfetcher::RawResponse::once(status, headers, body)) })
    }
}

pub(crate) fn spawn(
    inputs: Inputs,
    offline: bool,
    limits: crate::client_limits::BrowserClientLimits,
    transport: Arc<dyn netfetcher::Transport>,
    trail: Arc<armillary::ActorHandle<crate::trail_memory::TrailCommand>>,
    updates: mpsc::Sender<crate::action::Update>,
    wake: armillary::Wake,
) {
    let admitted = ACTIVE_INSPECTIONS.try_update(
        std::sync::atomic::Ordering::AcqRel,
        std::sync::atomic::Ordering::Acquire,
        |active| (active < MAX_ACTIVE_INSPECTIONS).then_some(active + 1),
    );
    if admitted.is_err() {
        send_failure(
            inputs,
            offline,
            "another identity inspection is already running",
            updates,
            wake,
        );
        return;
    }
    let failed_inputs = inputs_for_failure(&inputs);
    let failed_updates = updates.clone();
    let failed_wake = wake.clone();
    let spawned = std::thread::Builder::new()
        .name("identity-inspection".into())
        .spawn(move || {
            let report = inspect(inputs, offline, limits, transport, &trail);
            let _ = updates.send(crate::action::Update::KeptIdentityInspectionFinished(
                report,
            ));
            wake();
            ACTIVE_INSPECTIONS.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
        });
    if let Err(error) = spawned {
        ACTIVE_INSPECTIONS.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
        send_failure(
            failed_inputs,
            offline,
            &format!("the identity worker could not start: {error}"),
            failed_updates,
            failed_wake,
        );
    }
}

fn inputs_for_failure(inputs: &Inputs) -> Inputs {
    Inputs {
        request: inputs.request.clone(),
        graph: inputs.graph.clone(),
        pairs: Vec::new(),
        quads: Vec::new(),
        cached_documents: Default::default(),
    }
}

fn send_failure(
    inputs: Inputs,
    offline: bool,
    message: &str,
    updates: mpsc::Sender<crate::action::Update>,
    wake: armillary::Wake,
) {
    let report = Report {
        request: inputs.request.request,
        generation: inputs.request.generation,
        pane: inputs.request.pane,
        source: inputs.request.source,
        graph: inputs.graph,
        offline,
        summary: format!("Identity inspection could not continue: {message}."),
        pairs: Vec::new(),
    };
    let _ = updates.send(crate::action::Update::KeptIdentityInspectionFinished(
        report,
    ));
    wake();
}

fn inspect(
    inputs: Inputs,
    offline: bool,
    limits: crate::client_limits::BrowserClientLimits,
    transport: Arc<dyn netfetcher::Transport>,
    trail: &armillary::ActorHandle<crate::trail_memory::TrailCommand>,
) -> Report {
    if inputs.pairs.len() > crate::identity_inspection::MAX_PAIRS_PER_INSPECTION {
        return Report {
            request: inputs.request.request,
            generation: inputs.request.generation,
            pane: inputs.request.pane,
            source: inputs.request.source,
            graph: inputs.graph,
            offline,
            summary: format!(
                "Found {} page claims; inspection stopped because the per-action limit is {}.",
                inputs.pairs.len(),
                crate::identity_inspection::MAX_PAIRS_PER_INSPECTION
            ),
            pairs: Vec::new(),
        };
    }
    let mut pairs = Vec::new();
    let mut failure = None;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok();
    for pair in &inputs.pairs {
        let (result, error) = inspect_pair(
            &inputs,
            pair,
            offline,
            &limits,
            runtime.as_ref(),
            transport.clone(),
            trail,
        );
        if let Some(error) = error {
            failure.get_or_insert(error);
        }
        pairs.push(result);
    }
    let summary = if inputs.pairs.is_empty() {
        "No WebID to DID claims were found in this kept page's asserted graph.".to_string()
    } else if let Some(error) = failure {
        format!("Identity inspection finished with a failed input: {error}")
    } else {
        "Page claims and identity documents were checked. These results do not grant trust or authority.".into()
    };
    Report {
        request: inputs.request.request,
        generation: inputs.request.generation,
        pane: inputs.request.pane,
        source: inputs.request.source,
        graph: inputs.graph,
        offline,
        summary,
        pairs,
    }
}

fn inspect_pair(
    inputs: &Inputs,
    pair: &Pair,
    offline: bool,
    limits: &crate::client_limits::BrowserClientLimits,
    runtime: Option<&tokio::runtime::Runtime>,
    transport: Arc<dyn netfetcher::Transport>,
    trail: &armillary::ActorHandle<crate::trail_memory::TrailCommand>,
) -> (PairResult, Option<String>) {
    let mut result = PairResult {
        pair: pair.clone(),
        claim_status: "observed in this kept page's asserted graph".into(),
        did_status: "not checked".into(),
        controller_status: "not checked".into(),
        profile_status: "not checked".into(),
        reciprocal_status: "not checked".into(),
        controller_input_status: "not retained".into(),
        profile_input_status: "not retained".into(),
    };
    let mut first_error = None;
    let did_key = pair.did.starts_with("did:key:");
    let controller = if did_key {
        match mere::identity::did_key_document(&pair.did) {
            Ok(document) => {
                result.did_status = "resolved locally from immutable did:key material".into();
                result.controller_status = "derived locally; no network document".into();
                Some(document)
            },
            Err(error) => {
                result.did_status = format!("refused: {error}");
                first_error = Some(error.to_string());
                None
            },
        }
    } else if pair.did.starts_with("did:web:") {
        result.did_status = match crate::identity_inspection::did_web_controller_url(&pair.did) {
            Ok(_) => "supported did:web URL".into(),
            Err(error) => {
                first_error = Some(error.clone());
                format!("refused: {error}")
            },
        };
        let evidence = crate::identity_inspection::get_document(
            inputs,
            &pair.did,
            DocumentKind::DidController,
            offline,
            limits,
            runtime,
            transport.clone(),
        );
        match evidence {
            Ok(evidence) => {
                if let Err(error) = retain_if_selected(&inputs.request, &evidence, trail) {
                    first_error.get_or_insert(error.clone());
                    result.controller_input_status = format!("retention failed: {error}");
                } else if offline {
                    result.controller_input_status =
                        "reused retained input for offline recheck".into();
                } else if inputs.request.keep_documents {
                    result.controller_input_status = "exact controller input retained".into();
                } else {
                    result.controller_input_status = "used for this check".into();
                }
                match serde_json::from_slice::<serde_json::Value>(&evidence.body) {
                    Ok(document) => {
                        match mere::identity::validate_did_web_document(&pair.did, &document) {
                            Ok(()) => {
                                result.controller_status =
                                    "subject and supported context match".into();
                                Some(document)
                            },
                            Err(error) => {
                                result.controller_status = format!("refused: {error}");
                                first_error.get_or_insert(error.to_string());
                                None
                            },
                        }
                    },
                    Err(error) => {
                        result.controller_status = format!("invalid JSON: {error}");
                        first_error.get_or_insert(error.to_string());
                        None
                    },
                }
            },
            Err(error) => {
                result.controller_status = format!("unavailable: {error}");
                first_error.get_or_insert(error);
                None
            },
        }
    } else {
        result.did_status = "unsupported DID method".into();
        result.controller_status = "not fetched".into();
        first_error = Some("unsupported DID method".into());
        None
    };

    let profile = match crate::identity_inspection::webid_profile_url(&pair.webid) {
        Ok(_profile_url) => {
            if offline {
                inputs
                    .cached_documents
                    .get(&format!("webid-profile\0{}", pair.webid))
                    .cloned()
                    .ok_or_else(|| "no retained WebID profile response".to_string())
            } else {
                crate::identity_inspection::fetch_document(
                    DocumentKind::WebIdProfile,
                    &pair.webid,
                    inputs.request.source.capture_hash.clone(),
                    limits,
                    runtime,
                    transport.clone(),
                )
            }
        },
        Err(error) => Err(error),
    };
    let profile_dataset = match profile {
        Ok(evidence) => {
            if let Err(error) = retain_if_selected(&inputs.request, &evidence, trail) {
                first_error.get_or_insert(error.clone());
                result.profile_input_status = format!("retention failed: {error}");
            } else if offline {
                result.profile_input_status = "reused retained input for offline recheck".into();
            } else if inputs.request.keep_documents {
                result.profile_input_status = "exact profile input retained".into();
            } else {
                result.profile_input_status = "used for this check".into();
            }
            match crate::identity_inspection::parse_profile(&evidence, pair) {
                Ok((dataset, graph)) => {
                    let webid = oxrdf::NamedNode::new_unchecked(pair.webid.clone());
                    let did =
                        oxrdf::Term::NamedNode(oxrdf::NamedNode::new_unchecked(pair.did.clone()));
                    let predicate = oxrdf::NamedNode::new_unchecked(
                        crate::identity_inspection::ALSO_KNOWN_AS_IRI,
                    );
                    let subject = oxrdf::NamedOrBlankNode::from(webid);
                    let found = dataset
                        .quads_matching(
                            mere::dataset::View::Live,
                            Some(&subject),
                            Some(&predicate),
                            Some(&did),
                            Some(&graph),
                        )
                        .next()
                        .is_some();
                    if found {
                        result.profile_status =
                            "exact WebID subject and alsoKnownAs link present".into();
                    } else {
                        result.profile_status =
                            "profile does not assert the exact reciprocal link".into();
                    }
                    let profile_dataset = Some((dataset, graph, found));
                    profile_dataset
                },
                Err(error) => {
                    first_error.get_or_insert(error.clone());
                    result.profile_status = "profile RDF could not be parsed".into();
                    None
                },
            }
        },
        Err(error) => {
            result.profile_status = format!("unavailable: {error}");
            first_error.get_or_insert(error);
            None
        },
    };

    match (controller, profile_dataset) {
        (Some(document), Some((dataset, graph, _))) if did_key => {
            result.reciprocal_status =
                "did:key cannot declare mutable aliases; local key resolution only".into();
            let _ = (document, dataset, graph);
        },
        (Some(document), Some((dataset, graph, true))) => {
            match mere::identity::verify_reciprocal_also_known_as(
                &document,
                &dataset,
                &graph,
                &pair.did,
                &pair.webid,
            ) {
                Ok(()) => result.reciprocal_status = "both exact directions verified".into(),
                Err(error) => {
                    result.reciprocal_status = format!("refused: {error}");
                    first_error.get_or_insert(error.to_string());
                },
            }
        },
        (Some(_), Some(_)) => {
            result.reciprocal_status = "missing profile-side assertion".into();
            first_error.get_or_insert("the WebID profile lacks the reciprocal assertion".into());
        },
        _ => result.reciprocal_status = "not verified; one or more inputs unavailable".into(),
    }
    (result, first_error)
}

fn retain_if_selected(
    request: &SourceRequest,
    evidence: &AcquiredDocument,
    trail: &armillary::ActorHandle<crate::trail_memory::TrailCommand>,
) -> Result<(), String> {
    if !request.keep_documents {
        return Ok(());
    }
    let (reply, response) = mpsc::sync_channel(1);
    if !trail.command(
        crate::trail_memory::TrailCommand::StoreKeptIdentityDocument {
            request: request.clone(),
            evidence: evidence.clone(),
            reply,
        },
    ) {
        return Err("The custody actor did not accept the document.".into());
    }
    response
        .recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
#[path = "identity_worker_tests.rs"]
mod tests;
