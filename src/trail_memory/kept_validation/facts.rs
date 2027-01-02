//! Addresses are meaningful only within the authenticated pin and source list of a run.
mod shacl;
use super::original::Proof;
use crate::swatch_pane::validation::{FindingView, Projection};
use cambium::{DetailRow, DetailSection, ValidationEvidence, ValidationFinding};
use mere::acquire::page_claims::KeptPageClaims;
use oxrdf::NamedNode;
use serde::{Deserialize, Serialize};
use shacl::{Child, Fields, Messages};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Facts {
    positions: HashMap<String, usize>,
    values: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub(super) enum Text {
    At(usize),
    Own(String),
}

impl Facts {
    fn intern(&mut self, value: String) {
        if !self.positions.contains_key(&value) {
            self.positions.insert(value.clone(), self.values.len());
            self.values.push(value);
        }
    }
    pub(super) fn add(&mut self, source: &KeptPageClaims) {
        for block in &source.claims.blocks {
            for q in &block.quads {
                self.intern(q.subject.to_string());
                self.intern(q.predicate.to_string());
                self.intern(q.object.to_string());
                self.intern(q.to_string());
                let mut named = q.clone();
                named.graph_name = source.source.clone().into();
                self.intern(named.to_string());
            }
        }
    }

    pub(super) fn from_pin(
        pin: &pandect::PinnedView<kernel::graph::Graph>,
        names: &[String],
    ) -> Result<Self, String> {
        let mut facts = Self::default();
        for name in names {
            let node = NamedNode::new(name.clone()).map_err(|e| e.to_string())?;
            let source = pin
                .kept_page_claims(&node)
                .map_err(|e| e.to_string())?
                .ok_or("The pinned validation facts are unavailable.")?;
            facts.add(&source);
        }
        Ok(facts)
    }

    // Parsers allocate new labels for anonymous shapes on each explicit run.
    // The original labels belong to that run, not to every row on its pages.
    pub(super) fn bind_shapes(&mut self, projection: &Projection) -> Vec<String> {
        let first = self.values.len();
        if let Projection::Shacl(validation) = projection {
            for finding in &validation.report().findings {
                self.bind_labels(finding);
                shacl::visit(finding, |_, child| self.bind_labels(child));
            }
        }
        self.values[first..].to_vec()
    }

    fn bind_labels(&mut self, finding: &mere_shacl::Finding) {
        for term in [&finding.source_shape, &finding.source_constraint]
            .into_iter()
            .flatten()
        {
            if matches!(term, oxrdf::Term::BlankNode(_)) {
                self.intern(term.to_string());
            }
        }
    }

    pub(super) fn restore_labels(&mut self, labels: Vec<String>) -> Result<(), String> {
        for label in labels {
            if !label.starts_with("_:") || self.positions.contains_key(&label) {
                return Err("Invalid saved anonymous shape label.".into());
            }
            self.intern(label);
        }
        Ok(())
    }

    pub(super) fn digest(&self) -> String {
        let mut hash = blake3::Hasher::new();
        for s in &self.values {
            hash.update(&(s.len() as u64).to_le_bytes());
            hash.update(s.as_bytes());
        }
        hash.finalize().to_hex().to_string()
    }

    fn link(&self, value: impl ToString) -> Text {
        let s = value.to_string();
        match self.positions.get(&s) {
            Some(&pos) => Text::At(pos),
            None => Text::Own(s),
        }
    }

    fn read(&self, text: Text) -> Result<String, String> {
        match text {
            Text::At(at) => self
                .values
                .get(at)
                .cloned()
                .ok_or_else(|| "Invalid validation fact address.".into()),
            Text::Own(s) => Ok(s),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
enum Reason {
    Rule(Text, String),
    Count(Property, usize, usize, Option<usize>),
    Numbers(Vec<(Property, usize)>),
    Value(Property, Text, Vec<Reason>),
    Closed(Text),
    Shape(Text, Text),
    Not(Text, String),
    Or(Vec<Vec<Reason>>),
    External,
    Abstract,
    StartAction(Text),
    Other(String),
}

type Property = (Text, bool);
impl Facts {
    fn reasons(&self, reasons: &[mere_shex::Reason]) -> Vec<Reason> {
        use mere_shex::Reason as R;
        let prop = |p: &mere_shex::Property| (self.link(&p.predicate), p.inverse);
        reasons
            .iter()
            .map(|reason| match reason {
                R::Rule { node, rule } => Reason::Rule(self.link(node), rule.clone()),
                R::Count {
                    property,
                    found,
                    least,
                    most,
                } => Reason::Count(prop(property), *found, *least, *most),
                R::Numbers(counts) => {
                    Reason::Numbers(counts.iter().map(|(p, n)| (prop(p), *n)).collect())
                },
                R::Value {
                    property,
                    value,
                    reasons,
                } => Reason::Value(prop(property), self.link(value), self.reasons(reasons)),
                R::Closed(name) => Reason::Closed(self.link(name)),
                R::Shape { node, shape } => Reason::Shape(self.link(node), self.link(shape)),
                R::Not { node, shape } => Reason::Not(self.link(node), shape.clone()),
                R::Or(groups) => Reason::Or(groups.iter().map(|g| self.reasons(g)).collect()),
                R::External => Reason::External,
                R::Abstract => Reason::Abstract,
                R::StartAction(name) => Reason::StartAction(self.link(name)),
                R::Other(text) => Reason::Other(text.clone()),
            })
            .collect()
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
enum Detail {
    Shacl {
        result: Fields,
        inferred: bool,
    },
    ShEx {
        shape: Text,
        reasons: Vec<Reason>,
        more: bool,
    },
    // Keep both earlier postcard variant numbers and field order.
    Explained {
        result: Fields,
        inferred: bool,
        messages: Messages,
        details: Vec<Child>,
    },
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Explanation {
    inferred: Text,
    method: Text,
    premises: Vec<Text>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Source {
    id: u64,
    title: String,
    rows: Vec<(String, Text)>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Row {
    focus: Text,
    path: Option<String>,
    severity: String,
    message: Option<String>,
    detail: Detail,
    proofs: Vec<Explanation>,
    evidence: Vec<Source>,
}

impl Row {
    pub(super) fn capture(
        facts: &Facts,
        projection: &Projection,
        at: usize,
        item: &FindingView,
    ) -> Self {
        let detail = match projection {
            Projection::Shacl(v) => {
                let f = &v.report().findings[at];
                Detail::capture_shacl(facts, f, v.finding_depends_on_inference(f))
            },
            Projection::ShEx { report, .. } => {
                let f = &report.findings[at];
                Detail::ShEx {
                    shape: facts.link(&f.shape),
                    reasons: facts.reasons(&f.reasons),
                    more: f.more,
                }
            },
            Projection::Saved { .. } => unreachable!("only a completed check creates rows"),
        };
        let finding = &item.finding;
        Self {
            focus: facts.link(&finding.focus_node),
            path: finding.path.clone(),
            severity: finding.severity.clone(),
            message: finding.message.clone(),
            detail,
            proofs: item
                .proofs
                .iter()
                .map(|p| Explanation {
                    inferred: facts.link(&p.inferred),
                    method: facts.link(&p.method),
                    premises: p.premises.iter().map(|v| facts.link(v)).collect(),
                })
                .collect(),
            evidence: item
                .evidence
                .iter()
                .map(|e| Source {
                    id: e.id,
                    title: e.detail.title.clone(),
                    rows: e
                        .detail
                        .rows
                        .iter()
                        .map(|r| (r.key.clone(), facts.link(&r.value)))
                        .collect(),
                })
                .collect(),
        }
    }

    pub(super) fn fields(&self, facts: &Facts) -> Result<Vec<DetailRow>, String> {
        let fields = match &self.detail {
            Detail::Shacl { result, inferred }
            | Detail::Explained {
                result, inferred, ..
            } => {
                let mut rows = Vec::new();
                result.append(&mut rows, facts, self.path.is_some())?;
                rows.push(DetailRow::new(
                    "Depends on",
                    if *inferred {
                        "Inferred facts"
                    } else {
                        "Asserted facts"
                    },
                ));
                if let Detail::Explained {
                    messages, details, ..
                } = &self.detail
                {
                    shacl::explain(&mut rows, facts, messages, details)?;
                }
                return Ok(rows);
            },
            Detail::ShEx {
                shape,
                reasons,
                more,
            } => vec![
                ("Shape", Some(facts.read(shape.clone())?)),
                ("Reasons", Some(reasons.len().to_string())),
                (
                    "More reasons",
                    Some(if *more { "Omitted" } else { "None" }.to_owned()),
                ),
            ],
        };
        Ok(fields
            .into_iter()
            .filter_map(|(key, val)| val.map(|v| DetailRow::new(key, v)))
            .collect())
    }
    pub(super) fn expand(self, facts: &Facts) -> Result<FindingView, String> {
        let fields = self.fields(facts)?;
        let mut evidence = Vec::new();
        for source in self.evidence {
            let mut rows = Vec::new();
            for (key, value) in source.rows {
                rows.push(DetailRow::new(key, facts.read(value)?));
            }
            evidence.push(ValidationEvidence {
                id: source.id,
                detail: DetailSection::new(source.title, rows),
            });
        }
        let mut proofs = Vec::new();
        for p in self.proofs {
            proofs.push(Proof {
                inferred: facts.read(p.inferred)?,
                method: facts.read(p.method)?,
                premises: p
                    .premises
                    .into_iter()
                    .map(|p| facts.read(p))
                    .collect::<Result<_, _>>()?,
            });
        }
        Ok(FindingView {
            finding: ValidationFinding {
                focus_node: facts.read(self.focus)?,
                path: self.path,
                severity: self.severity,
                message: self.message,
            },
            evidence,
            proofs,
            fields,
        })
    }
}
