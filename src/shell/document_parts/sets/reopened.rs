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
// Expanding and cycling visit the retained reading. Only an explicit
// Source action may supply a fixed target (including a subclip's selectors).
pub(super) enum Destination {
    Expand,
    Member(Cursor, String),
    Source(Target),
}

impl Destination {
    fn resolve(self, id: ManifestId, doc: &Reading) -> Result<(Target, Cursor, String), String> {
        let (target, cursor, label) = match self {
            Self::Expand => {
                let first = doc
                    .parts
                    .first()
                    .ok_or("Retained clip has no readable members")?;
                let label = format!("Retained clip · member 1/{}", doc.parts.len());
                (Target::part(&doc.edition, &first.id), None, label)
            },
            Self::Member(cursor, label) => {
                if cursor.member.id != id {
                    return Err("Selected clip changed".into());
                }
                (
                    Target::part(&doc.edition, &cursor.member.name),
                    Some(cursor),
                    label,
                )
            },
            Self::Source(target) => (
                target,
                None,
                "Original retained member · fixed selection".into(),
            ),
        };
        if !doc.contains(&target) {
            return Err("Exact retained member unavailable".into());
        }
        let position = doc
            .parts
            .iter()
            .position(|p| p.id == target.part)
            .ok_or("Missing retained member")?;
        let cursor = cursor.unwrap_or_else(|| Cursor {
            anchor: id,
            selected: id,
            group: None,
            position,
            member: Member {
                id,
                name: target.part.clone(),
            },
        });
        Ok((target, cursor, label))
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
        self.open_retained_member(
            pane,
            graph,
            node,
            id,
            return_to.map_or(Destination::Expand, Destination::Source),
        )
    }
    pub(super) fn open_retained_member(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        node: Uuid,
        id: ManifestId,
        destination: Destination,
    ) -> Result<(), String> {
        let focus = self.app.graph_pane_focused_member(pane);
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
                || s.app.graph_pane_focused_member(pane) != focus
                || s.member_address(graph, node).and_then(|url| clip(&url)) != Ok(id)
            {
                return;
            }
            let result = (|| -> Result<(), String> {
                let held = value??;
                if held.invited {
                    return Err("Use the invited collection to open this copy".into());
                }
                let visiting = matches!(&destination, Destination::Member(..));
                let (target, cursor, label) = destination.resolve(id, &held.doc)?;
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
                s.app.graph_views.parts.get(pane).reveal(node, &target)?;
                s.part_work.set_cursor.insert(pane, cursor);
                if visiting {
                    s.app.graph_pane_select_member(pane, node);
                }
                s.part_status(pane, label);
                Ok(())
            })();
            if let Err(e) = result {
                s.part_status(pane, e)
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::document::{Edition, Part};

    #[test]
    fn first_expand_and_members_stay_on_the_clip_until_explicit_source() {
        let id = ManifestId::of_blob(b"clip");
        let mut doc = Reading::new(Edition::new(
            "turnstone",
            retained_clip::address(id),
            "one",
            "retained-clip/1",
        ));
        for n in 0..2 {
            doc.push(None, Part::new(format!("member-{n}"), "raster", "crop"));
        }
        let mut original = Reading::new(Edition::new("reader", "image", "one", "raster"));
        original.push(None, Part::new("full", "raster", "original"));
        let origin = Target::part(&original.edition, "full");
        let mut view = crate::document_parts::View::default();
        let source = Uuid::new_v4();
        let node = Uuid::new_v4();
        view.install(source, original).unwrap();
        view.reveal(source, &origin).unwrap();
        view.install(node, doc.clone()).unwrap();
        let (first, mut cursor, _) = Destination::Expand.resolve(id, &doc).unwrap();
        view.reveal(node, &first).unwrap();
        assert_eq!(view.selected(), &[Target::part(&doc.edition, "member-0")]);
        assert_eq!(cursor.group, None);

        cursor.member.name = "member-1".into();
        cursor.position = 1;
        cursor.group = Some(Uuid::new_v4());
        let (second, _, _) = Destination::Member(cursor, "set".into())
            .resolve(id, &doc)
            .unwrap();
        view.reveal(node, &second).unwrap();
        assert_eq!(view.selected(), &[Target::part(&doc.edition, "member-1")]);
        let (_, reset, _) = Destination::Expand.resolve(id, &doc).unwrap();
        assert_eq!(reset.member.name, "member-0");
        assert_eq!(reset.group, None);
        let (fixed, cursor, _) = Destination::Source(second.clone())
            .resolve(id, &doc)
            .unwrap();
        assert_eq!(fixed, second);
        assert_eq!(cursor.position, 1);
        assert_eq!(cursor.group, None);
        assert!(Destination::Source(origin).resolve(id, &doc).is_err());
    }
}
