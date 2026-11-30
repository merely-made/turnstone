// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Shell {
    pub(super) fn scenario_click_reading_reference(&mut self, address: &str) -> Result<(), String> {
        let target = self
            .app
            .focused_read_target()
            .ok_or("No focused retained reading")?;
        self.sync_content_placements();
        let id = target.appearance(0);
        let surface = self
            .surface_plan()
            .into_iter()
            .find(|s| s.id == id)
            .ok_or("Reading appearance is not visible")?;
        let _ = self.content_sessions.pool.prepare(&id);
        let links = self
            .content_sessions
            .appearance(target.member, id)
            .and_then(pelt_core::PeltContent::document)
            .ok_or("No retained reading controller")?
            .links();
        let link = links
            .into_iter()
            .find(|link| {
                super::super::content_link_target(&self.app, target.member, &link.url)
                    == address
            })
            .ok_or("Reference is not in the retained document")?;
        let scale = self
            .content_sessions
            .pool
            .placement(&id)
            .ok_or("No reading placement")?
            .scale_factor;
        let [left, top, width, height] = link.rect;
        let (x, y) = (
            surface.rect.x + (left + width * 0.5) * scale,
            surface.rect.y + (top + height * 0.5) * scale,
        );
        if !surface.rect.contains(x, y) {
            return Err(
                "Reference is outside the visible reading; scroll or Find it first".into(),
            );
        }
        self.deliver_move(x, y);
        self.deliver_press(x, y, MouseButton::Left);
        self.deliver_release(x, y, MouseButton::Left);
        Ok(())
    }

    pub(super) fn scenario_retained_readers(
        &mut self,
        selected: &Option<Vec<crate::research_search::Member>>,
    ) -> Vec<serde_json::Value> {
        let mut retained_readers = Vec::new();
        let mut members: Vec<_> = self
            .app
            .content
            .live_nodes()
            .filter(|node| {
                self.app
                    .content
                    .facts(*node)
                    .is_some_and(|f| f.engine == crate::retained_clip::ENGINE_ID)
            })
            .collect();
        members.sort();
        let admissions = self.app.research_clip_admissions();
        for node in members {
            let Some(reader) = self.app.research_clip_readers.get(&node) else {
                continue;
            };
            let source_current = self
                .app
                .graph_runtimes
                .get(reader.target.clip.graph)
                .is_some_and(|runtime| {
                    crate::browse::still_current(
                        &runtime.canvas,
                        node,
                        &crate::retained_clip::address(reader.target.clip.manifest),
                    )
                });
            let scope = crate::research_scenario_privacy::ClipReaderScope {
                selected,
                session: self.app.session_id,
                generation: self.app.source_capture_generation,
                identity: self.app.identity.as_ref(),
                custody_epoch: self
                    .app
                    .research
                    .clip_access()
                    .ok()
                    .and_then(|access| (access.epoch)()),
                admissions: &admissions,
                source_current,
            };
            let Some(target) =
                crate::research_scenario_privacy::clip_reader_target(node, reader, &scope)
            else {
                continue;
            };
            if let Some(session) = self
                .content_sessions
                .session_mut(&node)
                .and_then(|session| {
                    session
                        .as_any()
                        .downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
                })
            {
                retained_readers.push(serde_json::json!({ "node": node, "engine": crate::retained_clip::ENGINE_ID, "target": target, "rendered_document": session.document_mut().document().clone() }));
            }
        }
        retained_readers
    }
}
