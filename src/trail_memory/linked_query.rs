use super::{SourceCustody, inference_owner, sealed_capture};
use crate::{
    linked_queries::{self, Operation, Outcome, Request, Response, Stamp},
    research::Bridge,
    research_storage::{BudgetStore, StorageLimits},
    saved_sources::{Admission, Key},
};
use muniment::{Backend, DirectoryBackend, FjallStore};
use oxrdf::{NamedOrBlankNode, Term};
use std::{collections::BTreeMap, path::Path};
use turnstone_ontology::{AdmittedSource, RecordIndex, selected_profile};
use uuid::Uuid;

mod bind;
mod resident;
#[cfg(test)]
mod tests;

const CATALOG: &str = "linked-queries.json";
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Catalog {
    bindings: BTreeMap<String, Key>,
    views: BTreeMap<String, turnstone_ontology::SavedView>,
}

pub(super) fn run(
    request: Request,
    bridge: &Bridge,
    directory: &Path,
    generation: Uuid,
    custody: Option<&SourceCustody>,
    store: Option<&FjallStore>,
    limits: &Result<StorageLimits, String>,
) -> Response {
    let result = (|| {
        let custody = custody.ok_or("Unlock the profile to use linked queries.")?;
        let current = || {
            if Stamp::current(bridge).ok().as_ref() != Some(&request.stamp)
                || !custody.remains_current(Some(request.stamp.epoch))
            {
                return Err("The selected source scope changed.".to_string());
            }
            Ok(())
        };
        current()?;
        if generation != request.stamp.context.generation
            || inference_owner(directory)? != request.stamp.scope()
        {
            return Err("This query belongs to another session opening.".into());
        }
        let mut store = BudgetStore {
            store: store.ok_or("The retained source store is unavailable.")?,
            budget: limits.as_ref().map_err(Clone::clone)?.budget(),
        };
        let disk =
            DirectoryBackend::open(directory.join("linked-queries")).map_err(|e| e.to_string())?;
        let vault = sporran::WalletSealedBackend::with_sealer(disk, custody.sealer.clone());
        let result = execute(&request, custody, &mut store, &vault, bridge, current)?;
        current()?;
        Ok(result)
    })();
    Response {
        token: request.token,
        stamp: request.stamp,
        result,
    }
}

fn execute(
    request: &Request,
    custody: &SourceCustody,
    store: &mut dyn eidetic::Store,
    vault: &impl Backend,
    bridge: &Bridge,
    current: impl Fn() -> Result<(), String>,
) -> Result<Outcome, String> {
    let profile = selected_profile().map_err(str::to_owned)?;
    let scope = request.stamp.scope();
    if let Some(v) = &request.view {
        v.check_scope(&scope, profile)?;
    }
    let stored = pollster::block_on(vault.get(CATALOG)).map_err(|e| e.to_string())?;
    let catalog: Catalog = match &stored {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|e| e.to_string())?,
        None => Catalog::default(),
    };
    if matches!(request.operation, Operation::Catalog) {
        return Ok(Outcome {
            names: catalog.views.keys().cloned().collect(),
            ..Default::default()
        });
    }
    let view = match &request.operation {
        Operation::Named(name) => catalog
            .views
            .get(name)
            .ok_or("The named query is unavailable.")?
            .clone(),
        _ => request.view.clone().ok_or("Choose a saved query first.")?,
    };
    view.check_scope(&scope, profile)?;
    let admissions = &request.stamp.context.admissions;
    if let Operation::Create(keys)
    | Operation::ProposeBind(keys)
    | Operation::ApplyBind { keys, .. } = &request.operation
    {
        let revision = bind::revision(stored.as_deref());
        let proposed = bind::Bind {
            scope: &scope,
            profile,
            admissions,
            view: &view,
            keys,
        };
        let read = |admission: &Admission| index(admission, store, custody);
        let (mut outcome, next) = proposed.propose(&catalog, revision.clone(), read, &current)?;
        current()?;
        let apply = match &request.operation {
            Operation::ApplyBind { expected, .. } => {
                if *expected != revision {
                    outcome.message = "The saved queries changed after this preview, so nothing was applied. This is the new result.".into();
                }
                *expected == revision
            },
            Operation::Create(_) => {
                let new = !catalog.views.contains_key(&view.name);
                new && outcome
                    .proposal
                    .as_ref()
                    .is_some_and(|p| p.reach.is_empty())
            },
            _ => false,
        };
        if apply {
            let bytes = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
            pollster::block_on(vault.put(CATALOG, &bytes)).map_err(|e| e.to_string())?;
            outcome.proposal = None;
            outcome.active = Some(view.clone());
        }
        return Ok(outcome);
    }
    let mut sources = BTreeMap::new();
    let mut targets = BTreeMap::new();
    let mut issues = Vec::new();
    for id in &view.sources {
        current()?;
        let Some(admission) = admitted(admissions, &catalog.bindings, id) else {
            continue;
        };
        match index(admission, store, custody) {
            Ok((revision, index, target)) => {
                sources.insert(id.clone(), (revision, index));
                targets.insert(id.clone(), target);
            },
            Err(reason) => issues.push(format!("{id} · {reason}")),
        }
    }
    let rows = view.evaluate(&scope, profile, |id| {
        sources
            .get(id)
            .map(|(revision, index)| AdmittedSource { revision, index })
    })?;
    current()?;
    let mut outcome = Outcome {
        rows,
        issues,
        active: Some(view.clone()),
        ..Default::default()
    };
    if let Operation::Open { source, revision } = &request.operation {
        if !sources.get(source).is_some_and(|(id, _)| id == revision) {
            return Err("The linked source revision changed. Run the query again.".into());
        }
        outcome.open = Some(
            targets
                .get(source)
                .cloned()
                .ok_or("The linked source is unavailable.")?,
        );
    }
    if matches!(
        request.operation,
        Operation::Preview(_) | Operation::Share { .. }
    ) {
        if sources.len() != view.sources.len() {
            return Err("Each source must be available before sharing.".into());
        }
        resident::prepare(&mut outcome, request, &view, &sources, bridge)?;
    }
    Ok(outcome)
}

fn admitted<'a>(
    admissions: &'a [Admission],
    bindings: &BTreeMap<String, Key>,
    id: &str,
) -> Option<&'a Admission> {
    let key = bindings.get(id)?;
    admissions.iter().find(|a| {
        a.error.is_none()
            && a.key == *key
            && a.key.is_sealed()
            && linked_queries::source_id(a) == id
    })
}

fn index(
    admission: &Admission,
    store: &mut dyn eidetic::Store,
    custody: &SourceCustody,
) -> Result<(String, RecordIndex, crate::saved_sources::Target), String> {
    let (record, raw, bytes) =
        sealed_capture::verified_response(store, custody.sealer.as_ref(), admission)
            .map_err(|e| e.to_string())?;
    if eidetic::Hash::of(&bytes) != raw.0 {
        return Err("The retained response digest differs from its manifest.".into());
    }
    if bytes.len() > turnstone_ontology::MAX_DOCUMENT_BYTES {
        return Err("The kept response exceeds the linked-document size limit.".into());
    }
    let html =
        std::str::from_utf8(&bytes).map_err(|_| "This captured response is not UTF-8 HTML.")?;
    let evidence = record
        .extraction
        .capture
        .evidence
        .as_ref()
        .ok_or("Missing acquisition context.")?;
    let address = url::Url::parse(&evidence.final_source).map_err(|e| e.to_string())?;
    let claims = query_claims(html, &address)?;
    let statements = claims.blocks.iter().flat_map(|b| &b.quads).filter_map(|q| {
        if !q.graph_name.is_default_graph() {
            return None;
        }
        let (NamedOrBlankNode::NamedNode(s), Term::NamedNode(o)) = (&q.subject, &q.object) else {
            return None;
        };
        Some((s.as_str(), q.predicate.as_str(), o.as_str()))
    });
    let target = crate::saved_sources::Target {
        key: admission.key.clone(),
        text_hash: record.extraction.canonical_text_hash.to_string(),
        selector: None,
    };
    Ok((
        raw.to_string(),
        RecordIndex::new(selected_profile().map_err(str::to_owned)?, statements),
        target,
    ))
}

fn query_claims(
    html: &str,
    address: &url::Url,
) -> Result<mere::acquire::page_claims::PageClaims, String> {
    let dom = genet_static_dom::StaticDocument::parse(html);
    // Keep the annotation vocabulary previously available to JSON-LD queries.
    let claims = mere::acquire::markup::read(
        &graphshell_host::page_markup::PageTree(&dom),
        address.as_str(),
        &turnstone_ontology::linked_context(),
        &Default::default(),
    );
    if !claims.diagnostics.is_empty() {
        return Err("Some of the kept page's linked data could not be read.".into());
    }
    if claims.blocks.is_empty() {
        return Err("This kept HTML contains no linked data.".into());
    }
    Ok(claims)
}
