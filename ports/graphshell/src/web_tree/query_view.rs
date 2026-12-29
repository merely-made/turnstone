use super::*;
use cambium::{button, lens};
use graphshell::query_views::{QueryFreezeCorrelation, presented_links};
use mere::model::GraphStratum;
use mere_view::query::editor::{Completion, Effect, SaveResult, Scope};
use mere_view::query::{self as model, *};
use mere_view::query_editor::{FIELD_LABELS, QueryEditor};
use sceno::{LinkKey, LinkMarks, LinkStratum};
use uuid::Uuid;

mod display;
mod service;
pub(super) use display::render;

struct CatalogEntry {
    owner: Uuid,
    title: String,
    frozen: bool,
}
#[derive(Default)]
pub(super) struct Pane {
    editor: QueryEditor,
    remote: service::Remote,
    source: Option<(Scope, u64)>,
    catalog: Vec<CatalogEntry>,
    tags: Vec<(String, String)>,
    pending_freeze: Option<QueryFreezeCorrelation>,
    definition: Option<String>,
    inspection: Option<((Uuid, String), u64, String)>,
}
fn load(page: &mut TreePage, owner: Option<Uuid>) {
    let result: Result<((Uuid, String), QueryViewSpec), String> = (|| {
        let product = page.product.as_ref().ok_or("Saved graph unavailable")?;
        if product.selection_locked() {
            return Err("Wait for the current save".into());
        }
        let scope = product.retained_scope().ok_or("Source unavailable")?;
        let spec = match owner {
            Some(id) => model::read_spec(product.source_graph()?, id)?,
            None => QueryViewSpec::select(
                "Saved query",
                "SELECT ?member WHERE { ?member ?predicate ?object }",
            ),
        };
        Ok((scope, spec))
    })();
    match result {
        Ok((scope, spec)) => {
            page.query_views.remote = service::Remote::default();
            page.query_views.editor.open(scope.into(), owner, spec);
            page.query_views.definition = None;
        },
        Err(error) => page.query_views.editor.notice(error),
    }
}
fn source(page: &TreePage) -> Option<(Scope, u64)> {
    let product = page.product.as_ref()?;
    Some((
        product.retained_scope()?.into(),
        product.source_graph().ok()?.revision(),
    ))
}
pub(super) fn ready(page: &TreePage) -> bool {
    let pane = &page.query_views;
    let available = page.product.as_ref().is_some_and(|p| !p.selection_locked());
    pane.remote.ready()
        || pane.editor.has_effects()
        || pane.editor.available() != available
        || page
            .product
            .as_ref()
            .is_some_and(|p| p.query_completion_ready())
        || (source(page).is_some() && source(page) != pane.source)
        || (page.product.is_none() && pane.source.is_some())
        || (pane.remote.active() && source(page).is_none())
}
pub(super) fn poll(page: &mut TreePage) {
    let current = source(page);
    let pane = &mut page.query_views;
    pane.editor
        .set_available(page.product.as_ref().is_some_and(|p| !p.selection_locked()));
    // Losing access also cancels a running request during a pending save.
    if current.is_none() {
        pane.remote = service::Remote::default();
    }
    if (current.is_some() || page.product.is_none()) && current != pane.source {
        if current.as_ref().map(|(scope, _)| scope) != pane.source.as_ref().map(|(scope, _)| scope)
        {
            if pane
                .editor
                .lifecycle()
                .scope()
                .is_some_and(|scope| current.as_ref().map(|(current, _)| current) != Some(scope))
            {
                pane.editor.retire();
            }
            pane.definition = None;
            pane.pending_freeze = None;
        }
        pane.remote = service::Remote::default();
        pane.inspection = None;
        pane.catalog.clear();
        pane.tags.clear();
        if let Some(graph) = page.product.as_ref().and_then(|p| p.source_graph().ok()) {
            for resource in graph.resource_nodes() {
                if let Ok(frozen) = graph.open_frozen_selection(resource.id()) {
                    pane.catalog.push(CatalogEntry {
                        owner: resource.id(),
                        frozen: true,
                        title: format!(
                            "Frozen selection {} · {} members · source revision {}",
                            resource.id(),
                            frozen.selection.members().len(),
                            frozen.selection.revision()
                        ),
                    });
                }
                if let Ok(spec) = model::read_spec(graph, resource.id()) {
                    pane.catalog.push(CatalogEntry {
                        owner: resource.id(),
                        frozen: false,
                        title: spec.title,
                    });
                }
                if let Some(concept) = graph.resource_tag_concept(resource.id()) {
                    let term = serde_json::to_string(resource.canonical_iri())
                        .expect("IRI string serializes");
                    pane.tags.push((format!("Use tag: {} ({})", concept.label, concept.owner_iri),
                        format!("SELECT ?member WHERE {{ ?member <{}> ?tag . FILTER(STR(?tag) = {term}) }}", mere::model::resource::TAGGED_WITH_IRI)));
                }
            }
        }
        pane.source = current;
    }
    if let Some(graph) = page.product.as_ref().and_then(|p| p.source_graph().ok()) {
        pane.remote.poll(graph);
    }
    while let Some(effect) = pane.editor.take_effect() {
        let (id, scope, result, retry) = match effect {
            Effect::Save(request) => {
                let id = request.id;
                let scope = request.scope.clone();
                let result = page
                    .product
                    .as_mut()
                    .ok_or_else(|| "Saved graph unavailable".to_string())
                    .and_then(|p| p.save_query(request));
                (id, scope, result, false)
            },
            Effect::Retry { id, scope } => {
                let result = page
                    .product
                    .as_mut()
                    .ok_or_else(|| "Saved graph unavailable".to_string())
                    .and_then(|p| p.retry_query(id, &scope));
                (id, scope, result, true)
            },
        };
        if let Err(reason) = result {
            let result = if retry {
                SaveResult::Unconfirmed { reason }
            } else {
                SaveResult::Refused { reason }
            };
            pane.editor.complete(Completion { id, scope, result });
        }
    }
    let mut open = Vec::new();
    if let Some(product) = page.product.as_mut() {
        while let Some(completion) = product.take_query_completion() {
            match completion {
                product::QueryCompletion::Save(completion) => {
                    if let Some(access) = pane.editor.complete(completion) {
                        open.push(access);
                    }
                },
                product::QueryCompletion::Freeze {
                    correlation,
                    result,
                } => {
                    if pane.pending_freeze.as_ref() != Some(&correlation) {
                        continue;
                    }
                    match result {
                        Ok(()) => { pane.pending_freeze = None; pane.editor.notice("Query selection frozen and saved"); },
                        Err(reason) => pane.editor.notice(format!("Query freeze unconfirmed: {reason}. Retry the pending save in Graph tools.")),
                    }
                },
            }
        }
    }
    pane.editor
        .set_available(page.product.as_ref().is_some_and(|p| !p.selection_locked()));
    for access in open {
        super::forme::open_retained(page, access);
    }
}
pub(super) fn retry_pending(page: &mut TreePage) -> bool {
    if let Some(pending_freeze) = page.query_views.pending_freeze.clone() {
        let retry = page.product.as_mut().and_then(|product| {
            (product.pending_query_freeze().as_ref() == Some(&pending_freeze)).then(|| {
                let result = product.retry_owner_operation();
                (result, product.pending_query_freeze())
            })
        });
        if let Some((result, current)) = retry {
            match result {
                Ok(_) => {
                    page.query_views.pending_freeze = current;
                    page.query_views
                        .editor
                        .notice("Retrying frozen selection save…");
                },
                Err(error) => page.query_views.editor.notice(error),
            }
            return true;
        }
    }
    let Some(pending) = page.product.as_ref().and_then(|p| p.pending_query_id()) else {
        return false;
    };
    match *page.query_views.editor.lifecycle().state() {
        model::editor::SaveState::Saving(id) if id.same_operation(pending) => true,
        model::editor::SaveState::Unconfirmed(id) if id.same_operation(pending) => {
            page.query_views.editor.retry();
            true
        },
        _ => false,
    }
}

pub(super) fn focused_text(
    runner: &cambium_rootstock::Runner<TreePage, Logic, Child>,
) -> Option<cambium_rootstock::FocusedTextSlot<TreePage>> {
    if !runner.state().query_views.editor.editable() {
        return None;
    }
    let node = runner.focus()?;
    let dom = runner.dom();
    let dom = dom.borrow();
    let index = FIELD_LABELS
        .iter()
        .position(|label| focused_field_has_label(&dom, node, label))?;
    Some(cambium_rootstock::FocusedTextSlot {
        node,
        get: Box::new(move |page| page.query_views.editor.field(index)),
        get_mut: Box::new(move |page| page.query_views.editor.field_mut(index)),
    })
}
pub(super) fn section(page: &TreePage) -> Child {
    let pane = &page.query_views;
    let mut children: Vec<Child> = vec![
        Box::new(el("h3", "Saved query views")),
        Box::new(button("New query view", |page: &mut TreePage, _| {
            load(page, None)
        })),
    ];
    for entry in &pane.catalog {
        let owner = entry.owner;
        if entry.frozen {
            let lease = pane.source.as_ref().map(|(scope, _)| scope.pair());
            children.push(Box::new(el("p", entry.title.clone())));
            children.push(Box::new(button(format!("Inspect frozen selection {owner}"), move |page: &mut TreePage, _| {
                let result = page.product.as_ref().ok_or("Source unavailable".into()).and_then(|product| {
                    if product.retained_scope() != lease { return Err("Frozen selection belongs to another owner".into()); }
                    let graph = product.source_graph()?;
                    let frozen = graph.open_frozen_selection(owner)?;
                    serde_json::to_string_pretty(&json!({"owner": owner, "selection": frozen.selection, "coverage": frozen.coverage})).map(|text| (graph.revision(), text)).map_err(|e| e.to_string())
                });
                match result {
                    Ok((revision, text)) => { if let Some(scope) = lease.clone() { page.query_views.inspection = Some((scope, revision, text)); } },
                    Err(error) => page.query_views.editor.notice(error),
                }
            })));
        } else {
            children.push(Box::new(button(
                format!("Edit query: {}", entry.title),
                move |page: &mut TreePage, _| load(page, Some(owner)),
            )));
        }
    }
    if pane.editor.editable() {
        for (label, query) in &pane.tags {
            let query = query.clone();
            children.push(Box::new(button(
                label.clone(),
                move |page: &mut TreePage, _| page.query_views.editor.use_query(&query),
            )));
        }
        if let Some(owner) = pane.editor.lifecycle().owner() {
            let lease = pane.editor.lifecycle().scope().map(Scope::pair);
            children.push(Box::new(button(
                "Copyable saved query definition",
                move |page: &mut TreePage, _| {
                    let result = page
                        .product
                        .as_ref()
                        .ok_or("Source unavailable".into())
                        .and_then(|product| {
                            if product.selection_locked() || product.retained_scope() != lease {
                                return Err(
                                    "Query definition belongs to another owner or a pending save"
                                        .into(),
                                );
                            }
                            model::shared_spec(product.source_graph()?, owner)
                        });
                    match result {
                        Ok(text) => page.query_views.definition = Some(text),
                        Err(error) => page.query_views.editor.notice(error),
                    }
                },
            )));
        }
    }
    children.push(Box::new(lens(
        |editor: &mut QueryEditor| mere_view::query_editor::view(editor),
        |page: &mut TreePage| &mut page.query_views.editor,
    )));
    service::controls(page, &mut children);
    if let Some((_, _, text)) = pane.inspection.as_ref().filter(|(scope, revision, _)| {
        page.product.as_ref().is_some_and(|p| {
            p.retained_scope().as_ref() == Some(scope)
                && p.source_graph().is_ok_and(|g| g.revision() == *revision)
        })
    }) {
        children.push(Box::new(
            el("pre", text.clone())
                .attr("aria-label", "Query source record")
                .attr("style", "white-space:pre-wrap;user-select:text"),
        ));
    }
    if let Some(text) = &pane.definition {
        children.push(Box::new(
            el("pre", text.clone())
                .attr("aria-label", "Shared query definition")
                .attr("style", "white-space:pre-wrap;user-select:text"),
        ));
    }
    Box::new(
        el("section", children)
            .attr("class", "tree-query")
            .attr("aria-label", "Saved query views"),
    )
}

pub(super) fn appearance(
    page: &TreePage,
    access: Uuid,
) -> Option<(Result<QueryProjection, String>, Option<(Uuid, String)>)> {
    let product = page.product.as_ref()?;
    let graph = match product.source_graph() {
        Ok(graph) => graph,
        Err(error) => {
            let canvas = page.shared.canvas.borrow();
            let graph = canvas.graph();
            let key = graph.get_node_key_by_id(access)?;
            let owner = graph.shown_resource_id(key)?;
            return graph
                .resource_record(owner)?
                .facets
                .iter()
                .any(|f| f.facet == QUERY_VIEW_FACET)
                .then_some((Err(error), None));
        },
    };
    let key = graph.get_node_key_by_id(access)?;
    let owner = graph.shown_resource_id(key)?;
    if !graph
        .resource_record(owner)?
        .facets
        .iter()
        .any(|f| f.facet == QUERY_VIEW_FACET)
    {
        return None;
    }
    if let Ok(spec) = model::read_spec(graph, owner) {
        if spec.services().is_ok_and(|s| !s.is_empty()) {
            let shown = page.query_views.remote.projection(owner, graph, &spec);
            return Some((shown, product.retained_scope()));
        }
    }
    Some((model::project_view(graph, owner), product.retained_scope()))
}
pub(super) fn fields(page: &TreePage, snapshot: ProbeSnapshot) -> ProbeSnapshot {
    let pane = &page.query_views;
    let inspection = pane.inspection.as_ref().filter(|(scope, revision, _)| {
        page.product.as_ref().is_some_and(|p| {
            p.retained_scope().as_ref() == Some(scope)
                && p.source_graph().is_ok_and(|g| g.revision() == *revision)
        })
    });
    let inspected =
        inspection.and_then(|(_, _, text)| serde_json::from_str::<QueryRelation>(text).ok());
    let frozen: Vec<_> = page
        .product
        .as_ref()
        .and_then(|p| p.source_graph().ok())
        .map(|g| {
            g.resource_nodes()
                .filter(|r| g.open_frozen_selection(r.id()).is_ok())
                .map(|r| r.id().to_string())
                .collect()
        })
        .unwrap_or_default();
    let projection = pane.editor.lifecycle().owner().and_then(|owner| {
        page.product
            .as_ref()
            .and_then(|p| p.source_graph().ok())
            .and_then(|g| {
                let spec = model::read_spec(g, owner).ok()?;
                if spec.services().ok()?.is_empty() {
                    model::project_view(g, owner).ok()
                } else {
                    pane.remote.projection(owner, g, &spec).ok()
                }
            })
    });
    snapshot
        .with_field(
            "query-projection",
            projection
                .as_ref()
                .and_then(|p| serde_json::to_string(p).ok())
                .unwrap_or_default(),
        )
        .with_field(
            "query-members",
            projection
                .as_ref()
                .map(|p| p.members.len().to_string())
                .unwrap_or_default(),
        )
        .with_field(
            "query-resource-nodes",
            projection
                .as_ref()
                .map(|p| {
                    p.nodes
                        .iter()
                        .filter(|n| n.identity.stratum == GraphStratum::Resource)
                        .count()
                        .to_string()
                })
                .unwrap_or_default(),
        )
        .with_field(
            "query-surface-nodes",
            projection
                .as_ref()
                .map(|p| {
                    p.nodes
                        .iter()
                        .filter(|n| n.identity.stratum == GraphStratum::Surface)
                        .count()
                        .to_string()
                })
                .unwrap_or_default(),
        )
        .with_field("query-frozen-count", frozen.len().to_string())
        .with_field(
            "query-frozen-ids",
            serde_json::to_string(&frozen).unwrap_or_default(),
        )
        .with_field(
            "query-view-owner",
            pane.editor
                .lifecycle()
                .owner()
                .map(|id| id.to_string())
                .unwrap_or_default(),
        )
        .with_field(
            "query-view-status",
            pane.editor.lifecycle().status().to_owned(),
        )
        .with_field(
            "query-inspection-kind",
            inspected
                .as_ref()
                .map(|r| r.kind.label())
                .unwrap_or_default(),
        )
        .with_field(
            "query-inspection-from",
            inspected
                .as_ref()
                .map(|r| format!("{:?}", r.from.stratum))
                .unwrap_or_default(),
        )
        .with_field(
            "query-inspection-source-from",
            inspected
                .as_ref()
                .map(|r| format!("{:?}", r.source_from.stratum))
                .unwrap_or_default(),
        )
        .with_field(
            "query-inspection-hop-cost",
            inspected
                .as_ref()
                .map(|r| r.hop_cost.to_string())
                .unwrap_or_default(),
        )
        .with_field(
            "query-inspection",
            pane.inspection
                .as_ref()
                .filter(|(scope, revision, _)| {
                    page.product.as_ref().is_some_and(|p| {
                        p.retained_scope().as_ref() == Some(scope)
                            && p.source_graph().is_ok_and(|g| g.revision() == *revision)
                    })
                })
                .map(|(_, _, text)| text.clone())
                .unwrap_or_default(),
        )
        .with_field(
            "query-view-pending",
            (!matches!(
                pane.editor.lifecycle().state(),
                model::editor::SaveState::Idle
            ) || pane.pending_freeze.is_some())
            .to_string(),
        )
        .with_field(
            "query-view-edge-stroke",
            pane.editor
                .lifecycle()
                .draft()
                .map_or(StrokeCue::Dashed, |draft| draft.styles.cross_stratum_edge)
                .css(),
        )
}
