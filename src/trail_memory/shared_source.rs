use super::*;
use crate::panes::{GraphId, SessionId};
use crate::source_capture::{CaptureRequest, SourceIdentity};
use eidetic::capture::{self, sealed};
use eidetic::models::OpaqueBlob;
use eidetic::{ManifestId, PayloadSealer, Store};
use fetch::peer::PeerAssets;
use uuid::Uuid;

const VERSION: u32 = 1;

pub(crate) struct Request {
    pub session: SessionId,
    pub generation: Uuid,
    pub directory: PathBuf,
    pub ask: Ask,
}

pub(crate) enum Ask {
    Held(Vec<String>),
    Pack(CaptureRequest, StoredSourceDocument),
    Keep {
        annotation: String,
        packed: Vec<u8>,
        pages: Vec<(GraphId, Uuid)>,
    },
}

pub(crate) struct Reply {
    pub session: SessionId,
    pub generation: Uuid,
    pub answer: Answer,
}

pub(crate) type Arrival = (CaptureRequest, StoredSourceDocument);

pub(crate) enum Answer {
    Held(Vec<String>, Result<Vec<String>, String>),
    Packed(String, Result<Vec<u8>, String>),
    Kept(String, Result<Vec<Arrival>, String>),
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Heading {
    version: u32,
    url: String,
    keep: bool,
    source: SourceIdentity,
    edition: Option<Edition>,
    sizes: Vec<u64>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Edition {
    document_url: String,
    assets: Vec<String>,
}

pub(crate) struct Owner<'a> {
    pub directory: &'a Path,
    pub generation: Uuid,
    pub custody: Option<&'a SourceCustody>,
    pub sealed: Option<&'a FjallStore>,
    pub limits: &'a Result<crate::research_storage::StorageLimits, String>,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn record_id(annotation: &str) -> Result<ManifestId, String> {
    let id = annotation.strip_prefix(sealed::SEALED_TAG);
    sealed::parse_id(id.ok_or("this source is not a private one")?).map_err(text)
}

pub(crate) fn arrival_id(session: SessionId, node: Uuid, annotation: &str) -> Uuid {
    let mut named = blake3::Hasher::new();
    named.update(b"turnstone/arrived-source/v1");
    named.update(session.as_uuid().as_bytes());
    named.update(node.as_bytes());
    named.update(annotation.as_bytes());
    let mut id = [0; 16];
    id.copy_from_slice(&named.finalize().as_bytes()[..16]);
    uuid::Builder::from_random_bytes(id).into_uuid()
}

impl Request {
    fn unanswered(&self, reason: String) -> Answer {
        match &self.ask {
            Ask::Held(asked) => Answer::Held(asked.clone(), Err(reason)),
            Ask::Pack(_, stored) => Answer::Packed(stored.annotation_manifest.clone(), Err(reason)),
            Ask::Keep { annotation, .. } => Answer::Kept(annotation.clone(), Err(reason)),
        }
    }

    pub(super) fn run(self, owner: &Owner<'_>) -> Reply {
        let (session, generation) = (self.session, self.generation);
        let epoch = owner.custody.and_then(SourceCustody::snapshot);
        let current = || {
            owner
                .custody
                .is_some_and(|held| held.remains_current(epoch))
        };
        let folder = owner.directory.parent().and_then(Path::file_name);
        let here = generation == owner.generation
            && self.directory == owner.directory
            && folder.and_then(|name| name.to_str()) == Some(&session.as_uuid().to_string());
        let answer = match (owner.custody, owner.sealed, owner.limits) {
            _ if !here => self.unanswered("another session is open".into()),
            (Some(custody), Some(store), Ok(limits)) if current() => {
                let mut store = crate::research_storage::BudgetStore {
                    store,
                    budget: limits.budget(),
                };
                let refused = self.unanswered("the profile was locked meanwhile".into());
                let answer = self.answer(&mut store, custody.sealer.as_ref());
                if current() { answer } else { refused }
            },
            _ => self.unanswered("the profile is locked".into()),
        };
        Reply {
            session,
            generation,
            answer,
        }
    }

    fn answer(self, store: &mut dyn Store, sealer: &dyn PayloadSealer) -> Answer {
        match self.ask {
            Ask::Held(asked) => {
                let held = asked.iter().filter_map(|annotation| {
                    let held = holds(store, annotation).transpose()?;
                    Some(held.map(|()| annotation.clone()))
                });
                let held = held.collect();
                Answer::Held(asked, held)
            },
            Ask::Pack(request, stored) => {
                let packed = pack(store, sealer, &request, &stored);
                Answer::Packed(stored.annotation_manifest, packed)
            },
            Ask::Keep {
                annotation,
                packed,
                pages,
            } => {
                let kept = keep(store, sealer, self.session, &annotation, &packed, &pages);
                Answer::Kept(annotation, kept)
            },
        }
    }
}

fn holds(store: &mut dyn Store, annotation: &str) -> Result<Option<()>, String> {
    let held = pollster::block_on(eidetic::manifest::load_manifest(
        store,
        record_id(annotation)?,
    ));
    Ok(held.map_err(text)?.map(drop))
}

pub(super) fn pack(
    store: &mut dyn Store,
    sealer: &dyn PayloadSealer,
    request: &CaptureRequest,
    stored: &StoredSourceDocument,
) -> Result<Vec<u8>, String> {
    sealed_capture::verify(store, sealer, request, stored).map_err(text)?;
    let source = request.source.clone().ok_or("the source has no identity")?;
    let mut blob = |id: &str| {
        let id = sealed::parse_id(id).map_err(text)?;
        let blob = pollster::block_on(sealed::load::<OpaqueBlob>(store, sealer, id));
        blob.map(|blob| blob.0).map_err(text)
    };
    let (raw, body) = (blob(&source.hash)?, blob(&source.body_hash)?);
    let record = pollster::block_on(sealed::load::<gather::FleeceAnnotationRecord>(
        store,
        sealer,
        record_id(&stored.annotation_manifest)?,
    ))
    .map_err(text)?;
    let record = eidetic::TypedPayload::serialize_to_bytes(&record).map_err(text)?;
    let mut bodies = vec![record, raw.clone(), body];
    let edition = if request.keep && fetch::peer::is_address(&request.url) {
        let url = source.effective_url.as_deref().unwrap_or_default();
        let at = source.acquired_at_ms;
        let replay = peer_edition::read(store, sealer, &source.hash, url, at, raw).map_err(text)?;
        let mut assets = Vec::new();
        for (url, bytes) in &replay.assets.resources {
            assets.push(url.clone());
            bodies.push(bytes.clone());
        }
        let document_url = replay.assets.document_url.clone();
        Some(Edition {
            document_url,
            assets,
        })
    } else {
        None
    };
    let heading = Heading {
        version: VERSION,
        url: request.url.clone(),
        keep: request.keep,
        source,
        edition,
        sizes: bodies.iter().map(|body| body.len() as u64).collect(),
    };
    crate::packed::join(&heading, &bodies)
}

pub(super) fn keep(
    store: &mut dyn Store,
    sealer: &dyn PayloadSealer,
    session: SessionId,
    annotation: &str,
    packed: &[u8],
    pages: &[(GraphId, Uuid)],
) -> Result<Vec<Arrival>, String> {
    const DAMAGED: &str = "the source from another device is damaged";
    if holds(store, annotation)?.is_some() {
        return Ok(Vec::new());
    }
    let (heading, bodies) =
        crate::packed::split(packed, |heading: &Heading| &heading.sizes).ok_or(DAMAGED)?;
    if heading.version != VERSION {
        return Err("the source comes from a newer Turnstone".into());
    }
    let mut bodies = bodies.into_iter();
    let mut next = || bodies.next().ok_or(DAMAGED);
    let (record, raw, body) = (next()?, next()?, next()?);
    if eidetic::Hash::of(&record) != record_id(annotation)?.0 {
        return Err("the source from another device is not the one its page names".into());
    }
    let record: gather::FleeceAnnotationRecord =
        eidetic::TypedPayload::deserialize_from_bytes(&record).map_err(|_| DAMAGED)?;
    let document = capture::FetchedDocument {
        bytes: raw,
        body: String::from_utf8(body).map_err(|_| DAMAGED)?,
        effective_url: heading.source.effective_url.clone(),
        content_type: heading.source.content_type.clone(),
        acquired_at_ms: heading.source.acquired_at_ms,
    };
    let assets = match heading.edition {
        Some(edition) if edition.assets.len() == bodies.len() => Some(PeerAssets {
            document_url: edition.document_url,
            resources: edition.assets.into_iter().zip(bodies).collect(),
        }),
        None if bodies.len() == 0 => None,
        _ => return Err(DAMAGED.into()),
    };
    let mut arrived = Vec::new();
    for (graph, node) in pages {
        let request = CaptureRequest {
            id: arrival_id(session, *node, annotation),
            session,
            graph: *graph,
            node: *node,
            url: heading.url.clone(),
            source: Some(heading.source.clone()),
            keep: heading.keep,
        };
        if let Some(assets) = &assets {
            peer_edition::keep(store, sealer, &request, Some(assets)).map_err(text)?;
        }
        let stored = sealed_capture::accept(store, sealer, &request, &document, &record);
        let stored = stored.map_err(text)?;
        if stored.annotation_manifest != annotation {
            return Err(DAMAGED.into());
        }
        arrived.push((request, stored));
    }
    Ok(arrived)
}

#[cfg(test)]
#[path = "shared_source_tests.rs"]
mod tests;
