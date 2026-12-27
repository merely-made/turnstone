use super::super::NodeSessions;
use super::*;
use crate::{action::Action, knot_authoring::KnotDocumentSession};

pub(super) fn selected_text(
    map: &cartography::document_map::DocumentMap,
    t: &Target,
) -> Result<String, String> {
    crate::document_parts::selected_text(map.reading(), t)
}

impl Shell {
    pub(super) fn reveal_from_reader(&mut self, pane: PaneId, member: Uuid) -> Result<(), String> {
        let text = self
            .content_sessions
            .session(&member)
            .and_then(|s| s.selected_text())
            .filter(|s| !s.trim().is_empty())
            .ok_or("Select a passage in Read")?;
        let map = self
            .app
            .graph_views
            .parts
            .get(pane)
            .maps
            .get(&member)
            .ok_or("Expand this document first")?;
        let mut found = map
            .reading()
            .parts
            .iter()
            .filter_map(|part| part.text.as_deref().map(|s| (part, s)))
            .flat_map(|(part, s)| {
                s.match_indices(text.as_str())
                    .map(move |(start, _)| (part, start))
            });
        let (part, start) = found.next().ok_or("Not in this reading · try Observed")?;
        if found.next().is_some() {
            return Err("Several matches · choose a part and use Range".into());
        }
        let mut t = Target::part(map.edition(), &part.id);
        t.selectors.push(Selector::Text {
            unit: "utf8".into(),
            start: start as u64,
            end: (start + text.len()) as u64,
            quote: text,
            prefix: String::new(),
            suffix: String::new(),
        });
        self.source_for(pane, &t)?;
        self.app.graph_views.parts.get(pane).reveal(member, &t)?;
        self.part_status(pane, "Read selection · reference only");
        Ok(())
    }
    pub(super) fn read_part(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        member: Uuid,
        t: Option<&Target>,
    ) -> Result<(), String> {
        let text = if let Some(t) = t {
            if self.source_for(pane, t)? != member {
                return Err("Source changed".into());
            }
            let map = &self.app.graph_views.parts.get(pane).maps[&member];
            selected_text(map, t).ok()
        } else {
            None
        };
        let effects = self.app.read_member_in_graph(graph, member);
        self.run_effects(effects);
        if let Some(text) = text
            && self
                .app
                .browser_command_target()
                .is_some_and(|(m, _)| m == member)
        {
            self.act(Action::OpenDocumentFind);
            self.act(Action::EditDocumentFind(cambium::TextInput::new(&text)));
        }
        Ok(())
    }
    pub(super) fn insert_document_part(&mut self, pane: PaneId, t: &Target) -> Result<(), String> {
        let member = self.copy_source_for(pane, t)?;
        let map = &self.app.graph_views.parts.get(pane).maps[&member];
        let text = selected_text(map, t)?;
        let handle = if let Some(note) = self.app.research_note()? {
            if self.app.note_choice(note.member).as_ref() != Some(&note) {
                return Err("Research note changed".into());
            }
            self.content_sessions
                .session(&note.member)
                .and_then(|session| session.as_any_ref().downcast_ref::<KnotDocumentSession>())
                .ok_or("Open the chosen research note before inserting")?
                .research_clip_handle()?
        } else {
            self.knot_clip
                .clone()
                .ok_or("Choose a research note first")?
        };
        let selector =
            serde_json::json!({"type":"text-position","start":0,"end":text.len(),"target":t});
        let source = t.edition.resource.clone();
        handle.insert(inker::DocumentClip {
            source_url: source.clone(),
            title: Some(format!("{} · {}", t.part, t.edition.revision)),
            selector: Some(selector.to_string()),
            links: vec![],
            artifacts: vec![inker::DocumentClipArtifact {
                role: inker::DocumentClipArtifactRole::ObservedRepresentation,
                canonical_uri: format!(
                    "urn:turnstone:selection:{}",
                    blake3::hash(&serde_json::to_vec(t).map_err(|e| e.to_string())?).to_hex()
                ),
                media_type: "text/plain;charset=utf-8".into(),
                bytes: text.as_bytes().to_vec(),
            }],
            text,
        })?;
        self.part_status(pane, format!("Sent selection to {}", handle.target()));
        Ok(())
    }
}

/// Use only a held response or the local source selected by the user. In
/// particular, SourceState::Wanted must never run the separate fetch path.
pub(super) fn supplied<T>(
    app: &crate::app::App,
    member: Uuid,
    address: &str,
    limit: usize,
    consume: impl FnOnce(document_readers::Source<'_>) -> Result<T, String>,
) -> Result<Option<T>, String> {
    use crate::reading_view::source::SourceState;
    let state = app.source_state(member, address);
    if let Some(data) = app.content.fetched(member, address).or(match state {
        SourceState::Held { document, .. } => Some(document),
        _ => None,
    }) {
        return consume(document_readers::Source {
            owner: "turnstone",
            address,
            media_type: data.content_type.as_deref().unwrap_or(""),
            bytes: &data.bytes,
            body: &data.body,
        })
        .map(Some);
    }
    if matches!(state, SourceState::Local) {
        return local(address, limit, consume).map(Some);
    }
    Ok(None)
}

fn local<T>(
    address: &str,
    limit: usize,
    consume: impl FnOnce(document_readers::Source<'_>) -> Result<T, String>,
) -> Result<T, String> {
    // A file URL naming a share is not a local source. Avoid opening UNC
    // paths even if the URL parser assigned them an empty authority.
    let url = url::Url::parse(address).map_err(|e| e.to_string())?;
    if url.scheme() == "file" {
        let path = url.to_file_path().map_err(|_| "Invalid file address")?;
        if url.has_host()
            || url.path().starts_with("//")
            || path.as_os_str().to_string_lossy().starts_with(r"\\")
        {
            return Err("Open the network resource in Read first".into());
        }
        if !path.is_file() {
            return Err("Local document unavailable".into());
        }
    }
    let bytes = crate::page_source::local(address, limit).ok_or("Not a local source")??;
    let source = bytes.source(address);
    if source.whole > limit || source.bytes.len() != source.whole {
        return Err("Document exceeds the page byte limit; cannot index a partial copy".into());
    }
    consume(document_readers::Source {
        owner: "turnstone",
        address,
        media_type: source.content_type.unwrap_or_default(),
        bytes: source.bytes,
        body: "",
    })
}

pub(super) fn media_bytes(
    app: &crate::app::App,
    member: Uuid,
    t: &Target,
    limit: usize,
) -> Result<Vec<u8>, String> {
    supplied(app, member, &t.edition.resource, limit, |source| {
        if source.read()?.edition != t.edition {
            return Err("Media changed. Refresh parts before clipping.".into());
        }
        Ok(source.bytes.to_vec())
    })?
    .ok_or_else(|| "Media unavailable".into())
}

#[cfg(test)]
#[test]
fn local_document_parts_track_the_complete_selected_file_without_network_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local table.csv");
    std::fs::write(&path, "A,B\n3,4").unwrap();
    let address = url::Url::from_file_path(&path).unwrap();
    let read = |addr: &str, limit| local(addr, limit, |s| s.read());
    let first = read(address.as_str(), 64).unwrap();
    assert!(
        first
            .parts
            .iter()
            .any(|p| p.kind == "table.cell" && p.text.as_deref() == Some("4"))
    );
    assert!(read(address.as_str(), 4).is_err());
    std::fs::write(path, "A,B\n3,5").unwrap();
    assert_ne!(first.edition, read(address.as_str(), 64).unwrap().edition);
    assert!(read("file://other.invalid/share/test.csv", 64).is_err());
    assert!(read("https://other.invalid/test.csv", 64).is_err());
    assert!(
        read("data:text/csv,1%2C2", 64)
            .unwrap()
            .parts
            .iter()
            .any(|p| p.kind == "table.cell")
    );
}
