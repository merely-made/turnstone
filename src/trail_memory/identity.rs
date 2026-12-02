// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::{KeptDocumentRead, SourceCustody};
use crate::{
    identity_inspection::{
        ALSO_KNOWN_AS_IRI, IdentityDocumentEvidence, Inputs, Pair, SourceRequest, document_key,
    },
    research_storage::StorageLimits,
};
use mere::acquire::page_claims::KeptPageClaims;
use muniment::Backend as _;
use oxrdf::{GraphName, NamedNode, NamedOrBlankNode, Term};
use std::path::Path;
use uuid::Uuid;

pub(super) fn read_inputs(
    request: SourceRequest,
    directory: &Path,
    generation: Uuid,
    custody: Option<&SourceCustody>,
    store: Option<&muniment::FjallStore>,
    limits: &Result<StorageLimits, String>,
) -> Result<Inputs, String> {
    let read = KeptDocumentRead {
        generation: request.generation,
        source: request.source.clone(),
        capture: request.capture.clone(),
        stored: request.stored.clone(),
        directory: request.directory.clone(),
    };
    let (document, custody, epoch) = read.read(directory, generation, custody, store, limits)?;
    let effective_url = document
        .effective_url
        .as_deref()
        .ok_or("The kept source has no effective address.")?;
    let address = url::Url::parse(effective_url).map_err(|error| error.to_string())?;
    let dom = genet_static_dom::StaticDocument::parse(&document.body);
    let base = crate::swatch_pane::document_base(&dom, &address);
    let extracted = crate::swatch_pane::process_html_json_ld(
        &dom,
        &base,
        &crate::swatch_pane::JsonLdScriptSelection::All,
        crate::swatch_pane::JsonLdProcessingStrictness::PreserveDiagnostics,
    )
    .expect("all-script selection accepts an empty document");
    if !custody.remains_current(epoch) {
        return Err("Profile custody changed during the identity source read.".into());
    }

    let source_graph = NamedNode::new(format!(
        "urn:mere:kept-source:{}",
        eidetic::Hash::of(request.stored.annotation_manifest.as_bytes()).to_hex(),
    ))
    .map_err(|error| error.to_string())?;
    let kept = KeptPageClaims::new(source_graph.clone(), &extracted.claims);
    let dataset = kept.dataset();
    let graph = GraphName::NamedNode(source_graph.clone());
    let predicate = NamedNode::new_unchecked(ALSO_KNOWN_AS_IRI);
    let mut pairs = dataset
        .quads_matching(
            mere::dataset::View::Live,
            None,
            Some(&predicate),
            None,
            Some(&graph),
        )
        .filter_map(|quad| {
            let Term::NamedNode(object) = &quad.object else {
                return None;
            };
            let NamedOrBlankNode::NamedNode(subject) = &quad.subject else {
                return None;
            };
            let (webid, did) = if object.as_str().starts_with("did:") {
                (subject.as_str(), object.as_str())
            } else {
                return None;
            };
            if !(webid.starts_with("https://") || webid.starts_with("http://")) {
                return None;
            }
            Some(Pair {
                did: did.to_owned(),
                webid: webid.to_owned(),
            })
        })
        .collect::<Vec<_>>();
    pairs.sort_by(|a, b| (&a.webid, &a.did).cmp(&(&b.webid, &b.did)));
    pairs.dedup();
    let quads = dataset.quads(mere::dataset::View::Live).collect();
    let mut cached_documents = std::collections::BTreeMap::new();
    if let Some(store) = store {
        let backend =
            sporran::WalletSealedBackend::with_sealer(store, custody.sealer.clone());
        for (kind, subject) in pairs.iter().flat_map(|pair| {
            [
                (
                    crate::identity_inspection::DocumentKind::DidController.key(),
                    pair.did.as_str(),
                ),
                (
                    crate::identity_inspection::DocumentKind::WebIdProfile.key(),
                    pair.webid.as_str(),
                ),
            ]
        }) {
            let Some(bytes) =
                pollster::block_on(backend.get(&document_key(&request.source, kind, subject)))
                    .map_err(|error| error.to_string())?
            else {
                continue;
            };
            if bytes.len() > crate::identity_inspection::MAX_CONTROLLER_BYTES {
                continue;
            }
            let Ok(evidence) = serde_json::from_slice::<IdentityDocumentEvidence>(&bytes) else {
                continue;
            };
            if cached_evidence_matches(&request, &evidence, kind, subject) {
                cached_documents.insert(format!("{kind}\0{subject}"), evidence);
            }
        }
    }
    Ok(Inputs {
        request,
        graph: graph.to_string(),
        pairs,
        quads,
        cached_documents,
    })
}

pub(super) fn handle_command(
    command: crate::trail_memory::TrailCommand,
    directory: &Path,
    generation: Uuid,
    custody: Option<&SourceCustody>,
    store: Option<&muniment::FjallStore>,
    limits: &Result<StorageLimits, String>,
    out: &armillary::Emitter<crate::action::Update>,
) {
    match command {
        crate::trail_memory::TrailCommand::InspectKeptIdentity(request) => {
            let result = read_inputs(
                request.clone(),
                directory,
                generation,
                custody,
                store,
                limits,
            );
            out.emit(crate::action::Update::KeptIdentityInputsLoaded { request, result });
        },
        crate::trail_memory::TrailCommand::StoreKeptIdentityDocument {
            request,
            evidence,
            reply,
        } => {
            let result = store_document(
                &request, &evidence, directory, generation, custody, store, limits,
            );
            let _ = reply.send(result);
        },
        _ => unreachable!("identity command handler received a different command"),
    }
}

pub(super) fn store_document(
    request: &SourceRequest,
    evidence: &IdentityDocumentEvidence,
    directory: &Path,
    generation: Uuid,
    custody: Option<&SourceCustody>,
    store: Option<&muniment::FjallStore>,
    limits: &Result<StorageLimits, String>,
) -> Result<(), String> {
    if !request.keep_documents {
        return Err("Identity document retention was not selected.".into());
    }
    if evidence.source_capture_hash != request.source.capture_hash
        || evidence.body.is_empty()
        || evidence.body.len() > crate::identity_inspection::MAX_CONTROLLER_BYTES
        || evidence.body_hash != blake3::hash(&evidence.body).to_hex().to_string()
    {
        return Err(
            "The identity document does not match this kept source or exceeds its byte limit."
                .into(),
        );
    }
    let bytes = serde_json::to_vec(evidence).map_err(|error| error.to_string())?;
    if bytes.len() > crate::identity_inspection::MAX_CONTROLLER_BYTES + 16 * 1024 {
        return Err("The identity document receipt exceeds its byte limit.".into());
    }
    let backend_store = store.ok_or("The kept source store is unavailable.")?;
    let binding = custody.ok_or("Unlock the profile to retain identity documents.")?;
    let epoch = binding
        .snapshot()
        .ok_or("Unlock the profile to retain identity documents.")?;
    let read = read_inputs(
        request.clone(),
        directory,
        generation,
        custody,
        store,
        limits,
    )?;
    if !read.pairs.iter().any(|pair| match evidence.kind {
        crate::identity_inspection::DocumentKind::DidController => pair.did == evidence.subject,
        crate::identity_inspection::DocumentKind::WebIdProfile => pair.webid == evidence.subject,
    }) {
        return Err("The identity document is no longer linked from this kept capture.".into());
    }
    let expected_url = match evidence.kind {
        crate::identity_inspection::DocumentKind::DidController => {
            mere::identity::did_web_document_url(&evidence.subject)
                .map_err(|error| error.to_string())?
        },
        crate::identity_inspection::DocumentKind::WebIdProfile => {
            crate::identity_inspection::webid_profile_url(&evidence.subject)?
        },
    };
    let requested = url::Url::parse(&evidence.requested_url).map_err(|error| error.to_string())?;
    let response = url::Url::parse(&evidence.response_url).map_err(|error| error.to_string())?;
    if requested != expected_url
        || requested.scheme() != "https"
        || response.scheme() != "https"
        || !requested.username().is_empty()
        || requested.password().is_some()
        || !response.username().is_empty()
        || response.password().is_some()
        || requested.origin() != response.origin()
    {
        return Err(
            "The identity response URL does not match its requested origin and subject.".into(),
        );
    }
    if !binding.remains_current(Some(epoch)) {
        return Err("Profile custody changed before the identity document was retained.".into());
    }
    let backend = sporran::WalletSealedBackend::with_sealer(backend_store, binding.sealer.clone());
    pollster::block_on(backend.put(
        &document_key(&request.source, evidence.kind.key(), &evidence.subject),
        &bytes,
    ))
    .map_err(|error| error.to_string())?;
    if !binding.remains_current(Some(epoch)) {
        return Err("Profile custody changed while the identity document was retained.".into());
    }
    Ok(())
}

fn cached_evidence_matches(
    request: &SourceRequest,
    evidence: &IdentityDocumentEvidence,
    kind: &str,
    subject: &str,
) -> bool {
    if evidence.source_capture_hash != request.source.capture_hash
        || evidence.kind.key() != kind
        || evidence.subject != subject
        || evidence.body.is_empty()
        || evidence.body.len() > crate::identity_inspection::MAX_DOCUMENT_BYTES
        || evidence.body_hash != blake3::hash(&evidence.body).to_hex().to_string()
    {
        return false;
    }
    let Ok(requested) = url::Url::parse(&evidence.requested_url) else {
        return false;
    };
    let Ok(mut response) = url::Url::parse(&evidence.response_url) else {
        return false;
    };
    let expected = match evidence.kind {
        crate::identity_inspection::DocumentKind::DidController => {
            mere::identity::did_web_document_url(subject).ok()
        },
        crate::identity_inspection::DocumentKind::WebIdProfile => {
            crate::identity_inspection::webid_profile_url(subject).ok()
        },
    };
    if evidence.kind == crate::identity_inspection::DocumentKind::WebIdProfile {
        response.set_fragment(None);
    }
    expected.is_some_and(|expected| {
        requested == expected
            && requested.scheme() == "https"
            && response.scheme() == "https"
            && requested.username().is_empty()
            && requested.password().is_none()
            && response.username().is_empty()
            && response.password().is_none()
            && response.origin() == requested.origin()
    })
}
