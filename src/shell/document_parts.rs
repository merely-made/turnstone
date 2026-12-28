#[cfg(feature = "authoring")]
use super::NodeSessions;
use super::{Shell, WinitKey, WinitNamedKey};
use crate::{
    document_parts::Job,
    panes::{GraphId, PaneId},
    retained_clip::{
        owner_worker::Pending,
        parts::{Capture, CaptureKind, Pull},
    },
};
use chirograph::document::{Reading, Selector, Target};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;
mod associations;
mod attachments;
mod custody;
mod pixels;
mod video;
use crate::document_parts::media::Crop;
#[cfg(test)]
pub(crate) use custody::combine as combine_part_selections;
mod reader;
#[cfg(feature="authoring")]
mod pairing;
mod references;
mod sets;

type Task = Box<dyn FnMut(&mut Shell) -> bool>;
#[derive(Default)]
pub(super) struct Work {
    pub(super) private_sources: HashMap<Uuid, (eidetic::ManifestId, Uuid, u64)>,
    tasks: Vec<Task>,
    #[cfg(feature="authoring")]
    pairing: Option<Arc<std::sync::atomic::AtomicBool>>,
    set_cursor: HashMap<PaneId, sets::Cursor>,
    reopened: HashMap<Uuid, sets::Reopened>,
    references: HashMap<(PaneId, Uuid), references::Review>,
    crops: HashMap<u64, (PaneId, Uuid, Crop)>,
    viewport: Option<pixels::Viewport>,
    attachments: Vec<attachments::Attachment>,
    cutting: bool,
}

impl Shell {
    pub(super) fn map_document_key(&mut self, pane: PaneId, key: &WinitKey) -> bool {
        use WinitNamedKey as K;
        let cmd = match key {
            WinitKey::Named(K::ArrowDown) => "Down",
            WinitKey::Named(K::ArrowUp) => "Up",
            WinitKey::Named(K::PageUp) => "PageUp",
            WinitKey::Named(K::PageDown) => "PageDown",
            WinitKey::Named(K::Enter) => "Enter",
            WinitKey::Named(K::Escape) => "Escape",
            WinitKey::Named(K::Backspace) => "Backspace",
            WinitKey::Named(K::F4) => "Parts",
            WinitKey::Character(text) => text.as_str(),
            _ => return false,
        };
        let focused = self.app.graph_pane_focused_member(pane);
        let handled = self.app.graph_views.parts.get(pane).key(focused, cmd);
        if handled {
            self.drain_documents()
        }
        handled
    }
    fn part_status(&mut self, pane: PaneId, text: impl Into<String>) {
        self.app.graph_views.parts.get(pane).status = text.into();
        self.request_redraw()
    }
    pub(super) fn drain_documents(&mut self) {
        let mut active = std::mem::take(&mut self.part_work.tasks);
        active.retain_mut(|poll| !poll(self));
        self.part_work.tasks.extend(active);
        self.guest_requests();
        #[cfg(feature = "authoring")]
        self.poll_knot_citation();
        self.poll_part_viewport();
        self.retire_unheld_clips();
        let mut parts = std::mem::take(&mut self.app.graph_views.parts);
        let jobs = parts.drain_current(|pane| {
            let graph = self.app.graph_for_pane(pane)?;
            Some(self.app.graph_runtimes.get(graph)?.canvas.graph())
        });
        self.app.graph_views.parts = parts;
        for (pane, job) in jobs {
            if let Err(e) = self.part_job(pane, job) {
                self.part_status(pane, e)
            }
        }
    }
    fn part_job(&mut self, pane: PaneId, job: Job) -> Result<(), String> {
        let graph = self.app.graph_for_pane(pane).ok_or("Map was closed")?;
        match job {
            Job::Expand(id, observed) => {
                if let Some(crate::retained_clip::ClipRequest::Read(clip)) =
                    crate::retained_clip::request(&self.member_address(graph, id)?)?
                {
                    return self.reopen_part_clip(pane, graph, id, clip, None);
                }
                let reading = self.document_reading(graph, id, observed)?;
                self.app.graph_views.parts.get(pane).install(id, reading)?;
                self.restore_part_arrangement(pane, graph, id)?;
                self.review_associations(pane, graph, id)?;
                self.request_redraw();
            },
            Job::Clip(targets, credit) => {
                let mut captures = vec![];
                let mut videos = vec![];
                for t in targets {
                    let member = self.copy_source_for(pane, &t)?;
                    let map = &self.app.graph_views.parts.get(pane).maps[&member];
                    let part = map.part(&t).ok_or("Part no longer available")?;
                    if t.selectors
                        .iter()
                        .any(|s| matches!(s, Selector::Time { .. }))
                    {
                        let source = self.part_media(member, &t)?;
                        let track = t
                            .selectors
                            .iter()
                            .find_map(|sel| match sel {
                                Selector::Time { track, .. } => {
                                    track.strip_prefix("track:")?.parse::<u32>().ok()
                                },
                                _ => None,
                            })
                            .ok_or("Unknown track")?;
                        if self.app.graph_views.parts.get(pane).maps[&member]
                            .part(&t).is_some_and(|p| p.actions.contains("video"))
                        {
                            videos.push((captures.len() + videos.len(), t, source, track));
                        } else if source.starts_with(b"RIFF") {
                            captures.push(Capture::wav(t, &source)?);
                        } else {
                            let extension = t
                                .edition
                                .resource
                                .split(['?', '#'])
                                .next()
                                .unwrap_or("")
                                .rsplit('.')
                                .next()
                                .unwrap_or("")
                                .to_string();
                            captures.push(Capture::audio(t, source, &extension, track)?);
                        }
                    } else if let Some(body) = &part.text {
                        if t.selectors.is_empty() {
                            captures.push(Capture {
                                target: t,
                                kind: CaptureKind::Element,
                                content: body.as_bytes().to_vec(),
                                media_type: "text/plain;charset=utf-8".into(),
                            });
                        } else {
                            captures.extend(Capture::highlight(t, body)?);
                        }
                    } else if part.kind == "raster" {
                        let data = self.part_media(member, &t)?;
                        let map = &self.app.graph_views.parts.get(pane).maps[&member];
                        captures.push(pixels::image(&Crop::private(t, None), &data, map.reading())?);
                    } else {
                        let selection = crate::document_parts::selected_text(map.reading(), &t)?;
                        captures.push(Capture {
                            target: t,
                            kind: CaptureKind::Element,
                            content: selection.into_bytes(),
                            media_type: "text/plain;charset=utf-8".into(),
                        });
                    }
                }
                if videos.is_empty() {
                    self.capture_parts(pane, graph, captures, credit, vec![])?;
                } else {
                    self.cut_videos(pane, graph, captures, videos, credit)?;
                }
            },
            Job::Crop(crop) => self.capture_crop(pane, graph, crop)?,
            Job::FromRead(id) => self.reveal_from_reader(pane, id)?,
            Job::Insert(t) => self.insert_document_part(pane, &t)?,
            #[cfg(feature="authoring")]
            Job::Pair(id) => self.pair_note(pane,graph,id)?,
            Job::Read(member, target) => self.read_part(pane, graph, member, target.as_ref())?,
            Job::OpenLink(t) => {
                let id = self.source_for(pane, &t)?;
                let map = &self.app.graph_views.parts.get(pane).maps[&id];
                let address = crate::document_parts::link_address(map.reading(), &t)?;
                self.act(crate::action::Action::OpenAddress(address));
            },
            Job::Copy(targets) => {
                let mut items = vec![];
                for t in targets {
                    let id = self.copy_source_for(pane, &t)?;
                    items.push(reader::selected_text(
                        &self.app.graph_views.parts.get(pane).maps[&id],
                        &t,
                    )?);
                }
                self.act(crate::action::Action::CopyText(items.join("\n")));
            },
            Job::Browse(id) => self.browse_references(pane, graph, id)?,
            Job::Visit(id) => self.visit_reference(pane, graph, id)?,
            Job::Members(id, advance) => self.navigate_part_clip(pane, graph, id, advance)?,
            Job::Ungroup(id) => self.ungroup_part_clips(pane, graph, id)?,
            Job::Group(mut sources) => {
                if let Some(runtime) = self.app.graph_runtimes.get(graph) {
                    for member in runtime.canvas.selected_members() {
                        if !sources.contains(&member) {
                            sources.push(member);
                        }
                    }
                }
                self.group_part_clips(pane, graph, sources)?
            },
            Job::ClipsHere(id) => self.return_to_source(pane, graph, id, true)?,
            Job::Return(id) => {
                let clip = self.focused_part_clip(pane, graph, id);
                self.return_to_source(pane, graph, clip, false)?;
            },
            Job::Remember(id) => self.remember_part_arrangement(pane, graph, id)?,
            job => self.apply_association(pane, graph, job)?,
        }
        Ok(())
    }
    fn member_address(&self, graph: GraphId, member: Uuid) -> Result<String, String> {
        self.app
            .graph_runtimes
            .get(graph)
            .and_then(|r| r.canvas.graph().get_node_by_id(member))
            .map(|(_, n)| n.url().to_owned())
            .ok_or_else(|| "Source was removed".into())
    }
    fn document_reading(
        &mut self,
        graph: GraphId,
        member: Uuid,
        observed: bool,
    ) -> Result<Reading, String> {
        if let Some(crate::retained_clip::ClipRequest::Read(id)) =
            crate::retained_clip::request(&self.member_address(graph, member)?)?
        {
            return self.reopened_reading(member, id);
        }
        self.read_document_representation(graph, member, observed)
            .map(document_readers::with_document)
    }
    fn read_document_representation(
        &mut self,
        graph: GraphId,
        member: Uuid,
        observed: bool,
    ) -> Result<Reading, String> {
        let address = self.member_address(graph, member)?;
        #[cfg(feature="authoring")]
        if let Some(note)=self.content_sessions.session(&member).and_then(|s|s.as_any_ref().downcast_ref::<crate::knot_authoring::KnotDocumentSession>()) {
            return note.part_reading(&address);
        }
        if observed && let Some(doc) = self.observed_parts(member, &address)? {
            return Ok(doc);
        }
        let supplied = if observed {
            None
        } else {
            reader::supplied(
                &self.app,
                member,
                &address,
                self.client_limits.fetch.max_page_bytes,
                |s| s.read(),
            )?
        };
        if observed || supplied.is_none() {
            if let Some(controller) = self
                .content_sessions
                .get(&member)
                .and_then(|c| c.document())
            {
                let session = controller.session().as_any_ref();
                let reader = session
                    .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
                    .map(|s| s.source_document())
                    .or_else(|| {
                        session
                            .downcast_ref::<mere_document_lanes::SmolwebDocumentSession>()
                            .map(|s| s.document().source_document())
                    });
                if let Some(doc) = reader {
                    return document_readers::native("turnstone", &doc);
                }
            }
            if observed {
                return Err("This reader has not provided an observed structure".into());
            }
        }
        if let Some(reading) = supplied {
            return Ok(reading);
        }
        let doc = self
            .app
            .node_view(member, &address)
            .ok_or("Source unavailable")?;
        let mut reading = document_readers::native("turnstone.graph", &doc)?;
        reading
            .limitations
            .push("Graph record only; source bytes unavailable".into());
        Ok(reading)
    }
    /// Reading authority is not permission to create a new exportable clip,
    /// clipboard payload or note from a retained invited selection.
    fn copy_source_for(&mut self, pane: PaneId, t: &Target) -> Result<Uuid, String> {
        let member = self.source_for(pane, t)?;
        if let Some(crate::retained_clip::ClipRequest::Read(id)) =
            crate::retained_clip::request(&t.edition.resource)?
        {
            let epoch = self
                .custody_binding
                .as_ref()
                .and_then(|b| b.bound.epoch())
                .ok_or("Open the retained clip first")?;
            if self.part_work.private_sources.get(&member)
                != Some(&(id, self.app.source_capture_generation, epoch))
            {
                return Err(
                    "Open a private clip first. For an invited selection request Export in Co-op."
                        .into(),
                );
            }
        }
        Ok(member)
    }

    fn source_for(&mut self, pane: PaneId, t: &Target) -> Result<Uuid, String> {
        let t = &sets::return_target(t.clone());
        let member = self
            .app
            .graph_views
            .parts
            .get(pane)
            .source(t)
            .ok_or("Stale part target")?;
        let graph = self.app.graph_for_pane(pane).ok_or("Map closed")?;
        if self.member_address(graph, member)? != t.edition.resource {
            return Err("Document changed. Refresh parts.".into());
        }
        let current = self.document_reading(
            graph,
            member,
            t.edition.representation == "observed" && t.edition.owner != "turnstone.graph",
        )?;
        if !current.contains(t) {
            return Err("Part changed. Refresh and review before continuing.".into());
        }
        Ok(member)
    }
}
