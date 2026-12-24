use std::future::Future;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use gemot_site::named::{lock_on, open_with_key};
use gemot_site::shared_link::{SharedError, SharedKind, open_shared};
use graphshell_host::mere_host::MereHost;
use kernel::graph::RelationClaim;
use kernel::graph::apply::{GraphDelta, apply_graph_delta};
use mere::profile::core::ids as core_ids;
use muniment::Backend;
use periplus::FacetId;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::capture::{CaptureBackend, CaptureBatch, CaptureError};
use crate::product::ProductHost;
use crate::smolweb::{Gateway, Skipped, created_here_only};

pub use gemot_site::clip_file::ClipLink;
pub use gemot_site::named::ContentKey;
pub use gemot_site::shared_link::Shared;

mod words;
pub use words::{Words, kept_file, kept_on, signed_here, to_keep};

const SCHEMA: &str = "graphshell.signed-clip/v1";
const PREFIX: &str = "graphshell/signed-clip/v1/";
pub const CLIP_FACET: &str = "graphshell.signed-clip/v1";

/// The largest file kept in the browser's own storage.
const MAX_KEPT_BYTES: usize = 16 * 1024 * 1024;

pub fn max_file_bytes(link: &ClipLink) -> usize {
    SharedKind::of(&link.address)
        .max_file_bytes()
        .min(MAX_KEPT_BYTES)
}

pub fn noun(link: &ClipLink) -> &'static str {
    SharedKind::of(&link.address).noun()
}

pub fn noun_for(text: &str) -> &'static str {
    ClipLink::parse(text).map_or("clip", |link| noun(&link))
}

pub fn reads(text: &str) -> bool {
    ClipLink::parse(text).is_some()
}

pub fn address(text: &str) -> Option<String> {
    Some(ClipLink::parse(text)?.address.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSource {
    pub name: String,
    pub url: String,
}

impl ClipSource {
    /// This computer and the person's others, asked through Djinn.
    pub fn own_computers() -> Self {
        Self {
            name: "your computers".into(),
            url: crate::smolweb::THIS_DEVICE.into(),
        }
    }
}

pub fn sources(link: &ClipLink, hosts: &[Gateway]) -> Result<Vec<ClipSource>, String> {
    let file = link.file_name().ok_or("The link names no edition")?;
    let mut sources = Vec::new();
    if let Some(page) = &link.page {
        let mut url = Url::parse(page).map_err(|error| error.to_string())?;
        url.set_query(None);
        if !crate::smolweb::safe_to_ask(&url) {
            return Err(format!("{page} needs an https address"));
        }
        sources.push(ClipSource {
            name: url.host_str().unwrap_or(page).to_owned(),
            url: url.join(&file).map_err(|error| error.to_string())?.into(),
        });
    }
    for host in hosts {
        let folder = format!("{}/", host.base_url()?.trim_end_matches('/'));
        let url = format!("{folder}{file}");
        if sources.iter().all(|source| source.url != url) {
            sources.push(ClipSource {
                name: host.name.clone(),
                url,
            });
        }
    }
    Ok(sources)
}

#[derive(Clone, Debug)]
pub struct ClipRead {
    pub link: ClipLink,
    pub file: Vec<u8>,
    pub from: ClipSource,
    pub skipped: Vec<Skipped>,
    pub key: Option<ContentKey>,
}

fn open(
    link: &ClipLink,
    file: &[u8],
    key: Option<&ContentKey>,
    remembered: Option<&[u8]>,
) -> Result<Shared, SharedError> {
    match key {
        Some(key) => open_with_key(&link.address, file, key, remembered),
        None => open_shared(&link.address, file, remembered),
    }
}

/// Fetches from each source in turn. `unlock` gets a restricted file's lock and answers its key.
pub async fn read_clip<Fetch, Answer, Unlock, Key>(
    link: &ClipLink,
    sources: Vec<ClipSource>,
    mut fetch: Fetch,
    unlock: Unlock,
) -> Result<ClipRead, String>
where
    Fetch: FnMut(String) -> Answer,
    Answer: Future<Output = Result<Vec<u8>, String>>,
    Unlock: FnOnce(Vec<u8>) -> Key,
    Key: Future<Output = Result<ContentKey, String>>,
{
    let nowhere = sources
        .iter()
        .all(|from| from.url == crate::smolweb::THIS_DEVICE);
    let mut skipped = Vec::new();
    for from in sources {
        let answer = match fetch(from.url.clone()).await {
            Ok(file) => match open(link, &file, None, None) {
                Ok(_) => Ok(file),
                Err(error) if error.sealed() => {
                    let lock = lock_on(&link.address, &file, None);
                    let lock = lock.map_err(|error| error.to_string())?.to_bytes();
                    let key = unlock(lock).await.map_err(|problem| {
                        format!(
                            "{error}. This computer could not open it: {problem}. \
                             If you are one of them, open the link in Turnstone."
                        )
                    })?;
                    open(link, &file, Some(&key), None).map_err(|error| error.to_string())?;
                    return Ok(ClipRead {
                        link: link.clone(),
                        file,
                        from,
                        skipped,
                        key: Some(key),
                    });
                },
                Err(error) => Err(error.to_string()),
            },
            Err(problem) => Err(problem),
        };
        match answer {
            Ok(file) => {
                return Ok(ClipRead {
                    link: link.clone(),
                    file,
                    from,
                    skipped,
                    key: None,
                });
            },
            Err(problem) => skipped.push(Skipped {
                gateway: from.name,
                problem,
            }),
        }
    }
    let reasons: Vec<_> = skipped
        .iter()
        .map(|skipped| format!("{}: {}", skipped.gateway, skipped.problem))
        .collect();
    let what = noun(link);
    let mut problem = if nowhere {
        format!("This address does not say where the {what} is kept, and no clip host is listed.")
    } else {
        format!("The {what} could not be opened.")
    };
    if !reasons.is_empty() {
        problem = format!("{problem} {}", reasons.join(". "));
    }
    Err(problem)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ClipOrigin {
    pub publisher: String,
    pub edition: String,
    pub source_url: Option<String>,
    pub selector: Option<String>,
    pub made_with: String,
    pub signed_at_ms: u64,
    pub newer_edition: Option<String>,
    pub page: Option<String>,
    pub host: String,
    pub skipped: Vec<Skipped>,
    pub opened_at_ms: u64,
    #[serde(default)]
    pub folder: bool,
    #[serde(default)]
    pub restricted: bool,
}

impl ClipOrigin {
    fn new(read: &ClipRead, opened: &Shared, opened_at_ms: u64) -> Self {
        let edition = &opened.edition;
        Self {
            publisher: hex(&opened.key),
            edition: hex(&edition.id.0),
            source_url: opened.source_url.clone(),
            selector: opened.selector.clone(),
            made_with: edition.body.provenance.source.clone(),
            signed_at_ms: edition.body.provenance.created_ms,
            newer_edition: opened.newer.map(|id| hex(&id.0)),
            page: read.link.page.clone(),
            host: read.from.name.clone(),
            skipped: read.skipped.clone(),
            opened_at_ms,
            folder: opened.kind == SharedKind::Folder,
            restricted: read.key.is_some(),
        }
    }

    pub fn lines(&self) -> Vec<String> {
        let noun = if self.folder { "folder" } else { "clip" };
        let (vouched, made) = match &self.source_url {
            Some(source) => (
                "date and source are",
                format!("Clipped from {source} with {}.", self.made_with),
            ),
            None => ("date is", format!("Shared with {}.", self.made_with)),
        };
        let here = self.host == crate::smolweb::THIS_DEVICE;
        let mut lines = vec![
            format!(
                "Checked here: this {noun} is unchanged since key {} signed it.",
                self.publisher
            ),
            format!("The key does not say who the person is. The {vouched} the signer's own word."),
            made,
            if here {
                "Signed by this computer with a new key, tied to none of your profiles.".into()
            } else {
                format!("Fetched from {} and kept here.", self.host)
            },
        ];
        if self.restricted {
            lines.push(
                "Only the people it names can open it. This computer unlocked it for you.".into(),
            );
        }
        lines.extend(
            self.skipped
                .iter()
                .map(|skipped| format!("{} was passed over: {}", skipped.gateway, skipped.problem)),
        );
        lines.push(match &self.newer_edition {
            Some(newer) => format!("The same key has signed a newer edition, {newer}."),
            None if here => {
                "To share it, put its file on your site and send the link to the file's folder."
                    .into()
            },
            None => "A newer edition may exist. This link names only this one.".into(),
        });
        lines
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct KeptClip {
    schema: String,
    address: String,
    file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ClipFacet {
    origin: ClipOrigin,
    created: bool,
}

fn content_key(text: &str) -> Result<ContentKey, String> {
    let bytes = STANDARD.decode(text).map_err(|error| error.to_string())?;
    let bytes = bytes.try_into().map_err(|_| "the kept key is damaged")?;
    Ok(ContentKey::from_bytes(bytes))
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn store_error(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::Store(error.to_string())
}

fn invalid(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::InvalidFacet(error.to_string())
}

fn publisher_prefix(link: &ClipLink) -> Result<String, CaptureError> {
    let key = link
        .address
        .log_key()
        .ok_or_else(|| invalid("the address names no publisher"))?;
    Ok(format!("{PREFIX}{}/", hex(key)))
}

fn record_key(link: &ClipLink) -> Result<String, CaptureError> {
    let pin = link
        .address
        .pin
        .ok_or_else(|| invalid("the address names no edition"))?;
    Ok(format!("{}clip/{}", publisher_prefix(link)?, hex(&pin)))
}

fn evidence_key(link: &ClipLink) -> Result<String, CaptureError> {
    Ok(format!("{}evidence", publisher_prefix(link)?))
}

pub fn clip_origin(graph: &kernel::graph::Graph, id: Uuid) -> Option<ClipOrigin> {
    let value = graph.facets().get(&id, &FacetId::new(CLIP_FACET))?;
    Some(
        serde_json::from_value::<ClipFacet>(value.clone())
            .ok()?
            .origin,
    )
}

pub fn shareable(graph: &kernel::graph::Graph, id: Uuid) -> Option<String> {
    let page = clip_origin(graph, id)?.page?;
    let (_, node) = graph.get_node_by_id(id)?;
    let address = ClipLink::parse(node.url())?.address;
    Some(
        ClipLink {
            address,
            page: Some(page),
        }
        .to_string(),
    )
}

pub async fn load_clip<B: Backend>(store: &B, text: &str) -> Result<Option<Shared>, CaptureError> {
    let link = ClipLink::parse(text).ok_or_else(|| invalid("that is not a clip address"))?;
    let Some(bytes) = store.get(&record_key(&link)?).await.map_err(store_error)? else {
        return Ok(None);
    };
    let record: KeptClip = serde_json::from_slice(&bytes).map_err(invalid)?;
    if record.schema != SCHEMA || record.address != link.address.to_string() {
        return Err(invalid("the kept clip has another format"));
    }
    let file = STANDARD.decode(&record.file).map_err(invalid)?;
    let key = record.key.as_deref().map(content_key).transpose();
    let key = key.map_err(invalid)?;
    let evidence = store
        .get(&evidence_key(&link)?)
        .await
        .map_err(store_error)?;
    open(&link, &file, key.as_ref(), evidence.as_deref())
        .map(Some)
        .map_err(invalid)
}

fn asserter(persona: &str) -> String {
    format!("{persona}/signed-clip")
}

pub async fn keep_clip<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    read: &ClipRead,
    persona: &str,
    opened_at_ms: u64,
) -> Result<Uuid, CaptureError> {
    let (key, evidence_key) = (record_key(&read.link)?, evidence_key(&read.link)?);
    let batch = CaptureBatch::new(store);
    let remembered = batch.get(&evidence_key).await.map_err(store_error)?;
    let opened = open(
        &read.link,
        &read.file,
        read.key.as_ref(),
        remembered.as_deref(),
    )
    .map_err(invalid)?;
    let origin = ClipOrigin::new(read, &opened, opened_at_ms);
    let address = read.link.address.to_string();
    let record = KeptClip {
        schema: SCHEMA.into(),
        address: address.clone(),
        file: STANDARD.encode(&read.file),
        key: (read.key.as_ref()).map(|key| STANDARD.encode(key.as_bytes())),
    };
    let held = store.get(&key).await.map_err(store_error)?;
    let asserter = asserter(persona);
    let (candidate, member) = host.edit_candidate(|host| {
        host.through("browser.signed-clip".into(), |host| {
            project(host, &address, &opened, origin, &asserter)
        })
    })?;
    let bytes = serde_json::to_vec(&record).map_err(store_error)?;
    batch.put(&key, &bytes).await.map_err(store_error)?;
    batch
        .put(&evidence_key, &opened.evidence)
        .await
        .map_err(store_error)?;
    host.commit_candidate(
        candidate,
        opened_at_ms / 1000,
        batch.into_extra((key, held)),
    )
    .await?;
    Ok(member)
}

fn facet<B: Backend>(host: &MereHost<B>, id: Uuid) -> Option<ClipFacet> {
    let value = host.graph().facets().get(&id, &FacetId::new(CLIP_FACET))?;
    serde_json::from_value(value.clone()).ok()
}

fn project<B: Backend>(
    host: &mut MereHost<B>,
    address: &str,
    opened: &Shared,
    origin: ClipOrigin,
    asserter: &str,
) -> Result<Uuid, CaptureError> {
    let is_new = host.graph().get_node_by_url(address).is_none();
    let member = host.create_address(address, "")?;
    let created = is_new || facet(host, member).is_some_and(|facet| facet.created);
    let web_source = opened
        .source_url
        .as_deref()
        .and_then(|source| Url::parse(source).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https" | "gemini"));
    let source = match web_source {
        Some(url) => {
            let id = host.create_address(url.as_str(), "")?;
            host.graph().get_node_key_by_id(id)
        },
        None => None,
    };
    let key = host
        .graph()
        .get_node_key_by_id(member)
        .ok_or_else(|| invalid("the clip's object is missing"))?;
    let title = opened.title.clone().filter(|_| created);
    let body = opened.markdown.clone();
    host.mutate_product_graph(|graph| {
        if let Some(title) = title {
            apply_graph_delta(graph, GraphDelta::SetNodeTitle { key, title });
        }
        apply_graph_delta(
            graph,
            GraphDelta::SetNodeMimeHint {
                key,
                mime_hint: Some("text/markdown".into()),
            },
        );
        apply_graph_delta(
            graph,
            GraphDelta::SetNodeBody {
                key,
                body: Some(body),
            },
        );
        if let Some(to) = source {
            apply_graph_delta(
                graph,
                GraphDelta::AssertRelation {
                    from: key,
                    to,
                    relation: RelationClaim::of(core_ids::REL_HYPERLINK),
                    asserter_iri: asserter.to_owned(),
                },
            );
        }
    })?;
    host.set_facet(
        key,
        CLIP_FACET,
        serde_json::json!(ClipFacet { origin, created }),
    )?;
    Ok(member)
}

pub async fn forget_clip<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    text: &str,
    remove_object: bool,
    persona: &str,
    saved_at_secs: u64,
) -> Result<bool, CaptureError> {
    let link = ClipLink::parse(text).ok_or_else(|| invalid("that is not a clip address"))?;
    let key = record_key(&link)?;
    let Some(held) = store.get(&key).await.map_err(store_error)? else {
        return Ok(false);
    };
    let address = link.address.to_string();
    let (candidate, ()) = host.edit_candidate(|host| {
        host.through("browser.signed-clip".into(), |host| {
            let Some((node, id)) = host
                .graph()
                .get_node_by_url(&address)
                .map(|(key, node)| (key, node.id))
            else {
                return Ok(());
            };
            let remove = remove_object
                && facet(host, id).is_some_and(|facet| facet.created)
                && created_here_only(host, id, CLIP_FACET, &asserter(persona))?;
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
                        facet: CLIP_FACET.to_string(),
                    },
                );
            })?;
            Ok::<_, CaptureError>(())
        })
    })?;
    let batch = CaptureBatch::new(store);
    batch.delete(&key).await.map_err(store_error)?;
    let clips = format!("{}clip/", publisher_prefix(&link)?);
    let others = batch
        .scan(&clips, &format!("{clips}~"))
        .await
        .map_err(store_error)?;
    if others.is_empty() {
        let evidence = evidence_key(&link)?;
        batch.get(&evidence).await.map_err(store_error)?;
        batch.delete(&evidence).await.map_err(store_error)?;
    }
    host.commit_candidate(
        candidate,
        saved_at_secs,
        batch.into_extra((key, Some(held))),
    )
    .await?;
    Ok(true)
}

#[cfg(test)]
mod tests;
