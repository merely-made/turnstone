//! Reopening a retained item is a local, bounded custody read. Resolve
//! member IDs from the original capture rather than presentation blocks.
use super::*;
use crate::document_parts::retention::RetainedReading;

pub(in crate::shell::document_parts) struct Reopened {
    claim: custody::Claim,
    id: ManifestId,
    generation: Uuid,
    clip: RetainedReading,
}
impl Reopened {
    fn current(&self, shell: &Shell, id: ManifestId) -> bool {
        self.id == id
            && self.generation == shell.app.source_capture_generation
            && self.claim.valid(shell)
    }
}
impl Shell {
    pub(in crate::shell::document_parts) fn retire_unheld_clips(&mut self) {
        if self.part_work.reopened.is_empty() {
            return;
        }
        let mut loaded = std::mem::take(&mut self.part_work.reopened);
        loaded.retain(|&node, held| {
            if held.current(self, held.id)
                && self
                    .app
                    .graph_views
                    .parts
                    .retains_clip(node, &held.clip.doc)
            {
                return true;
            }
            self.app.graph_views.parts.retire_clip(node, &held.clip.doc);
            self.part_work.private_sources.remove(&node);
            false
        });
        self.part_work.reopened = loaded;
    }
    pub(in crate::shell::document_parts) fn reopened_reading(
        &self,
        member: Uuid,
        id: ManifestId,
    ) -> Result<Reading, String> {
        self.part_work
            .reopened
            .get(&member)
            .filter(|r| r.current(self, id))
            .map(|r| r.clip.doc.clone())
            .ok_or_else(|| "Open the retained clip on Map first".into())
    }
    pub(in crate::shell::document_parts) fn part_media(
        &self,
        member: Uuid,
        t: &Target,
    ) -> Result<Vec<u8>, String> {
        if let Some(ClipRequest::Read(id)) = retained_clip::request(&t.edition.resource)? {
            return self
                .part_work
                .reopened
                .get(&member)
                .filter(|r| r.current(self, id) && !r.clip.invited && r.clip.doc.contains(t))
                .and_then(|r| r.clip.media.get(&t.part))
                .cloned()
                .ok_or("Retained pixels or segment unavailable".into());
        }
        reader::media_bytes(
            &self.app,
            member,
            t,
            self.client_limits.fetch.max_page_bytes,
        )
    }
    pub(in crate::shell::document_parts) fn reopen_part_clip(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        node: Uuid,
        id: ManifestId,
        return_to: Option<Target>,
    ) -> Result<(), String> {
        let runtime = self
            .app
            .graph_runtimes
            .get(graph)
            .ok_or("Map closed")?
            .instance;
        let generation = self.app.source_capture_generation;
        let claim = self.part_claim()?;
        let task = self.clip_owner.read_part_members(
            claim.access(),
            claim.epoch,
            id,
            self.app.research.storage_limits()?,
        )?;
        self.part_status(pane, "Reading retained members…");
        self.wait_parts(claim.clone(), task, move |s, value| {
            if s.app.graph_for_pane(pane) != Some(graph)
                || s.app.graph_runtimes.get(graph).map(|g| g.instance) != Some(runtime)
                || s.app.source_capture_generation != generation
                || s.member_address(graph, node).and_then(|url| clip(&url)) != Ok(id)
            {
                return;
            }
            let result = (|| -> Result<(), String> {
                let held = value??;
                if held.invited {
                    return Err("Use the invited collection to open this copy".into());
                }
                if let Some(target) = &return_to
                    && !held.doc.contains(target)
                {
                    return Err("Exact retained source unavailable".into());
                }
                s.app
                    .graph_views
                    .parts
                    .get(pane)
                    .install(node, held.doc.clone())?;
                s.part_work
                    .private_sources
                    .insert(node, (id, generation, claim.epoch));
                s.part_work.reopened.insert(
                    node,
                    Reopened {
                        claim,
                        id,
                        generation,
                        clip: held,
                    },
                );
                s.restore_part_arrangement(pane, graph, node)?;
                s.review_associations(pane, graph, node)?;
                if let Some(target) = return_to {
                    s.app.graph_views.parts.get(pane).reveal(node, &target)?;
                    s.part_status(pane, "Original retained member · fixed selection");
                } else {
                    s.navigate_part_clip(pane, graph, node, false)?;
                }
                s.request_redraw();
                Ok(())
            })();
            if let Err(e) = result {
                s.part_status(pane, e)
            }
        });
        Ok(())
    }
}
