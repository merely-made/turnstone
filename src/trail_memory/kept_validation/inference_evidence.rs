// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::{DetailRow, DetailSection, PinnedValidation, ValidationEvidence, schema};
use crate::swatch_pane::validation::SchemaBlock;
use mere::dataset::View;
use oxrdf::{Graph, GraphName, NamedOrBlankNode, Quad, Term, vocab::rdf};

const SH: &str = "http://www.w3.org/ns/shacl#";
const SH_PROPERTY: &str = "http://www.w3.org/ns/shacl#property";

#[derive(Default)]
pub(super) struct Sources {
    pub blocks: BTreeMap<u64, SchemaBlock>,
    pub files: BTreeSet<u64>,
    locations: BTreeMap<(String, Option<u64>), u64>,
}

impl Sources {
    pub fn new(blocks: &[fleece::EmbeddedJsonLdBlock], schemas: &[schema::Evidence]) -> Self {
        let mut result = Self::default();
        let mut next = blocks
            .iter()
            .map(|block| block.document_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        for schema in schemas {
            match schema {
                schema::Evidence::Kept {
                    source,
                    origin,
                    blocks,
                    claims,
                } => {
                    for block in blocks {
                        result.locations.insert(
                            (claims.source.to_string(), Some(block.document_order)),
                            next,
                        );
                        result.blocks.insert(
                            next,
                            SchemaBlock {
                                source: source.clone(),
                                origin: origin.clone(),
                                block: block.clone(),
                            },
                        );
                        next += 1;
                    }
                },
                schema::Evidence::File { graph, .. } => {
                    result.locations.insert((graph.to_string(), None), next);
                    result.files.insert(next);
                    next += 1;
                },
            }
        }
        result
    }
}

pub(super) fn attach(
    evidence: &mut Vec<ValidationEvidence<u64>>,
    projection: &PinnedValidation,
    finding: &mere_shacl::Finding,
    shapes: &Graph,
    schemas: &[schema::Evidence],
    sources: &Sources,
) {
    if !projection.finding_depends_on_inference(finding) {
        return;
    }
    let Some((dataset, key)) = projection.inference() else {
        return;
    };
    let Ok(view) = dataset.derived_view(&key) else {
        return;
    };
    let target = GraphName::NamedNode(projection.kept().source.clone());
    let asserted: HashSet<_> = dataset.quads(View::Live).collect();
    let mut inferred: Vec<_> = view
        .quads()
        .filter(|quad| {
            quad.graph_name == target && !asserted.contains(quad) && explains(quad, finding, shapes)
        })
        .collect();
    inferred.sort_by_cached_key(ToString::to_string);
    for quad in inferred {
        let mut supports = view.supports(&quad);
        supports.sort_by_cached_key(|support| {
            (
                support.method.to_string(),
                support
                    .premises
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>(),
            )
        });
        for support in supports {
            for premise in support.premises {
                let (title, ids) = if premise.graph_name == target {
                    let ids = block_ids(projection.kept(), &premise);
                    ("Supporting source".to_owned(), ids)
                } else {
                    let GraphName::NamedNode(graph) = &premise.graph_name else {
                        continue;
                    };
                    let Some(schema) = schemas.iter().find(|schema| match schema {
                        schema::Evidence::Kept { claims, .. } => &claims.source == graph,
                        schema::Evidence::File { graph: name, .. } => name == graph,
                    }) else {
                        continue;
                    };
                    match schema {
                        schema::Evidence::Kept { claims, .. } => {
                            let ids = block_ids(claims, &premise)
                                .into_iter()
                                .filter_map(|order| {
                                    sources
                                        .locations
                                        .get(&(graph.to_string(), Some(order)))
                                        .copied()
                                })
                                .collect();
                            ("Schema source block".to_owned(), ids)
                        },
                        schema::Evidence::File { name, digest, .. } => {
                            let ids = sources
                                .locations
                                .get(&(graph.to_string(), None))
                                .copied()
                                .into_iter()
                                .collect();
                            (format!("Retained RDF schema {name} · {digest}"), ids)
                        },
                    }
                };
                for id in ids {
                    let index = evidence
                        .iter()
                        .position(|item| item.id == id)
                        .unwrap_or_else(|| {
                            evidence.push(ValidationEvidence {
                                id,
                                detail: DetailSection::new(&title, Vec::new()),
                            });
                            evidence.len() - 1
                        });
                    let rows = &mut evidence[index].detail.rows;
                    for row in [
                        DetailRow::new("Inferred", quad.to_string()),
                        DetailRow::new("Rule", support.method.as_str()),
                        DetailRow::new("Premise", premise.to_string()),
                    ] {
                        if !rows
                            .iter()
                            .any(|existing| existing.key == row.key && existing.value == row.value)
                        {
                            rows.push(row);
                        }
                    }
                }
            }
        }
    }
}

fn block_ids(claims: &mere::acquire::page_claims::KeptPageClaims, premise: &Quad) -> Vec<u64> {
    claims
        .claims
        .blocks
        .iter()
        .filter(|block| {
            block.quads.iter().any(|quad| {
                quad.subject == premise.subject
                    && quad.predicate == premise.predicate
                    && quad.object == premise.object
            })
        })
        .map(|block| block.order)
        .collect()
}

fn explains(quad: &Quad, finding: &mere_shacl::Finding, shapes: &Graph) -> bool {
    let subject = Term::from(quad.subject.clone());
    let anchored = subject == finding.focus_node;
    if !anchored && quad.object != finding.focus_node {
        return false;
    }
    if anchored
        && finding.path.as_ref().and_then(|path| path.predicate()) == Some(&quad.predicate)
        && finding.value.as_ref() == Some(&quad.object)
    {
        return true;
    }
    let Some(shape) = finding
        .source_shape
        .clone()
        .and_then(|shape| NamedOrBlankNode::try_from(shape).ok())
    else {
        return false;
    };
    // SHACL results for a property reference the property shape; its parent
    // node shape may carry the selector that admitted the focus.
    let mut owners = HashSet::from([shape]);
    loop {
        let old = owners.len();
        let parents: Vec<_> = shapes
            .iter()
            .filter(|triple| triple.predicate.as_str() == SH_PROPERTY)
            .filter_map(|triple| {
                let child = NamedOrBlankNode::try_from(triple.object.into_owned()).ok()?;
                owners.contains(&child).then(|| triple.subject.into_owned())
            })
            .collect();
        owners.extend(parents);
        if owners.len() == old {
            break;
        }
    }
    let predicate = Term::from(quad.predicate.clone());
    shapes.iter().any(|triple| {
        if !owners.contains(&triple.subject.into_owned()) {
            return false;
        }
        let object = triple.object.into_owned();
        match triple.predicate.as_str().strip_prefix(SH) {
            Some("targetSubjectsOf") => anchored && object == predicate,
            Some("targetObjectsOf") => quad.object == finding.focus_node && object == predicate,
            Some("targetClass") => {
                anchored && quad.predicate.as_ref() == rdf::TYPE && quad.object == object
            },
            _ => false,
        }
    })
}
