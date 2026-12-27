//! Exact private references belong to the graph, not to its regenerable
//! page node. The detached facet survives removing the source from the Map.
//! Changes are explicit graph edits. Unfolding and selecting never call edit.
use super::*;
use chirograph::document::Bound;
use kernel::graph::{Graph, NodeFacetStore};
use periplus::{AcceptAll, FacetId};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Association {
    id: Uuid,
    pub subject: Target,
    #[serde(default)]
    pub origin: Option<Bound>,
    #[serde(default)]
    pub destination: Option<Bound>,
    pub kind: String,
    pub value: String,
    pub object: Option<Target>,
    author: String,
}
const FACET: &str = "turnstone.document.associations.v1";

const SUBJECT: Uuid = Uuid::from_u128(0x0447e88f_91f7_45e0_aeef_093d8b178fbb);

#[derive(Serialize, Deserialize)]
struct Entry {
    member: Uuid,
    address: String,
    claim: Association,
}
fn all(graph: &Graph) -> Result<Vec<Entry>, String> {
    graph
        .facets()
        .get(&SUBJECT, &FacetId::new(FACET))
        .map(|v| serde_json::from_value(v.clone()).map_err(|e| e.to_string()))
        .unwrap_or_else(|| Ok(vec![]))
}
pub fn list(graph: &Graph, member: Uuid) -> Result<Vec<Association>, String> {
    let address = graph.get_node_by_id(member).map(|(_, n)| n.url());
    Ok(all(graph)?
        .into_iter()
        .filter(|e| e.member == member || address.is_some_and(|url| url == e.address.as_str()))
        .map(|e| e.claim)
        .collect())
}

fn reference(mut t: Target) -> Target {
    // Offsets, units, inclusion and exact edition are sufficient for a
    // reference. Never persist a selected quotation as a side effect of Tag.
    for s in &mut t.selectors {
        if let Selector::Text {
            quote,
            prefix,
            suffix,
            ..
        } = s
        {
            quote.clear();
            prefix.clear();
            suffix.clear();
        }
    }
    t
}
pub fn edit(graph: &Graph, view: &View, member: Uuid, job: Job) -> Result<NodeFacetStore, String> {
    let address = graph
        .get_node_by_id(member)
        .ok_or("Missing source")?
        .1
        .url()
        .to_owned();
    let mut ledger = all(graph)?;
    let author = graph.write_author().asserter_iri().to_string();
    if let Job::Undo(id) = job {
        if id != member {
            return Err("Wrong source".into());
        }
        let pos = ledger
            .iter()
            .rposition(|e| (e.member == member || e.address == address) && e.claim.author == author)
            .ok_or("No association of yours to undo")?;
        ledger.remove(pos);
    } else {
        let (subject, kind, value, object) = match job {
            Job::Tag(t, v) => (t, "tag", v, None),
            Job::Note(t, v) => (t, "annotation", v, None),
            Job::Link(t, d) => (t, "link", String::new(), Some(d)),
            _ => return Err("Not an association".into()),
        };
        if view.source(&subject) != Some(member) {
            return Err("Stale association".into());
        }
        let subject = reference(subject);
        let object = object.map(reference);
        let claim = Association {
            id: Uuid::new_v4(),
            origin: Some(view.bind(&subject)?),
            destination: object.as_ref().map(|t| view.bind(t)).transpose()?,
            subject,
            kind: kind.into(),
            value,
            object,
            author,
        };
        ledger.push(Entry {
            member,
            address,
            claim,
        });
    }
    let mut facets = graph.facets().clone();
    facets
        .set(
            SUBJECT,
            FacetId::new(FACET),
            serde_json::to_value(ledger).map_err(|e| e.to_string())?,
            &AcceptAll,
        )
        .map_err(|e| format!("{e:?}"))?;
    Ok(facets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::document::{Edition, Part};
    use kernel::graph::apply;
    #[test]
    fn remove_and_reopen_preserves_the_reference_not_the_passage() {
        let mut graph = Graph::new();
        let member = Uuid::new_v4();
        let url = "https://example.invalid/source";
        let key = apply::add_node(&mut graph, Some(member), url.into(), Default::default());
        let mut reading = Reading::new(Edition::new("a", url, "1", "text"));
        let mut part = Part::new("p", "passage", "p");
        part.text = Some("private-text".into());
        reading.push(None, part);
        let mut target = Target::part(&reading.edition, "p");
        target.selectors.push(Selector::Text {
            unit: "utf8".into(),
            start: 0,
            end: 12,
            quote: "private-text".into(),
            prefix: "neighbor".into(),
            suffix: "neighbor".into(),
        });
        let mut views = Views::default();
        let view = views.get(PaneId(0));
        view.install(member, reading).unwrap();
        let facets = edit(
            &graph,
            view,
            member,
            Job::Tag(target.clone(), "chosen".into()),
        )
        .unwrap();
        graph.install_facets(facets).unwrap();
        apply::apply_graph_delta(&mut graph, apply::GraphDelta::RemoveNode { key });
        assert!(graph.get_node_by_id(member).is_none());
        let claims = list(&graph, member).unwrap();
        assert_eq!(claims[0].subject, reference(target));
        let bytes = serde_json::to_string(&claims).unwrap();
        assert!(!bytes.contains("private-text") && !bytes.contains("neighbor"));
        let replacement = Uuid::new_v4();
        apply::add_node(
            &mut graph,
            Some(replacement),
            url.into(),
            Default::default(),
        );
        assert_eq!(list(&graph, replacement).unwrap()[0].value, "chosen");
        let facets = edit(&graph, view, replacement, Job::Undo(replacement)).unwrap();
        graph.install_facets(facets).unwrap();
        assert!(list(&graph, member).unwrap().is_empty());
    }
}
