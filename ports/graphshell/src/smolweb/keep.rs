use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use eidetic::{CaptureContent, Hash, ResourceCaptureStore};
use graphshell_host::link_inspection::{LinkTarget, inspect_link, linked_accesses};
use graphshell_host::mere_host::MereHost;
use kernel::graph::RelationClaim;
use kernel::graph::apply::{GraphDelta, apply_graph_delta};
use mere::profile::core::ids as core_ids;
use muniment::Backend;
use page_load::wire::Outcome;
use periplus::FacetId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{GatewayRead, Skipped, bare, is_gopher, is_nomadnet, show};
use crate::capture::{CaptureBackend, CaptureBatch, CaptureError};
use crate::product::ProductHost;

const SCHEMA: &str = "graphshell.smolweb/v1";
const RECORD_PREFIX: &str = "graphshell/smolweb/v1/";
const CREATION_STAMP: &str = "visit.history";
pub const SMOLWEB_FACET: &str = "graphshell.smolweb/v1";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReadRoute {
    pub requested_url: String,
    pub redirects: Vec<String>,
    pub media_type: String,
    pub status: Option<u8>,
    pub gateway: String,
    pub gateway_operator: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub this_device: bool,
    pub gateway_saw_certificate: Option<String>,
    pub skipped: Vec<Skipped>,
    pub read_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptRead {
    pub schema: String,
    pub url: String,
    pub route: ReadRoute,
    pub capture: String,
    pub bytes: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct ReadFacet {
    route: ReadRoute,
    created: bool,
}

impl ReadRoute {
    pub(super) fn new(read: &GatewayRead, read_at_ms: u64) -> Result<Self, CaptureError> {
        let head = &read.answer.head;
        let Outcome::Document { media_type, status } = &head.outcome else {
            return Err(invalid("the site did not send a page"));
        };
        Ok(Self {
            requested_url: head.requested_url.clone(),
            redirects: head.redirects.clone(),
            media_type: media_type.clone(),
            status: *status,
            gateway: read.gateway.name.clone(),
            gateway_operator: read.gateway.operator.clone(),
            this_device: read.gateway.is_this_device(),
            gateway_saw_certificate: head.gateway_saw_certificate.clone(),
            skipped: read.skipped.clone(),
            read_at_ms,
        })
    }

    fn readable(&self) -> Result<String, CaptureError> {
        let mut parts = self.media_type.split(';').map(str::trim);
        let mime = parts.next().unwrap_or_default().to_ascii_lowercase();
        if !matches!(
            mime.as_str(),
            "text/gemini" | "text/plain" | "text/micron" | "application/gopher-menu"
        ) {
            return Err(invalid(format!("{mime} cannot be shown here yet")));
        }
        let charset = parts
            .filter_map(|part| part.split_once('='))
            .find(|(name, _)| name.trim().eq_ignore_ascii_case("charset"))
            .map_or_else(String::new, |(_, value)| {
                value.trim().trim_matches('"').to_ascii_lowercase()
            });
        if !matches!(charset.as_str(), "" | "utf-8" | "utf8" | "us-ascii") {
            return Err(invalid(format!("{charset} text cannot be shown here yet")));
        }
        Ok(mime)
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![if self.this_device {
            "Read by Djinn on this computer, straight from the site.".into()
        } else {
            format!(
                "Read through {}, run by {}. The gateway can see which pages you ask it for.",
                self.gateway, self.gateway_operator
            )
        }];
        let reader = if self.this_device {
            "This computer"
        } else {
            "The gateway"
        };
        lines.extend(
            self.skipped
                .iter()
                .map(|skipped| format!("{} was passed over: {}", skipped.gateway, skipped.problem)),
        );
        if let Some(status) = self.status {
            lines.push(format!(
                "The site answered {status} with {}.",
                self.media_type
            ));
        }
        lines.extend(
            self.redirects
                .iter()
                .map(|address| format!("The site sent this read on to {address}")),
        );
        lines.push(match &self.gateway_saw_certificate {
            Some(certificate) => format!(
                "{reader} saw site certificate {certificate}. This browser did not check it."
            ),
            None if is_nomadnet(&self.requested_url) => format!(
                "Reticulum encrypted this page between {} and the node.",
                reader.to_lowercase()
            ),
            None if is_gopher(&self.requested_url) => {
                format!(
                    "Gopher has no encryption. Anyone between {} and the site could have \
                     read or changed this page.",
                    reader.to_lowercase()
                )
            },
            None => format!("{reader} reported no site certificate."),
        });
        lines
    }
}

pub fn readable(read: &GatewayRead) -> Result<(), String> {
    ReadRoute::new(read, 0)
        .and_then(|route| route.readable())
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn read_route(graph: &kernel::graph::Graph, id: Uuid) -> Option<ReadRoute> {
    let value = graph.facets().get(&id, &FacetId::new(SMOLWEB_FACET))?;
    Some(
        serde_json::from_value::<ReadFacet>(value.clone())
            .ok()?
            .route,
    )
}

fn store_error(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::Store(error.to_string())
}

fn invalid(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::InvalidFacet(error.to_string())
}

fn record_key(address: &str) -> String {
    format!("{RECORD_PREFIX}{}", Hash::of(address.as_bytes()).to_hex())
}

impl KeptRead {
    pub fn original(&self) -> Result<Vec<u8>, CaptureError> {
        let bytes = STANDARD.decode(&self.bytes).map_err(invalid)?;
        if Hash::of(&bytes).to_hex() != self.capture {
            return Err(invalid("the kept page does not match its record"));
        }
        Ok(bytes)
    }
}

fn decode(bytes: &[u8]) -> Result<KeptRead, CaptureError> {
    let record: KeptRead = serde_json::from_slice(bytes).map_err(invalid)?;
    if record.schema != SCHEMA {
        return Err(invalid("the kept page has another format"));
    }
    record.original()?;
    Ok(record)
}

pub async fn load_read<B: Backend>(
    store: &B,
    address: &str,
) -> Result<Option<KeptRead>, CaptureError> {
    let address = bare(address).map_err(invalid)?;
    store
        .get(&record_key(&address))
        .await
        .map_err(store_error)?
        .map(|bytes| decode(&bytes))
        .transpose()
        .map(|record| record.filter(|record| record.url == address))
}

/// Gopher text has no declared character set, and ends with a line holding one full stop.
fn text_of(address: &str, mime: &str, bytes: &[u8]) -> String {
    if !is_gopher(address) {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut text = std::str::from_utf8(bytes).map_or_else(
        |_| bytes.iter().map(|byte| char::from(*byte)).collect(),
        str::to_owned,
    );
    let body = text.trim_end_matches(['\r', '\n']);
    if mime == "text/plain" && (body == "." || body.ends_with("\n.")) {
        text.truncate(body.len() - 1);
    }
    text
}

fn title(text: &str) -> Option<&str> {
    let mut fenced = false;
    text.lines().find_map(|line| {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let heading = line.strip_prefix("# ").filter(|_| !fenced)?.trim();
        (!heading.is_empty()).then_some(heading)
    })
}

pub async fn keep_read<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    read: &GatewayRead,
    from: Option<Uuid>,
    persona: &str,
    read_at_ms: u64,
) -> Result<Uuid, CaptureError> {
    let route = ReadRoute::new(read, read_at_ms)?;
    let mime = route.readable()?;
    let record = KeptRead {
        schema: SCHEMA.into(),
        url: bare(&read.answer.head.final_url).map_err(invalid)?,
        route,
        capture: Hash::of(&read.answer.body).to_hex(),
        bytes: STANDARD.encode(&read.answer.body),
    };
    let text = text_of(&record.url, &mime, &read.answer.body);
    let key = record_key(&record.url);
    let held = store.get(&key).await.map_err(store_error)?;
    let asserter = asserter(persona);
    let (candidate, member) = host.edit_candidate(|host| {
        host.through("browser.smolweb".into(), |host| {
            project(host, &record, &mime, text, from, &asserter)
        })
    })?;
    let batch = CaptureBatch::new(store);
    let ledger = ResourceCaptureStore::new(&batch);
    ledger
        .forget(&record.url, CaptureContent::ObservedDocument)
        .await
        .map_err(store_error)?;
    ledger
        .record(
            &record.url,
            Hash::of(&read.answer.body),
            CaptureContent::ObservedDocument,
            read_at_ms,
        )
        .await
        .map_err(store_error)?;
    let bytes = serde_json::to_vec(&record).map_err(store_error)?;
    batch.put(&key, &bytes).await.map_err(store_error)?;
    host.commit_candidate(candidate, read_at_ms / 1000, batch.into_extra((key, held)))
        .await?;
    Ok(member)
}

fn read_facet<B: Backend>(host: &MereHost<B>, id: Uuid) -> Option<ReadFacet> {
    let value = host
        .graph()
        .facets()
        .get(&id, &FacetId::new(SMOLWEB_FACET))?;
    serde_json::from_value(value.clone()).ok()
}

fn project<B: Backend>(
    host: &mut MereHost<B>,
    record: &KeptRead,
    mime: &str,
    text: String,
    from: Option<Uuid>,
    asserter: &str,
) -> Result<Uuid, CaptureError> {
    let is_new = host.graph().get_node_by_url(&record.url).is_none();
    let member = host.create_address(&record.url, "")?;
    let created = is_new || read_facet(host, member).is_some_and(|facet| facet.created);
    let key = host
        .graph()
        .get_node_key_by_id(member)
        .ok_or_else(|| invalid("the page's object is missing"))?;
    let heading = if is_nomadnet(&record.url) {
        show::micron_title(&record.url, &text)
    } else {
        title(&text)
            .filter(|_| !is_gopher(&record.url))
            .map(str::to_owned)
    };
    let origin = from
        .filter(|from| *from != member)
        .and_then(|from| host.graph().get_node_key_by_id(from));
    let mime = mime.to_owned();
    host.mutate_product_graph(|graph| {
        if let Some(title) = heading.filter(|_| created) {
            apply_graph_delta(graph, GraphDelta::SetNodeTitle { key, title });
        }
        apply_graph_delta(
            graph,
            GraphDelta::SetNodeMimeHint {
                key,
                mime_hint: Some(mime),
            },
        );
        apply_graph_delta(
            graph,
            GraphDelta::SetNodeBody {
                key,
                body: Some(text),
            },
        );
        if let Some(from) = origin {
            apply_graph_delta(
                graph,
                GraphDelta::AssertRelation {
                    from,
                    to: key,
                    relation: RelationClaim::of(core_ids::REL_HYPERLINK),
                    asserter_iri: asserter.to_owned(),
                },
            );
        }
    })?;
    host.set_facet(
        key,
        SMOLWEB_FACET,
        serde_json::json!(ReadFacet {
            route: record.route.clone(),
            created,
        }),
    )?;
    Ok(member)
}

fn asserter(persona: &str) -> String {
    format!("{persona}/smolweb")
}

pub(crate) fn created_here_only<B: Backend>(
    host: &MereHost<B>,
    id: Uuid,
    own_facet: &str,
    asserter: &str,
) -> Result<bool, CaptureError> {
    for neighbor in linked_accesses(host.graph(), id).map_err(CaptureError::InvalidFacet)? {
        let link = inspect_link(host.graph(), LinkTarget::new(id, neighbor.member))
            .map_err(CaptureError::InvalidFacet)?;
        let ours = link
            .records
            .iter()
            .flat_map(|record| &record.statements)
            .all(|statement| statement.provenance_iri.as_deref() == Some(asserter));
        if !ours {
            return Ok(false);
        }
    }
    Ok(!host.graph().facets().facets_of(&id).is_some_and(|facets| {
        facets
            .iter()
            .any(|(facet, _)| ![own_facet, CREATION_STAMP].contains(&facet.as_str()))
    }))
}

pub async fn forget_read<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    address: &str,
    remove_object: bool,
    persona: &str,
    saved_at_secs: u64,
) -> Result<bool, CaptureError> {
    let address = bare(address).map_err(invalid)?;
    let key = record_key(&address);
    let Some(held) = store.get(&key).await.map_err(store_error)? else {
        return Ok(false);
    };
    let (candidate, ()) = host.edit_candidate(|host| {
        host.through("browser.smolweb".into(), |host| {
            let Some((node, id)) = host
                .graph()
                .get_node_by_url(&address)
                .map(|(key, node)| (key, node.id))
            else {
                return Ok(());
            };
            let remove = remove_object
                && read_facet(host, id).is_some_and(|facet| facet.created)
                && created_here_only(host, id, SMOLWEB_FACET, &asserter(persona))?;
            host.mutate_product_graph(|graph| {
                if remove {
                    apply_graph_delta(graph, GraphDelta::RemoveNode { key: node });
                    return;
                }
                apply_graph_delta(
                    graph,
                    GraphDelta::SetNodeBody {
                        key: node,
                        body: None,
                    },
                );
                apply_graph_delta(
                    graph,
                    GraphDelta::RemoveNodeFacet {
                        key: node,
                        facet: SMOLWEB_FACET.to_string(),
                    },
                );
            })?;
            Ok::<_, CaptureError>(())
        })
    })?;
    let batch = CaptureBatch::new(store);
    ResourceCaptureStore::new(&batch)
        .forget(&address, CaptureContent::ObservedDocument)
        .await
        .map_err(store_error)?;
    batch.delete(&key).await.map_err(store_error)?;
    host.commit_candidate(
        candidate,
        saved_at_secs,
        batch.into_extra((key, Some(held))),
    )
    .await?;
    Ok(true)
}
