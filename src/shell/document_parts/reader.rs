use super::super::NodeSessions;
use super::*;
use crate::knot_authoring::KnotDocumentSession;

pub(super) fn selected_text(
    map: &cartography::document_map::DocumentMap,
    t: &Target,
) -> Result<String, String> {
    crate::document_parts::selected_text(map.reading(), t)
}

impl Shell {
    pub(super) fn reveal_from_reader(&mut self, pane: PaneId, member: Uuid) -> Result<(), String> {
        let session = self
            .content_sessions
            .session(&member)
            .ok_or("Open this document in Read first")?;
        let map = self
            .app
            .graph_views
            .parts
            .get(pane)
            .maps
            .get(&member)
            .ok_or("Expand this document first")?;
        #[cfg(not(feature = "authoring"))]
        let targets = document_readers::session_targets(map.reading(), session)?;
        #[cfg(feature = "authoring")]
        let targets = if let Some(note) = session.as_any_ref().downcast_ref::<KnotDocumentSession>()
        {
            note.part_selection(map.reading())?
        } else {
            document_readers::session_targets(map.reading(), session)?
        };
        // Revalidate the edition once, not by reparsing it for every span.
        self.source_for(pane, &targets[0])?;
        self.app
            .graph_views
            .parts
            .get(pane)
            .reveal_selection(member, &targets)?;
        self.request_redraw();
        Ok(())
    }
    pub(super) fn read_part(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        member: Uuid,
        t: Option<&Target>,
    ) -> Result<(), String> {
        let held = matches!(
            self.app.content.get(member),
            Some(crate::content::NodeContent::Live)
        ) && self.content_sessions.session(&member).is_some();
        if let Some(target) = t {
            if self.source_for(pane, target)? != member {
                return Err("Source changed".into());
            }
            let can_focus = held
                && self
                    .app
                    .graph_views
                    .parts
                    .get(pane)
                    .maps
                    .get(&member)
                    .is_some_and(|map| {
                        crate::document_parts::native_reveal_candidate(map.reading(), target)
                    });
            if !can_focus || self.focus_read_part(pane, member, target).is_err() {
                // Do not ask the ordinary reading pipeline to spawn an engine
                // for a missing page, or start a media player just to seek.
                let mut view = self.app.graph_views.parts.take(pane);
                let result = view.show_selection(member, target, || {
                    Ok((
                        self.part_media(member, target)?,
                        crate::retained_clip::limits()?.max_bytes,
                    ))
                });
                self.app.graph_views.parts.put(pane, view);
                self.request_redraw();
                return result;
            }
        } else if !held {
            return Err("Select a part to read it without opening the document".into());
        }
        let effects = self.app.read_member_in_graph(graph, member);
        self.run_effects(effects);
        Ok(())
    }
    fn focus_read_part(&mut self, pane: PaneId, member: Uuid, t: &Target) -> Result<(), String> {
        let map = self
            .app
            .graph_views
            .parts
            .get(pane)
            .maps
            .get(&member)
            .ok_or("No current reading")?;
        let text = selected_text(map, t).ok();
        let session = self
            .content_sessions
            .session_mut(&member)
            .ok_or("Open the reader")?;
        #[cfg(not(feature = "authoring"))]
        document_readers::reveal_in_session(session, map.reading(), t, text.as_deref())?;
        #[cfg(feature = "authoring")]
        if let Some(note) = session.as_any().downcast_mut::<KnotDocumentSession>() {
            note.edit_part(t)?;
        } else {
            document_readers::reveal_in_session(session, map.reading(), t, text.as_deref())?;
        }
        self.part_status(pane, format!("Shown in Read · {}", t.part));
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
        let quote = crate::document_parts::citation::Citation {
            target: t.clone(),
            text,
        };
        handle.insert(quote.into_document_clip()?)?;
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
