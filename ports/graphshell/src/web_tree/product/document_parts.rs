use super::*;
use crate::web_tree::document_parts::Pick;
use eidetic::clip_profile::{ClipAnchorV1, ClipSourceV1, PortableClipV1};
use gather::portable_clip::{CaptureContext, PartInput, retain_clip};
use graphshell::product::ProductHost;
mod notes;
mod sets;

const VIEW_SCHEMA: &str = "turnstone.document-arrangement/v1";

fn view_key(
    id: Uuid,
    map: &cartography::document_map::DocumentMap,
) -> Result<pandect::ViewKey, String> {
    use sha2::{Digest, Sha256};
    let wire = serde_json::to_vec(&(id, map.edition())).map_err(|e| e.to_string())?;
    let digest = Sha256::digest(wire);
    let name = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    pandect::ViewKey::new("turnstone-parts", name).map_err(|e| e.to_string())
}

impl SavedProduct {
    pub(in crate::web_tree) fn restore_parts(
        &self,
        id: Uuid,
        view: &mut turnstone::document_parts::View,
    ) -> Result<(), String> {
        let map = view.maps.get_mut(&id).ok_or("Missing document")?;
        let key = view_key(id, map)?;
        if let Some(app) = &self.app
            && let Some(state) = app.host.graph_session().view(&key)
            && let Some(saved) = state.decode(VIEW_SCHEMA)
        {
            map.arrangement = saved;
        }
        Ok(())
    }

    pub(in crate::web_tree) fn remember_parts(
        &mut self,
        id: Uuid,
        view: &turnstone::document_parts::View,
    ) -> Result<(), String> {
        self.view_only()?;
        if self.saving || self.pending_operation.is_some() {
            return Err("Arrangement changed locally · storage busy".into());
        }
        let map = view.maps.get(&id).ok_or("Missing document")?;
        let key = view_key(id, map)?;
        let mut state = map.arrangement.clone();
        state.filter.clear();
        let data = pandect::ViewState::encode(VIEW_SCHEMA, &state).map_err(|e| e.to_string())?;
        let app = self.app.as_mut().ok_or("No collection")?;
        let author =
            mere::model::author::Author::person(app.host.selected_persona().persona.clone())
                .via("turnstone-parts");
        app.host
            .graph_session_mut()
            .set_view_now(author, key, data)
            .map_err(|e| e.to_string())?;
        self.persist_operation_kind(false);
        Ok(())
    }

    pub(in crate::web_tree) fn record_parts(
        &mut self,
        member: Uuid,
        view: &mut turnstone::document_parts::View,
        job: turnstone::document_parts::Job,
    ) -> Result<(), String> {
        self.view_only()?;
        if self.saving || self.following() || self.pending_operation.is_some() {
            return Err("Finish the current change first".into());
        }
        let app = self.app.as_mut().ok_or("Collection unavailable")?;
        let facets =
            turnstone::document_parts::associations::edit(app.host.graph(), view, member, job)?;
        app.host
            .mutate_product_graph(|graph| facets.apply(graph))
            .map_err(|e| e.to_string())??;
        view.references.remove(&member);
        let records = turnstone::document_parts::associations::list(app.host.graph(), member)?;
        view.show_associations(member, &records);
        view.status = format!("{} associations · Reference only · saving", records.len());
        self.persist_operation();
        Ok(())
    }

    #[cfg(feature = "remote")]
    pub(in crate::web_tree) fn keep_contribution(
        &mut self,
        approved: graphshell_client::remote::parts::Selection,
        origin: turnstone::document_parts::associations::Origin,
    ) -> Result<Rc<RefCell<Option<Result<(), String>>>>, String> {
        self.view_only()?;
        if self.saving {
            return Err("Storage busy".into());
        }
        let limits = crate::web_tree::reading::clip_limits()?;
        let (clip, parts, context) =
            turnstone::document_parts::retention::material(approved, now_secs() * 1000)?;
        let mut app = self.app.take().ok_or("Collection unavailable")?;
        self.saving = true;
        self.save_state = "saving";
        let completed = self.completed.clone();
        let selected = self.clip_member.clone();
        let status = Rc::new(RefCell::new(None));
        let report = status.clone();
        self.spawn_storage_task(async move {
            let result = async {
                let id = retain_clip(
                    &mut app.host.store(),
                    None,
                    clip,
                    parts,
                    vec![],
                    &context,
                    limits,
                )
                .await
                .map_err(|e| e.to_string())?;
                let address = mere_document_lanes::retained_clip::address(id);
                let member = app
                    .host
                    .create_address(&address, "Retained contribution")
                    .map_err(|e| e.to_string())?;
                let fields = origin.attach(app.host.graph(), member)?;
                app.host
                    .mutate_product_graph(|graph| fields.apply(graph))
                    .map_err(|e| e.to_string())??;
                selected.set(Some(member));
                persist_intake(&mut app, member, now_secs()).await
            }
            .await;
            *report.borrow_mut() = Some(result.as_ref().map(|_| ()).map_err(Clone::clone));
            *completed.borrow_mut() = Some((app, CompletedEdit::Intake, result));
        });
        Ok(status)
    }

    pub(in crate::web_tree) fn keep_parts(
        &mut self,
        items: Vec<Pick>,
        original: Option<turnstone::document_parts::associations::ContributorIndex>,
    ) -> Result<Rc<Cell<bool>>, String> {
        self.view_only()?;
        if self.saving || items.is_empty() {
            return Err("No selection or storage busy".into());
        }
        let limits = crate::web_tree::reading::clip_limits()?;
        let expected = items.len();
        let mut groups: Vec<Vec<(usize, Pick)>> = vec![];
        for (i, item) in items.into_iter().enumerate() {
            if let Some(group) = groups
                .iter_mut()
                .find(|g| g[0].1.1.edition == item.1.edition)
            {
                group.push((i, item));
            } else {
                groups.push(vec![(i, item)])
            }
        }
        let mut app = self.app.take().ok_or("Collection unavailable")?;
        self.saving = true;
        self.save_state = "saving";
        let completed = self.completed.clone();
        let ready = Rc::new(Cell::new(false));
        let done = ready.clone();
        let selected = self.clip_member.clone();
        let set = Uuid::new_v4();
        self.spawn_storage_task(async move {
            let result = async {
                use crate::web_tree::document_parts::sets::{Attachment, resource_key};
                let mut index = sets::load(&app)?;
                for group in groups {
                    let source = group[0].1.0;
                    let edition = group[0].1.1.edition.clone();
                    let mut anchors = vec![];
                    let mut contents = vec![];
                    let mut sequence = vec![];
                    for (i, (_, target, bytes, mime)) in group {
                        sequence.push(i);
                        let name = format!("member-{}", contents.len());
                        anchors.push(ClipAnchorV1 {
                            source: edition.resource.clone(),
                            representation: Some(edition.representation.clone()),
                            units: "document-target/v1".into(),
                            selector: serde_json::to_value(&target).map_err(|e| e.to_string())?,
                            evidence: serde_json::json!({"member":name,"set":set,"selection":i}),
                        });
                        let timed = matches!(mime, "audio/wav" | "video/webm");
                        if timed {
                            let (duration, rate) =
                                turnstone::document_parts::media::segment_duration(
                                    &target, mime, &bytes,
                                )?;
                            anchors
                                .push(gather::portable_clip::segment_anchor(&name, duration, rate));
                        }
                        contents.push(PartInput {
                            name,
                            role: if timed {
                                "segment"
                            } else if mime == "image/png" {
                                "crop"
                            } else if target.selectors.is_empty() {
                                "element"
                            } else {
                                "highlight"
                            }
                            .into(),
                            media_type: mime.into(),
                            bytes,
                            dependencies: vec![],
                        });
                    }
                    let context = CaptureContext {
                        source: ClipSourceV1 {
                            owner: Some(app.host.selected_persona().persona.clone()),
                            entity: edition.resource.clone(),
                            revision: Some(edition.revision.clone()),
                        },
                        capture_id: format!("{set}:{}", sequence[0]),
                        provenance: eidetic::ProvenanceRecord::self_imported("document selection"),
                        trust: eidetic::TrustEnvelope::self_asserted(),
                        captured_at: eidetic::Timestamp(now_secs() * 1000),
                    };
                    let clip = PortableClipV1 {
                        version: 1,
                        clip_id: format!("document-clip:{}", context.capture_id),
                        capture_id: context.capture_id.clone(),
                        title: "Document selection".into(),
                        source: context.source.clone(),
                        source_evidence: serde_json::to_value(&edition)
                            .map_err(|e| e.to_string())?,
                        parts: vec![],
                        anchors,
                        tags: vec![],
                    };
                    let id = retain_clip(
                        &mut app.host.store(),
                        None,
                        clip,
                        contents,
                        vec![],
                        &context,
                        limits,
                    )
                    .await
                    .map_err(|e| {
                        let failed = sequence
                            .iter()
                            .map(|n| (n + 1).to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("Set incomplete · could not retain selection {failed}: {e}")
                    })?;
                    let key = resource_key(&edition.resource);
                    index.pending.push(Attachment {
                        request: set,
                        source,
                        resource: key,
                        clip: mere_document_lanes::retained_clip::address(id),
                        positions: sequence,
                        expected,
                        owner: resource_key(&app.host.selected_persona().persona),
                    });
                    sets::write(&mut app, &index)?;
                    // The recovery entry is durable before graph attachment.
                    // A failed link never requires another capture.
                    app.host.persist(now_secs()).await.map_err(|error| {
                        format!("Kept privately · attachment journal failed: {error}")
                    })?;
                }
                if let Some(original) = original {
                    let edit = original.save(app.host.graph())?;
                    app.host
                        .mutate_product_graph(|graph| edit.apply(graph))
                        .map_err(|e| e.to_string())??;
                }
                sets::attach_and_save(&mut app, &mut index, set, &selected).await
            }
            .await;
            done.set(result.is_ok());
            *completed.borrow_mut() = Some((app, CompletedEdit::Intake, result));
        });
        Ok(ready)
    }
}
