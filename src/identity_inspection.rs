use crate::saved_sources::KeptSource;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;
pub const MAX_PAIRS_PER_INSPECTION: usize = 8;
pub(crate) const MAX_CONTROLLER_BYTES: usize = MAX_DOCUMENT_BYTES;
pub(crate) const DOCUMENT_KEY_PREFIX: &str = "identity-document/v1/";
pub const ALSO_KNOWN_AS_IRI: &str = "https://www.w3.org/ns/activitystreams#alsoKnownAs";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DocumentKind {
    DidController,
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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcquiredDocument {
    pub source_capture_hash: String,
    pub kind: DocumentKind,
    pub subject: String,
    pub requested_url: String,
    pub response_url: String,
    pub content_type: Option<String>,
    pub acquired_at_ms: u64,
    pub body_hash: String,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct AcquisitionPolicy {
    pub max_response_bytes: usize,
    pub max_redirects: u32,
    pub timeout: std::time::Duration,
}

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
        if let Some(why) = &response.unreached {
            return Err(why.to_string());
        }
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
            return Box::pin(async { Err(netfetcher::WireError::Refused) });
        }
        self.inner.send(request)
    }

    fn network(&self) -> &std::sync::Arc<netfetcher::Network> {
        self.inner.network()
    }

    fn network_changed(&self) {
        self.inner.network_changed();
    }
}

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
        // Sites let visitors add attributes more often than scripts, so only scripts speak for the owner.
        let options = mere::acquire::markup::ReadOptions {
            syntaxes: vec![mere::acquire::page_claims::Syntax::JsonLd],
            ..Default::default()
        };
        let claims = crate::swatch_pane::read_statements(&dom, &response_url, &options);
        KeptPageClaims::new(graph_node, &claims).dataset()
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
                return Box::pin(async { Err(netfetcher::WireError::Refused) });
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
            Box::pin(async move { Ok(response) })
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

    #[test]
    fn html_profiles_accept_json_ld_but_not_markup_from_the_same_page() {
        let pair = Pair {
            did: "did:web:alice.example".into(),
            webid: "https://alice.example/profile#me".into(),
        };
        let url = "https://alice.example/profile";
        let profile = |body: &str| AcquiredDocument {
            source_capture_hash: "capture-hash".into(),
            kind: DocumentKind::WebIdProfile,
            subject: pair.webid.clone(),
            requested_url: url.into(),
            response_url: url.into(),
            content_type: Some("text/html; charset=utf-8".into()),
            acquired_at_ms: 0,
            body_hash: blake3::hash(body.as_bytes()).to_hex().to_string(),
            body: body.as_bytes().to_vec(),
        };
        let markup = r#"<p about="https://alice.example/profile#me" property="urn:rdfa">RDFa</p>
            <div itemscope itemid="https://alice.example/profile#me" itemtype="https://example.org/Person">
                <span itemprop="name">Microdata</span>
            </div>"#;
        assert!(parse_profile(&profile(markup), &pair).is_err());
        let script = r#"<script type="application/ld+json">
            {"@id":"https://alice.example/profile#me","urn:script":"JSON-LD"}
            </script>"#;
        let (dataset, _) = parse_profile(&profile(&format!("{markup}{script}")), &pair).unwrap();
        let mut claims = dataset.quads(mere::dataset::View::Live);
        assert_eq!(claims.next().unwrap().predicate.as_str(), "urn:script");
        assert!(claims.next().is_none());
    }
}
