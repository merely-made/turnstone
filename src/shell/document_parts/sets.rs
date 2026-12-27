//! Sets are ordered references to retained members, not new captures. A
//! cursor belongs to this pane; cycling it never edits the set or the source.
use super::*;
use crate::retained_clip::{
    self, ClipRequest,
    parts::{Index, Member, Set},
};
use eidetic::ManifestId;
mod reopened;
pub(super) use reopened::Reopened;

#[derive(Clone)]
pub(super) struct Cursor {
    anchor: ManifestId,
    selected: ManifestId,
    group: Option<Uuid>,
    position: usize,
    member: Member,
}

impl Cursor {
    fn begin(anchor: ManifestId, set: &Set) -> Self {
        Self {
            anchor,
            selected: anchor,
            group: Some(set.id),
            position: 0,
            member: set.members[0].clone(),
        }
    }

    fn visit(
        index: &Index,
        graph: &str,
        selected: ManifestId,
        previous: Option<&Self>,
        advance: bool,
    ) -> Result<(Self, String), String> {
        let previous =
            previous.filter(|c| c.selected == selected && index.entry(c.anchor, graph).is_some());
        let anchor = previous.map_or(selected, |c| c.anchor);
        let entry = index
            .entry(anchor, graph)
            .ok_or("This clip has no set on this Map. Select clips and choose Set.")?;
        let groups: Vec<_> = index
            .sets()
            .iter()
            .filter(|set| {
                set.members.iter().any(|m| m.id == anchor)
                    && set
                        .members
                        .iter()
                        .all(|m| index.entry(m.id, graph).is_some())
            })
            .collect();
        if groups.is_empty() {
            let position = previous
                .filter(|c| c.group.is_none())
                .map_or(0, |c| c.position + usize::from(advance));
            let position = position % entry.members.len().max(1);
            let name = entry
                .members
                .get(position)
                .ok_or("Retained clip has no readable members")?
                .0
                .clone();
            return Ok((
                Self {
                    anchor,
                    selected,
                    group: None,
                    position,
                    member: Member { id: anchor, name },
                },
                format!(
                    "Clip · member {}/{} · not in a set",
                    position + 1,
                    entry.members.len()
                ),
            ));
        }
        let (mut g, mut n) = previous
            .and_then(|c| {
                let g = groups.iter().position(|s| Some(s.id) == c.group)?;
                (groups[g].members.get(c.position) == Some(&c.member))
                    .then_some((g, c.position + usize::from(advance)))
            })
            .unwrap_or_else(|| {
                (
                    0,
                    groups[0]
                        .members
                        .iter()
                        .position(|m| m.id == selected)
                        .unwrap_or(0),
                )
            });
        if n >= groups[g].members.len() {
            g = (g + 1) % groups.len();
            n = 0;
        }
        let group = groups[g];
        let member = group.members[n].clone();
        let label = format!(
            "Set {}/{} · member {}/{}",
            g + 1,
            groups.len(),
            n + 1,
            group.members.len()
        );
        Ok((
            Self {
                anchor,
                selected,
                group: Some(group.id),
                position: n,
                member,
            },
            label,
        ))
    }
}

fn clip(address: &str) -> Result<ManifestId, String> {
    match retained_clip::request(address)? {
        Some(ClipRequest::Read(id)) => Ok(id),
        _ => Err("Select retained clip nodes on this Map".into()),
    }
}

// The crop has its own pixel coordinates and private correspondence. They
// must not be interpreted as coordinates of the source element.
pub(super) use crate::document_parts::media::return_target;

impl Shell {
    // Revealing a source activates that document's footer. Members still
    // operates on the clip selected in Map, not on the displayed source.
    pub(super) fn focused_part_clip(&self, pane: PaneId, graph: GraphId, fallback: Uuid) -> Uuid {
        self.app
            .graph_pane_focused_member(pane)
            .filter(|&node| {
                self.member_address(graph, node)
                    .and_then(|s| clip(&s))
                    .is_ok()
            })
            .unwrap_or(fallback)
    }

    pub(super) fn active_clip_member(&self, pane: PaneId, id: ManifestId) -> &str {
        self.part_work
            .set_cursor
            .get(&pane)
            .filter(|c| c.member.id == id)
            .map_or("member-0", |c| c.member.name.as_str())
    }

    pub(super) fn ungroup_part_clips(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        node: Uuid,
    ) -> Result<(), String> {
        let node = self.focused_part_clip(pane, graph, node);
        let selected = clip(&self.member_address(graph, node)?)?;
        let id = self
            .part_work
            .set_cursor
            .get(&pane)
            .filter(|c| c.member.id == selected)
            .and_then(|c| c.group)
            .ok_or("Use Members to choose the set to ungroup")?;
        let claim = self.part_claim()?;
        let task = self.clip_owner.ungroup_parts(
            claim.access(),
            claim.epoch,
            id,
            self.app.research.storage_limits()?,
        )?;
        self.wait_parts(claim, task, move |s, result| {
            if s.app.graph_for_pane(pane) != Some(graph) {
                return;
            }
            let status = result.and_then(|r| r).map(|()| {
                s.part_work.set_cursor.remove(&pane);
                "Set removed · retained clips and other sets unchanged".to_owned()
            });
            s.part_status(pane, status.unwrap_or_else(|e| e));
        });
        Ok(())
    }

    pub(super) fn group_part_clips(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        sources: Vec<Uuid>,
    ) -> Result<(), String> {
        let mut clips = Vec::new();
        let mut ids = Vec::new();
        for node in sources {
            if let Some(ClipRequest::Read(id)) =
                retained_clip::request(&self.member_address(graph, node)?)?
            {
                clips.push(node);
                ids.push(id);
            }
        }
        let first = *ids.first().ok_or("Select retained clips to group")?;
        let runtime = self
            .app
            .graph_runtimes
            .get(graph)
            .ok_or("Map closed")?
            .instance;
        let claim = self.part_claim()?;
        let task = self.clip_owner.group_clip_nodes(
            claim.access(),
            claim.epoch,
            graph.as_uuid().to_string(),
            ids.clone(),
            self.app.research.storage_limits()?,
        )?;
        self.wait_parts(claim, task, move |shell, result| {
            if shell.app.graph_for_pane(pane) != Some(graph)
                || shell.app.graph_runtimes.get(graph).map(|g| g.instance) != Some(runtime)
            {
                return;
            }
            let outcome = (|| -> Result<String, String> {
                let set = result??;
                for (&node, &id) in clips.iter().zip(&ids) {
                    if shell.member_address(graph, node).and_then(|s| clip(&s)) != Ok(id) {
                        return Err("Set kept privately · Map selection changed".into());
                    }
                }
                shell
                    .part_work
                    .set_cursor
                    .insert(pane, Cursor::begin(first, &set));
                shell.app.graph_pane_select_member(pane, clips[0]);
                Ok(format!(
                    "Set · {} members · use Members to visit",
                    set.members.len()
                ))
            })();
            shell.part_status(pane, outcome.unwrap_or_else(|e| e));
        });
        Ok(())
    }

    pub(super) fn navigate_part_clip(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        id: Uuid,
        advance: bool,
    ) -> Result<(), String> {
        let id = self.focused_part_clip(pane, graph, id);
        let selected = clip(&self.member_address(graph, id)?)?;
        let runtime = self
            .app
            .graph_runtimes
            .get(graph)
            .ok_or("Map closed")?
            .instance;
        let claim = self.part_claim()?;
        let task = self.clip_owner.read_parts_index(
            claim.access(),
            claim.epoch,
            self.app.research.storage_limits()?,
        )?;
        self.wait_parts(claim, task, move |shell, result| {
            if shell.app.graph_for_pane(pane) != Some(graph)
                || shell.app.graph_runtimes.get(graph).map(|g| g.instance) != Some(runtime)
            {
                return;
            }
            let outcome = (|| -> Result<String, String> {
                let index = result??;
                if clip(&shell.member_address(graph, id)?)? != selected {
                    return Err("Selected clip changed".into());
                }
                let (mut cursor, label) = Cursor::visit(
                    &index,
                    &graph.as_uuid().to_string(),
                    selected,
                    shell.part_work.set_cursor.get(&pane),
                    advance,
                )?;
                let url = retained_clip::address(cursor.member.id);
                let linked = shell
                    .app
                    .graph_runtimes
                    .get(graph)
                    .and_then(|g| g.canvas.graph().get_node_by_url(&url))
                    .map(|(_, n)| n.id);
                let Some(node) = linked else {
                    shell.part_work.set_cursor.insert(pane, cursor);
                    return Ok(format!("{label} · retained clip not on this Map"));
                };
                let target = index
                    .show_in_source(cursor.member.id, &cursor.member.name)
                    .cloned()
                    .ok_or("Member source is unavailable")?;
                cursor.selected = cursor.member.id;
                shell.part_work.set_cursor.insert(pane, cursor);
                shell.app.graph_pane_select_member(pane, node);
                let target = return_target(target);
                let outcome = shell
                    .reveal_clip_target(pane, graph, &target)
                    .unwrap_or_else(|err| err);
                Ok(format!("{label} · {} · {outcome}", target.part))
            })();
            shell.part_status(pane, outcome.unwrap_or_else(|e| e));
        });
        Ok(())
    }

    fn reveal_clip_target(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        target: &Target,
    ) -> Result<String, String> {
        let source = self
            .app
            .graph_runtimes
            .get(graph)
            .and_then(|g| g.canvas.graph().get_node_by_url(&target.edition.resource))
            .map(|(_, n)| n.id)
            .ok_or("Source not on this Map · retained clip selected")?;
        if let Some(ClipRequest::Read(id)) = retained_clip::request(&target.edition.resource)? {
            self.reopen_part_clip(pane, graph, source, id, Some(target.clone()))?;
            return Ok("Opening source clip".into());
        }
        let reading =
            self.document_reading(graph, source, target.edition.representation == "observed")?;
        if !reading.contains(target) {
            return Err("Exact source edition unavailable · retained clip selected".into());
        }
        self.app
            .graph_views
            .parts
            .get(pane)
            .install(source, reading)?;
        self.restore_part_arrangement(pane, graph, source)?;
        self.app
            .graph_views
            .parts
            .get(pane)
            .reveal(source, target)?;
        Ok("Source part shown".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retained_clip::parts::{Capture, CaptureKind, Retained};
    use chirograph::document::Edition;

    #[test]
    fn crop_navigation_keeps_the_original_inclusion_and_source_coordinates() {
        let mut source = Target::part(&Edition::new("reader", "article", "one", "dom"), "figure");
        source.inclusion.push("use:second".into());
        source.selectors.push(Selector::Region {
            space: "document-css-px".into(),
            x: -2,
            y: 1,
            width: 80,
            height: 40,
        });
        let mut crop = source.clone();
        crop.selectors.push(Selector::Region {
            space: "observed-pixels".into(),
            x: 0,
            y: 2,
            width: 50,
            height: 80,
        });
        crop.selectors.push(Selector::Native {
            scheme: "turnstone.crop/v1".into(),
            value: "private correspondence".into(),
        });
        assert_eq!(return_target(crop), source);
    }

    #[test]
    fn overlapping_sets_keep_order_and_return_to_the_selected_nonfirst_member() {
        let mut index = Index::default();
        let mut members = vec![];
        for (source, count) in [("paper", 2), ("exercise", 1)] {
            let id = ManifestId::of_blob(source.as_bytes());
            let captures: Vec<_> = (0..count)
                .map(|position| Capture {
                    target: Target::part(
                        &Edition::new("reader", source, "one", "text"),
                        format!("line-{position}"),
                    ),
                    kind: CaptureKind::Element,
                    content: vec![b'x'],
                    media_type: "text/plain".into(),
                })
                .collect();
            let retained = Retained {
                id,
                members: (0..count).map(|n| (n, format!("member-{n}"))).collect(),
            };
            index
                .record(Uuid::new_v4(), "map", &captures, &retained)
                .unwrap();
            members.extend(
                retained
                    .members
                    .into_iter()
                    .map(|(_, name)| Member { id, name }),
            );
        }
        let a = members[0].id;
        let b = members[2].id;
        index.group(Uuid::new_v4(), members.clone()).unwrap();
        index
            .group(Uuid::new_v4(), vec![members[1].clone(), members[2].clone()])
            .unwrap();
        let (mut cursor, _) = Cursor::visit(&index, "map", a, None, false).unwrap();
        for next in [1, 2, 1, 2, 0] {
            cursor = Cursor::visit(&index, "map", cursor.member.id, Some(&cursor), true)
                .unwrap()
                .0;
            assert_eq!(cursor.member, members[next]);
            if next == 1 {
                assert_eq!(
                    index
                        .show_in_source(cursor.member.id, &cursor.member.name)
                        .unwrap()
                        .part,
                    "line-1"
                );
            }
            cursor.selected = cursor.member.id;
        }
        assert!(Cursor::visit(&index, "other", b, Some(&cursor), false).is_err());
    }
}
