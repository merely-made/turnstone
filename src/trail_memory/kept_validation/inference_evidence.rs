use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::{
    DetailRow, DetailSection, PageClaims, PinnedValidation, ValidationEvidence, schema,
    source_blocks,
};
use crate::swatch_pane::validation::SchemaBlock;
use mere::dataset::View;
use oxrdf::{Graph, GraphName, NamedOrBlankNode, Quad, Term, vocab::rdf};

const SH: &str = "http://www.w3.org/ns/shacl#";
const SH_PROPERTY: &str = "http://www.w3.org/ns/shacl#property";

/// Numbers the parts of the schema sources that findings rest on. The numbers follow the places in
/// the page.
pub(super) struct Sources<'a> {
    schemas: &'a [schema::Evidence],
    first: u64,
    /// A schema and the place in it, which a file doesn't have.
    parts: Vec<(usize, Option<u64>)>,
}

impl<'a> Sources<'a> {
    pub fn new(page: &PageClaims, schemas: &'a [schema::Evidence]) -> Self {
        let last = page.blocks.iter().map(|block| block.order).max();
        Self {
            schemas,
            first: last.unwrap_or(0) + 1,
            parts: Vec::new(),
        }
    }

    fn id(&mut self, schema: usize, order: Option<u64>) -> u64 {
        let part = (schema, order);
        let known = self.parts.iter().position(|known| *known == part);
        self.first
            + known.unwrap_or_else(|| {
                self.parts.push(part);
                self.parts.len() - 1
            }) as u64
    }

    pub fn on_the_page(&self, mut ids: BTreeSet<u64>) -> BTreeSet<u64> {
        ids.split_off(&self.first);
        ids
    }

    /// The parts of kept pages, and the numbers of the files.
    pub fn finish(self) -> (BTreeMap<u64, SchemaBlock>, BTreeSet<u64>) {
        let (mut blocks, mut files) = (BTreeMap::new(), BTreeSet::new());
        for (id, (schema, order)) in (self.first..).zip(self.parts) {
            match (&self.schemas[schema], order) {
                (
                    schema::Evidence::Kept {
                        source,
                        origin,
                        page,
                        claims,
                    },
                    Some(order),
                ) => {
                    let found = source_blocks(page, &claims.claims, &BTreeSet::from([order]));
                    blocks.extend(found.into_iter().map(|block| {
                        let source = source.clone();
                        let origin = origin.clone();
                        (
                            id,
                            SchemaBlock {
                                source,
                                origin,
                                block,
                            },
                        )
                    }));
                },
                _ => {
                    files.insert(id);
                },
            }
        }
        (blocks, files)
    }
}

pub(super) fn attach(
    evidence: &mut Vec<ValidationEvidence<u64>>,
    projection: &PinnedValidation,
    finding: &mere_shacl::Finding,
    shapes: &Graph,
    sources: &mut Sources<'_>,
    proofs: &mut Vec<super::original::Proof>,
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
            proofs.push(super::original::Proof {
                inferred: quad.to_string(),
                method: support.method.to_string(),
                premises: support.premises.iter().map(ToString::to_string).collect(),
            });
            for premise in support.premises {
                let (title, ids) = if premise.graph_name == target {
                    let ids = block_ids(projection.kept(), &premise);
                    ("Supporting source".to_owned(), ids)
                } else {
                    let GraphName::NamedNode(graph) = &premise.graph_name else {
                        continue;
                    };
                    let schemas = sources.schemas;
                    let Some(index) = schemas.iter().position(|schema| match schema {
                        schema::Evidence::Kept { claims, .. } => &claims.source == graph,
                        schema::Evidence::File { graph: name, .. } => name == graph,
                    }) else {
                        continue;
                    };
                    match &schemas[index] {
                        schema::Evidence::Kept { claims, .. } => {
                            let ids = block_ids(claims, &premise)
                                .into_iter()
                                .map(|order| sources.id(index, Some(order)))
                                .collect();
                            ("Schema source block".to_owned(), ids)
                        },
                        schema::Evidence::File { name, digest, .. } => {
                            let ids = vec![sources.id(index, None)];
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
    let mut owners = HashSet::from([shape]);
    loop {
        let old = owners.len();
        let parents: Vec<_> = shapes
            .iter()
            .filter(|triple| triple.predicate.as_str() == SH_PROPERTY)
            .filter_map(|triple| {
                let child = NamedOrBlankNode::try_from(triple.object).ok()?;
                owners.contains(&child).then(|| triple.subject)
            })
            .collect();
        owners.extend(parents);
        if owners.len() == old {
            break;
        }
    }
    let predicate = Term::from(quad.predicate.clone());
    shapes.iter().any(|triple| {
        if !owners.contains(&triple.subject) {
            return false;
        }
        let object = triple.object;
        match triple.predicate.as_str().strip_prefix(SH) {
            Some("targetSubjectsOf") => anchored && object == predicate,
            Some("targetObjectsOf") => quad.object == finding.focus_node && object == predicate,
            Some("targetClass") => anchored && quad.predicate == rdf::TYPE && quad.object == object,
            _ => false,
        }
    })
}
