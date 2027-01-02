//! Keep the original explanation. Its details are a sequence, not a set.
use super::{Detail, DetailRow, Facts, Text};
use mere_shacl::Finding;
use serde::{Deserialize, Serialize};

// Postcard writes the fields inline, in the original Shacl variant's order.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Fields {
    component: Text,
    simple_path: bool,
    value: Option<Text>,
    shape: Option<Text>,
    constraint: Option<Text>,
}

pub(super) type Messages = Vec<(Option<String>, String)>;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Child {
    // 0 denotes the top-level finding. Children start at 1, in visit order.
    parent: usize,
    focus: Text,
    path: Option<String>,
    severity: String,
    message: Option<String>,
    result: Fields,
    messages: Messages,
}

// Flatten before storage so reading the page never recurses on its contents.
pub(super) fn visit(root: &Finding, mut accept: impl FnMut(usize, &Finding)) {
    if root.details().is_empty() {
        return;
    }
    let mut stack = vec![(0, root.details().iter())];
    let mut next = 0;
    while let Some((parent, children)) = stack.last_mut() {
        if let Some(child) = children.next() {
            accept(*parent, child);
            next += 1;
            if !child.details().is_empty() {
                stack.push((next, child.details().iter()));
            }
        } else {
            stack.pop();
        }
    }
}

impl Fields {
    fn capture(facts: &Facts, f: &Finding) -> Self {
        Self {
            component: facts.link(&f.constraint_component),
            simple_path: f.path.as_ref().and_then(|p| p.predicate()).is_some(),
            value: f.value.as_ref().map(|v| facts.link(v)),
            shape: f.source_shape.as_ref().map(|v| facts.link(v)),
            constraint: f.source_constraint.as_ref().map(|v| facts.link(v)),
        }
    }

    pub(super) fn append(
        &self,
        rows: &mut Vec<DetailRow>,
        facts: &Facts,
        path: bool,
    ) -> Result<(), String> {
        rows.push(DetailRow::new(
            "Constraint",
            facts.read(self.component.clone())?,
        ));
        for (key, text) in [
            ("Value", &self.value),
            ("Source shape", &self.shape),
            ("Source constraint", &self.constraint),
        ] {
            if let Some(text) = text {
                rows.push(DetailRow::new(key, facts.read(text.clone())?));
            }
        }
        if path {
            rows.push(DetailRow::new(
                "Path kind",
                if self.simple_path {
                    "Predicate"
                } else {
                    "Expression"
                },
            ));
        }
        Ok(())
    }
}

fn messages(f: &Finding) -> Messages {
    f.explanation
        .as_ref()
        .map(|extra| extra.messages.clone())
        .unwrap_or_default()
}

impl Detail {
    pub(super) fn capture_shacl(facts: &Facts, f: &Finding, inferred: bool) -> Self {
        let result = Fields::capture(facts, f);
        if f.explanation.is_none() {
            return Self::Shacl { result, inferred };
        }
        let mut details = Vec::new();
        visit(f, |parent, child| {
            details.push(Child {
                parent,
                focus: facts.link(&child.focus_node),
                path: child.path.as_ref().map(ToString::to_string),
                severity: child.severity.clone(),
                message: child.message.clone(),
                result: Fields::capture(facts, child),
                messages: messages(child),
            })
        });
        Self::Explained {
            result,
            inferred,
            messages: messages(f),
            details,
        }
    }
}

fn show_messages(rows: &mut Vec<DetailRow>, messages: &Messages) {
    for (language, text) in messages {
        let label = language
            .as_ref()
            .map_or_else(|| "Message".to_owned(), |l| format!("Message ({l})"));
        rows.push(DetailRow::new(label, text.clone()));
    }
}

pub(super) fn explain(
    rows: &mut Vec<DetailRow>,
    facts: &Facts,
    messages: &Messages,
    details: &[Child],
) -> Result<(), String> {
    show_messages(rows, messages);
    for (i, child) in details.iter().enumerate() {
        if child.parent > i {
            return Err("Invalid saved validation detail parent.".into());
        }
        let position = if child.parent == 0 {
            (i + 1).to_string()
        } else {
            format!("{} (under {})", i + 1, child.parent)
        };
        rows.push(DetailRow::new("Detail", position));
        rows.push(DetailRow::new(
            "Detail focus",
            facts.read(child.focus.clone())?,
        ));
        if let Some(path) = &child.path {
            rows.push(DetailRow::new("Detail path", path.clone()));
        }
        rows.push(DetailRow::new("Severity", child.severity.clone()));
        if child.messages.is_empty() {
            if let Some(message) = &child.message {
                rows.push(DetailRow::new("Message", message.clone()));
            }
        } else {
            show_messages(rows, &child.messages);
        }
        child.result.append(rows, facts, child.path.is_some())?;
    }
    Ok(())
}

#[test]
fn earlier_postcard_details_still_read_and_write_the_same_bytes() {
    // Shacl: fact 5, simple path, absent value/shape/constraint, inferred.
    // ShEx: fact 6, empty reasons, more.
    for bytes in [&[0u8, 0, 5, 1, 0, 0, 0, 1][..], &[1, 0, 6, 0, 1]] {
        let detail: Detail = postcard::from_bytes(bytes).unwrap();
        assert_eq!(postcard::to_allocvec(&detail).unwrap(), bytes);
    }
}

#[test]
fn saved_descendants_keep_their_parent_and_reject_forward_links() {
    let term = |iri| oxrdf::Term::from(oxrdf::NamedNode::new_unchecked(iri));
    let finding = |iri, details: Vec<Finding>| Finding {
        focus_node: term(iri),
        path: None,
        severity: "Violation".into(),
        message: None,
        constraint_component: term("urn:component"),
        value: None,
        source_shape: None,
        source_constraint: None,
        explanation: (!details.is_empty()).then(|| {
            std::sync::Arc::new(mere_shacl::Explanation {
                messages: vec![],
                details,
            })
        }),
    };
    let leaf = finding("urn:leaf", vec![]);
    let branch = finding("urn:branch", vec![leaf.clone()]);
    let root = finding("urn:root", vec![branch.clone(), leaf, branch]);
    let mut facts = Facts::default();
    facts.intern(term("urn:leaf").to_string());
    let bytes = postcard::to_allocvec(&Detail::capture_shacl(&facts, &root, false)).unwrap();
    let Detail::Explained {
        mut details,
        messages,
        ..
    } = postcard::from_bytes(&bytes).unwrap()
    else {
        panic!("no detail")
    };
    assert_eq!(
        details.iter().map(|d| d.parent).collect::<Vec<_>>(),
        [0, 1, 0, 0, 4]
    );
    assert_eq!(details[4].focus, Text::At(0));
    let mut rows = vec![];
    explain(&mut rows, &facts, &messages, &details).unwrap();
    assert!(
        rows.iter()
            .any(|row| row.key == "Detail" && row.value == "5 (under 4)")
    );
    details[0].parent = 1;
    assert!(explain(&mut vec![], &facts, &messages, &details).is_err());
}
