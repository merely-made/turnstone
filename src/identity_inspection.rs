// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Product-side identity inspection for one explicitly kept page capture.
//!
//! This module keeps the browser's acquisition, capture binding, and display
//! states separate from Mere's document and relationship checks.

use crate::saved_sources::KeptSource;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;
pub const MAX_PAIRS_PER_INSPECTION: usize = 8;
pub(crate) const MAX_CONTROLLER_BYTES: usize = MAX_DOCUMENT_BYTES;
pub(crate) const DOCUMENT_KEY_PREFIX: &str = "identity-document/v1/";
pub const ALSO_KNOWN_AS_IRI: &str = "https://www.w3.org/ns/activitystreams#alsoKnownAs";

/// The identity document requested by one explicit Inspect action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DocumentKind {
    /// A DID Core controller document used to validate a `did:web` subject.
    DidController,
    /// The HTTPS representation of a WebID profile, retrieved without its fragment.
    WebIdProfile,
}
impl DocumentKind {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::DidController => "did-controller",
            Self::WebIdProfile => "webid-profile",
        }
    }
}

/// A bounded, host-acquired identity document. The subject retains its exact
/// identifier; a WebID fragment is removed only from the requested URL.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcquiredDocument {
    /// Hash of the kept source capture that selected this document.
    pub source_capture_hash: String,
    /// Document route used for this acquisition.
    pub kind: DocumentKind,
    /// Full DID or WebID, including a WebID fragment.
    pub subject: String,
    /// Initial HTTPS URL sent to Fetch.
    pub requested_url: String,
    /// Final same-origin HTTPS URL after redirects.
    pub response_url: String,
    /// Response media type, if present.
    pub content_type: Option<String>,
    /// Unix time in milliseconds when the response was acquired.
    pub acquired_at_ms: u64,
    /// BLAKE3 digest of the exact response body bytes.
    pub body_hash: String,
    /// Exact response body bytes.
    pub body: Vec<u8>,
}

/// Host policy for one identity-document request.
#[derive(Clone, Copy, Debug)]
pub struct AcquisitionPolicy {
    /// Maximum decoded response body size.
    pub max_response_bytes: usize,
    /// Maximum Fetch redirects for this request.
    pub max_redirects: u32,
    /// Wall-clock limit covering redirects and body reading.
    pub timeout: std::time::Duration,
}

/// Fetch one DID controller or WebID profile through an anonymous, isolated
/// Fetch context. Every redirect hop must remain on the original HTTPS origin.
/// The caller supplies the host transport so tests and native hosts can apply
/// their own wire implementation without sharing page cookies.
///
/// # Errors
///
/// Returns an error for invalid subjects, non-HTTPS or cross-origin redirects,
/// unsuccessful responses, oversized bodies, transport failures, or timeouts.
pub async fn acquire_document(
    kind: DocumentKind,
    subject: &str,
    source_capture_hash: &str,
    policy: AcquisitionPolicy,
    transport: std::sync::Arc<dyn netfetcher::Transport>,
) -> Result<AcquiredDocument, String> {
    if policy.max_response_bytes == 0 {
        return Err("identity document response byte limit is zero".into());
    }
    let requested_url = match kind {
        DocumentKind::DidController => did_web_controller_url(subject)?,
        DocumentKind::WebIdProfile => webid_profile_url(subject)?,
    };
    let requested_text = requested_url.to_string();
    let original_origin = requested_url.origin();
    let mut context = netfetcher::FetchContext::permissive();
    context.transport = std::sync::Arc::new(CheckedTransport {
        origin: original_origin,
        inner: transport,
    });
    context.redirect_limit = policy.max_redirects;
    context.response_max_body_bytes = Some(policy.max_response_bytes);
    let response = tokio::time::timeout(policy.timeout, async {
        let mut request = netfetcher::Request::get(requested_url.clone());
        request.headers.push((
            "accept".into(),
            "application/ld+json, text/turtle, application/trig, application/n-quads, application/rdf+xml, text/html;q=0.7".into(),
        ));
        request.credentials = netfetcher::Credentials::Omit;
        request.cache = netfetcher::CacheMode::NoStore;
        request.redirect = netfetcher::RedirectMode::Follow;
        let mut response = netfetcher::fetch(request, &context).await;
        if response.is_network_error() || !(200..300).contains(&response.status) {
            return Err(format!("HTTP response status {}", response.status));
        }
        let mut response_url = response.url_list.last().cloned().unwrap_or(requested_url.clone());
        if kind == DocumentKind::WebIdProfile {
            response_url.set_fragment(None);
        }
        if response_url.scheme() != "https"
            || !response_url.username().is_empty()
            || response_url.password().is_some()
            || response_url.origin() != requested_url.origin()
        {
            return Err("identity response left its anonymous HTTPS origin".into());
        }
        let content_type = response.headers.iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
            .map(|(_, value)| value.clone());
        let mut body = Vec::new();
        while let Some(chunk) = response.body.next_chunk().await {
            let chunk = chunk.map_err(|error| error.to_string())?;
            if chunk.len() > policy.max_response_bytes.saturating_sub(body.len()) {
                return Err("identity document exceeded the response byte limit".into());
            }
            body.extend_from_slice(&chunk);
        }
        Ok((response_url, content_type, body))
    }).await.map_err(|_| "identity document request timed out".to_string())??;
    let (response_url, content_type, body) = response;
    let acquired_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis()
        .min(u64::MAX as u128) as u64;
    Ok(AcquiredDocument {
        source_capture_hash: source_capture_hash.to_owned(),
        kind,
        subject: subject.to_owned(),
        requested_url: requested_text,
        response_url: response_url.to_string(),
        content_type,
        acquired_at_ms,
        body_hash: blake3::hash(&body).to_hex().to_string(),
        body,
    })
}

struct CheckedTransport {
    origin: url::Origin,
    inner: std::sync::Arc<dyn netfetcher::Transport>,
}
impl netfetcher::Transport for CheckedTransport {
    fn send(&self, request: netfetcher::WireRequest) -> netfetcher::TransportFuture<'_> {
        if request.url.scheme() != "https"
            || !request.url.username().is_empty()
            || request.url.password().is_some()
            || request.url.origin() != self.origin
        {
            return Box::pin(async { None });
        }
        self.inner.send(request)
    }
}

/// Map a WebID to its HTTPS retrieval address while preserving its full IRI
/// separately as the RDF subject.
///
/// # Errors
///
/// Returns an error if the WebID is malformed, not HTTPS, or contains user
/// information.
pub fn webid_profile_url(webid: &str) -> Result<url::Url, String> {
    let mut url = url::Url::parse(webid).map_err(|error| error.to_string())?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || url.username() != ""
        || url.password().is_some()
    {
        return Err("The WebID profile must be an HTTPS URL without user information.".into());
    }
    url.set_fragment(None);
    Ok(url)
}

/// Map a `did:web` identifier to its controller document's HTTPS address.
///
/// # Errors
///
/// Returns an error when the DID is malformed or outside Mere's supported
/// `did:web` URL profile.
pub fn did_web_controller_url(did: &str) -> Result<url::Url, String> {
    mere::identity::did_web_document_url(did).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pair {
    pub did: String,
    pub webid: String,
}

pub(crate) type IdentityDocumentEvidence = AcquiredDocument;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PairResult {
    pub pair: Pair,
    pub claim_status: String,
    pub did_status: String,
    pub controller_status: String,
    pub profile_status: String,
    pub reciprocal_status: String,
    pub controller_input_status: String,
    pub profile_input_status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub request: uuid::Uuid,
    pub generation: uuid::Uuid,
    pub pane: crate::panes::PaneId,
    pub source: KeptSource,
    pub graph: String,
    pub offline: bool,
    pub summary: String,
    pub pairs: Vec<PairResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceRequest {
    pub request: uuid::Uuid,
    pub generation: uuid::Uuid,
    pub pane: crate::panes::PaneId,
    pub source: KeptSource,
    pub capture: crate::source_capture::CaptureRequest,
    pub stored: crate::action::StoredSourceDocument,
    pub directory: std::path::PathBuf,
    pub keep_documents: bool,
}

pub(crate) struct Inputs {
    pub request: SourceRequest,
    pub graph: String,
    pub pairs: Vec<Pair>,
    pub quads: Vec<oxrdf::Quad>,
    pub cached_documents: BTreeMap<String, IdentityDocumentEvidence>,
}

pub(crate) fn document_key(source: &KeptSource, kind: &str, subject: &str) -> String {
    let input_hash = blake3::hash(format!("{kind}\0{subject}").as_bytes()).to_hex();
    format!("{DOCUMENT_KEY_PREFIX}{}/{input_hash}", source.capture_hash)
}

use mere::acquire::page_claims::KeptPageClaims;

pub(crate) fn get_document(
    inputs: &Inputs,
    subject: &str,
    kind: DocumentKind,
    offline: bool,
    limits: &crate::client_limits::BrowserClientLimits,
    runtime: Option<&tokio::runtime::Runtime>,
    transport: Arc<dyn netfetcher::Transport>,
) -> Result<AcquiredDocument, String> {
    if offline {
        return inputs
            .cached_documents
            .get(&format!("{}\0{subject}", kind.key()))
            .cloned()
            .ok_or_else(|| format!("no retained {} response", kind.key()));
    }
    fetch_document(
        kind,
        subject,
        inputs.request.source.capture_hash.clone(),
        limits,
        runtime,
        transport,
    )
}

pub(crate) fn fetch_document(
    kind: DocumentKind,
    subject: &str,
    source_capture_hash: String,
    limits: &crate::client_limits::BrowserClientLimits,
    runtime: Option<&tokio::runtime::Runtime>,
    transport: Arc<dyn netfetcher::Transport>,
) -> Result<AcquiredDocument, String> {
    let runtime = runtime.ok_or("The identity fetch runtime could not start.")?;
    let byte_cap = crate::identity_inspection::MAX_DOCUMENT_BYTES
        .min(limits.resources.max_response_bytes)
        .min(limits.fetch.max_page_bytes);
    runtime.block_on(crate::identity_inspection::acquire_document(
        kind,
        subject,
        &source_capture_hash,
        AcquisitionPolicy {
            max_response_bytes: byte_cap,
            max_redirects: limits.fetch.max_http_redirects,
            timeout: limits.fetch.timeout,
        },
        transport,
    ))
}

pub(crate) fn parse_profile(
    evidence: &AcquiredDocument,
    pair: &Pair,
) -> Result<(mere::dataset::IndexedDataset, oxrdf::GraphName), String> {
    let response_url =
        url::Url::parse(&evidence.response_url).map_err(|error| error.to_string())?;
    let graph_node = oxrdf::NamedNode::new(format!(
        "urn:mere:webid-profile:{}",
        blake3::hash(&evidence.body).to_hex()
    ))
    .map_err(|error| error.to_string())?;
    let graph = oxrdf::GraphName::NamedNode(graph_node.clone());
    let content_type = evidence
        .content_type
        .as_deref()
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let dataset = if matches!(content_type.as_str(), "text/html" | "application/xhtml+xml") {
        let html = std::str::from_utf8(&evidence.body)
            .map_err(|error| format!("WebID profile HTML is not UTF-8: {error}"))?;
        let dom = genet_static_dom::StaticDocument::parse(html);
        let base = crate::swatch_pane::document_base(&dom, &response_url);
        let extracted = crate::swatch_pane::process_html_json_ld(
            &dom,
            &base,
            &crate::swatch_pane::JsonLdScriptSelection::All,
            crate::swatch_pane::JsonLdProcessingStrictness::PreserveDiagnostics,
        )
        .map_err(|error| format!("WebID profile HTML extraction failed: {error:?}"))?;
        KeptPageClaims::new(graph_node, &extracted.claims).dataset()
    } else {
        let format = mere::acquire::negotiate::format_for_media_type(&content_type)
            .ok_or_else(|| format!("unsupported WebID profile media type: {content_type}"))?;
        let parsed = mere::formats::parse::parse(
            format,
            &evidence.body,
            Some(response_url.as_str()),
            mere::ContextCache::full(),
        )
        .map_err(|error| error.to_string())?;
        mere::dataset::IndexedDataset::from_quads(parsed.quads(mere::dataset::View::Live).map(
            |mut quad| {
                quad.graph_name = graph.clone();
                (quad, true)
            },
        ))
    };
    if !dataset
        .quads_matching(
            mere::dataset::View::Live,
            Some(&oxrdf::NamedOrBlankNode::from(
                oxrdf::NamedNode::new(pair.webid.clone()).map_err(|error| error.to_string())?,
            )),
            None,
            None,
            Some(&graph),
        )
        .next()
        .is_some()
    {
        return Err("WebID profile does not describe the exact WebID subject.".into());
    }
    Ok((dataset, graph))
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    struct RedirectWire {
        count: AtomicUsize,
        cross_origin: bool,
    }

    impl netfetcher::Transport for RedirectWire {
        fn send(&self, request: netfetcher::WireRequest) -> netfetcher::TransportFuture<'_> {
            let hop = self.count.fetch_add(1, Ordering::SeqCst);
            if request.headers.iter().any(|(name, _)| {
                name.eq_ignore_ascii_case("cookie") || name.eq_ignore_ascii_case("authorization")
            }) {
                return Box::pin(async { None });
            }
            let response = if hop == 0 {
                let location = if self.cross_origin {
                    "https://elsewhere.example/profile"
                } else {
                    "/profile-final"
                };
                netfetcher::RawResponse::once(
                    302,
                    vec![("location".into(), location.into())],
                    bytes::Bytes::new(),
                )
            } else {
                netfetcher::RawResponse::once(
                    200,
                    vec![("content-type".into(), "text/turtle".into())],
                    bytes::Bytes::from_static(
                        b"<https://alice.example/id#me> <urn:test:p> <urn:test:o> .",
                    ),
                )
            };
            Box::pin(async move { Some(response) })
        }
    }

    fn policy() -> AcquisitionPolicy {
        AcquisitionPolicy {
            max_response_bytes: 1024,
            max_redirects: 3,
            timeout: std::time::Duration::from_secs(2),
        }
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    #[test]
    fn injected_wire_runs_anonymous_same_origin_redirect_and_records_final_response() {
        let wire = Arc::new(RedirectWire {
            count: AtomicUsize::new(0),
            cross_origin: false,
        });
        let evidence = runtime()
            .block_on(acquire_document(
                DocumentKind::WebIdProfile,
                "https://alice.example/profile#me",
                "capture-hash",
                policy(),
                wire.clone(),
            ))
            .unwrap();
        assert_eq!(wire.count.load(Ordering::SeqCst), 2);
        assert_eq!(evidence.subject, "https://alice.example/profile#me");
        assert_eq!(evidence.requested_url, "https://alice.example/profile");
        assert_eq!(evidence.response_url, "https://alice.example/profile-final");
        assert_eq!(evidence.content_type.as_deref(), Some("text/turtle"));
        assert_eq!(
            evidence.body,
            b"<https://alice.example/id#me> <urn:test:p> <urn:test:o> ."
        );
    }

    #[test]
    fn injected_wire_blocks_cross_origin_redirect_before_second_hop() {
        let wire = Arc::new(RedirectWire {
            count: AtomicUsize::new(0),
            cross_origin: true,
        });
        let result = runtime().block_on(acquire_document(
            DocumentKind::WebIdProfile,
            "https://alice.example/profile#me",
            "capture-hash",
            policy(),
            wire.clone(),
        ));
        assert!(result.is_err());
        assert_eq!(wire.count.load(Ordering::SeqCst), 1);
    }
}
