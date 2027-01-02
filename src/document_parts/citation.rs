//! An insertion is an editing operation, not a clip or a room action.
//! The editable body and the fixed, ordered quotation ledger are independent.
use super::*;
use kernel::graph::Graph;
use periplus::FacetId;
use serde::{Deserialize, Serialize};
pub mod pairing;
mod uri;

const NOTE: &str = "turnstone.personal.research-note.v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Citation {
    pub target: Target,
    pub text: String,
}
impl Citation {
    pub fn validate(&self) -> Result<(), String> {
        let t = &self.target;
        if self.text.trim().is_empty()
            || t.edition.resource.is_empty()
            || t.edition.revision.is_empty()
            || t.part.is_empty()
            || self.text.contains('\0') || t.selectors.iter().any(|s| {
            !s.valid()
                || !matches!(s,Selector::Text{quote,..} if quote.is_empty() || quote==&self.text)
        }) {
            return Err("An exact textual quotation is required".into());
        }
        Ok(())
    }
    // Keep the private-note document's byte offsets stable across review UI changes.
    fn ledger_entry(&self) -> String {
        format!(
            "{}\nEdition: {} · {} · {} · {}\nPart: {} · {}\n\n{}",
            self.target.edition.resource,
            self.target.edition.revision,
            self.target.edition.profile,
            self.target.edition.representation,
            self.target.edition.owner,
            self.target.part,
            if self.target.inclusion.is_empty() {
                "part".into()
            } else {
                self.target.inclusion.join("/")
            },
            self.text
        )
    }
    pub fn review(&self) -> String {
        format!(
            "{}\nEdition: {} · {} · {} · {}{}\nPart: {} · {}{}\n\n{}",
            self.target.edition.resource,
            self.target.edition.revision,
            self.target.edition.profile,
            self.target.edition.representation,
            self.target.edition.owner,
            self.target
                .edition
                .generation
                .map_or_else(String::new, |n| format!(" · observation {n}")),
            self.target.part,
            if self.target.inclusion.is_empty() {
                "part".into()
            } else {
                format!("This use: {}", self.target.inclusion.join(" → "))
            },
            self.target
                .selectors
                .iter()
                .map(|s| match s {
                    Selector::Text {
                        unit,
                        start,
                        end,
                        prefix,
                        suffix,
                        ..
                    } => {
                        let context = if prefix.is_empty() && suffix.is_empty() {
                            String::new()
                        } else {
                            format!(" · context: {prefix:?} … {suffix:?}")
                        };
                        format!("\nRange: {start}..{end} ({unit}){context}")
                    },
                    _ => String::new(),
                })
                .collect::<String>(),
            self.text
        )
    }
    pub fn into_document_clip(self) -> Result<inker::DocumentClip, String> {
        let canonical_uri = self.knot_uri()?;
        let t = self.target;
        // Knot positions count Unicode scalars in the retained artifact.
        // The source may use a different unit (e.g. UTF-16 in a DOM range).
        let selector = serde_json::json!({
            "type": "text-position", "start": 0, "end": self.text.chars().count(), "target": t
        });
        Ok(inker::DocumentClip {
            source_url: t.edition.resource.clone(),
            title: Some(format!("{} · {}", t.part, t.edition.revision)),
            selector: Some(selector.to_string()),
            links: vec![],
            artifacts: vec![inker::DocumentClipArtifact {
                role: inker::DocumentClipArtifactRole::ObservedRepresentation,
                canonical_uri,
                media_type: "text/plain;charset=utf-8".into(),
                bytes: self.text.as_bytes().to_vec(),
            }],
            text: self.text,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub id: Uuid,
    pub title: String,
    pub prose: String,
    pub citations: Vec<Citation>,
    // A journal candidate temporarily adopts its writer. Private notes belong
    // to the durable personal graph and persona, not that transient author.
    owner: (Uuid, String),
    revision: Uuid,
}
impl Note {
    pub fn new(owner: &(Uuid, String), title: &str) -> Result<Self, String> {
        if title.trim().is_empty() {
            return Err("Name the private note".into());
        }
        Ok(Self {
            id: Uuid::new_v4(),
            title: title.trim().into(),
            prose: String::new(),
            citations: vec![],
            owner: owner.clone(),
            revision: Uuid::nil(),
        })
    }
    pub fn address(&self) -> String {
        format!("turnstone:research-note/{}", self.id)
    }
    pub fn get(graph: &Graph, member: Uuid, owner: &(Uuid, String)) -> Option<Self> {
        let fields = graph.facets().get(&member, &FacetId::new(NOTE))?;
        let note: Self = serde_json::from_value(fields.clone()).ok()?;
        (note.id == member
            && graph.get_node_by_id(member)?.1.url() == note.address()
            && &note.owner == owner)
            .then_some(note)
    }
    pub fn body(&self) -> String {
        let mut body = format!("{}\n{}\n", self.title, self.prose);
        for (i, q) in self.citations.iter().enumerate() {
            body.push_str(&format!("\n[{}] {}\n", i + 1, q.ledger_entry()));
        }
        body
    }
    pub fn reading(&self) -> Result<Reading, String> {
        let address = self.address();
        let body = self.body();
        let mut r = document_readers::Source {
            address: &address,
            owner: "turnstone.personal-note",
            media_type: "text/plain",
            bytes: body.as_bytes(),
            body: &body,
        }
        .read()?;
        r.edition.revision = self.revision.to_string();
        let mut r = document_readers::with_document(r);
        if let Some(root) = r.parts.iter_mut().find(|p| r.roots.contains(&p.id)) {
            root.actions.insert("edit".into());
        }
        Ok(r)
    }
    /// Compare the displayed revision before replacing prose or appending.
    /// Citations are never rewritten on edit.
    pub fn change(
        &self,
        graph: &mut Graph,
        owner: &(Uuid, String),
        append: Option<Citation>,
        prose: Option<String>,
    ) -> Result<(), String> {
        let mut updated = if self.revision.is_nil() {
            if &self.owner != owner
                || graph.get_node_by_id(self.id).is_some()
                || !self.citations.is_empty()
                || append.is_none()
            {
                return Err("Note creation changed".into());
            }
            self.clone()
        } else {
            let latest =
                Self::get(graph, self.id, owner).ok_or("Reopen the original personal graph")?;
            if latest.revision != self.revision {
                return Err("Note changed · reopen before editing".into());
            }
            latest
        };
        if let Some(c) = append {
            c.validate()?;
            updated.citations.push(c);
        }
        if let Some(text) = prose {
            updated.prose = text;
        }
        updated.revision = Uuid::new_v4();
        // Both the node and its citation ledger must replay in the same
        // product edit. Replacing the facet store bypasses the journal.
        use kernel::graph::apply::{GraphDelta, GraphDeltaResult, add_node, apply_graph_delta};
        let value = serde_json::to_value(updated).map_err(|e| e.to_string())?;
        let key = match graph.get_node_key_by_id(self.id) {
            Some(key) => key,
            None => {
                let key = add_node(graph, Some(self.id), self.address(), Default::default());
                apply_graph_delta(
                    graph,
                    GraphDelta::SetNodeTitle {
                        key,
                        title: self.title.clone(),
                    },
                );
                key
            },
        };
        match apply_graph_delta(
            graph,
            GraphDelta::SetNodeFacet {
                key,
                facet: NOTE.into(),
                value,
            },
        ) {
            GraphDeltaResult::NodeMetadataUpdated(true) => Ok(()),
            _ => Err("Private note edit refused".into()),
        }
    }
}
#[test]
fn edited_prose_does_not_rewrite_a_citation_or_accept_a_stale_editor() {
    let mut g = Graph::new();
    let owner = (Uuid::new_v4(), "personal".into());
    let note = Note::new(&owner, "Findings").unwrap();
    let target = Target::part(
        &chirograph::document::Edition::new("local", "file:///a", "1", "sheet"),
        "cell",
    );
    let c = Citation {
        target,
        text: "quoted".into(),
    };
    note.change(&mut g, &owner, Some(c.clone()), Some("intro".into()))
        .unwrap();
    let before = Note::get(&g, note.id, &owner).unwrap();
    before
        .change(&mut g, &owner, None, Some("after".into()))
        .unwrap();
    let after = Note::get(&g, note.id, &owner).unwrap();
    assert_ne!(
        before.reading().unwrap().edition,
        after.reading().unwrap().edition
    );
    assert_eq!(after.citations, vec![c.clone()]);
    assert!(before.change(&mut g, &owner, Some(c), None).is_err());
    for stranger in [(owner.0, "guest".into()), (Uuid::new_v4(), owner.1.clone())] {
        assert!(Note::get(&g, note.id, &stranger).is_none());
        assert!(
            after
                .change(&mut g, &stranger, None, Some("bad".into()))
                .is_err()
        );
    }
    assert!(after.body().contains("after"));
}

// The browser owner receives exactly the same conversion of a fixed
// selection as the desktop endpoint. Keep the artifact separate from prose.
#[cfg(target_arch = "wasm32")]
#[path = "../knot_authoring/clip_knot_body.rs"]
mod markdown;

#[cfg(target_arch = "wasm32")]
impl Citation {
    pub fn notebook_append(&self) -> Result<(String, String), String> {
        let clip = self.clone().into_document_clip()?;
        let fragment = gather::clip::fragment_from_text(
            clip.source_url, clip.title, clip.text, clip.selector, clip.links,
        );
        let evidence = clip.artifacts.first().ok_or("Missing quotation evidence")?;
        Ok((markdown::clip_knot_body(&fragment), evidence.canonical_uri.clone()))
    }
}
