//! Keep a binding in the personal graph only. Neither the approved clip
//! payload nor a shared note carries this index, private member or author ID.
use super::*;
use graphshell_client::remote::parts::{Anchor, Key, Person, Relation, Room, Selection};
const ORIGINS: &str = "turnstone.document.private-approvals.v1";
#[cfg(test)] mod tests;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    graph: Uuid,
    owner: Person,
    actor: Person,
    key: Key,
    fingerprint: [u8; 32],
}
#[derive(Serialize, Deserialize)]
struct Saved {
    member: Uuid,
    address: String,
    origin: Origin,
}
fn saved(graph: &Graph) -> Result<Vec<Saved>, String> {
    graph
        .facets()
        .get(&SUBJECT, &FacetId::new(ORIGINS))
        .map(|v| serde_json::from_value(v.clone()).map_err(|e| e.to_string()))
        .unwrap_or(Ok(vec![]))
}
impl Origin {
    pub fn new(room: &Room, key: Key, data: &Selection) -> Result<Self, String> {
        let view = room.parts()?;
        if !view.can_retain(key) || !view.item(key)?.available {
            return Err("This selection is unavailable or retention was withdrawn".into());
        }
        data.validate()?;
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        Ok(Self {
            graph: room.graph,
            owner: view.owner,
            actor: view.actor,
            key,
            fingerprint: *blake3::hash(&bytes).as_bytes(),
        })
    }
    pub fn attach(self, graph: &Graph, member: Uuid) -> Result<NodeFacetStore, String> {
        let address = graph
            .get_node_by_id(member)
            .ok_or("Retained member missing")?
            .1
            .url()
            .to_string();
        let mut entries = saved(graph)?;
        entries.retain(|e| e.member != member || e.origin != self);
        entries.push(Saved {
            origin: self,
            member,
            address,
        });
        let mut facets = graph.facets().clone();
        facets
            .set(
                SUBJECT,
                FacetId::new(ORIGINS),
                serde_json::to_value(entries).map_err(|e| e.to_string())?,
                &AcceptAll,
            )
            .map_err(|e| format!("{e:?}"))?;
        Ok(facets)
    }
    pub fn drafts(
        &self,
        graph: &Graph,
        room: &Room,
        data: &Selection,
    ) -> Result<Vec<(Anchor, String)>, String> {
        if !room.parts.permissions.annotate || *self != Self::new(room, self.key, data)? {
            return Err(
                "The original invitation, identity and annotation grant are required".into(),
            );
        }
        let entries = saved(graph)?;
        let mut result = vec![];
        let author = graph.write_author().asserter_iri().to_string();
        for e in all(graph)? {
            if e.claim.kind != "annotation"
                || e.claim.author != author
                || !data.resolves(&e.claim.subject)
            {
                continue;
            }
            if !entries.iter().any(|binding| {
                &binding.origin == self
                    && binding.member == e.member
                    && binding.address == e.address
                    && graph
                        .get_node_by_id(e.member)
                        .is_some_and(|(_, node)| node.url() == e.address)
            }) {
                continue;
            }
            let anchor = Anchor {
                key: self.key,
                target: e.claim.subject,
            };
            if room.parts.associations.iter().any(|a| {
                a.actor == self.actor
                    && a.anchors.as_slice() == std::slice::from_ref(&anchor)
                    && matches!(&a.kind,Relation::Annotation(text) if *text==e.claim.value)
            }) {
                continue;
            }
            result.push((anchor, e.claim.value));
        }
        Ok(result)
    }
}
