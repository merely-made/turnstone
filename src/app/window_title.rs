use super::*;

impl App {
    pub(crate) fn window_focus_pane(&self, slot: usize) -> Option<PaneId> {
        let (layout, space) = if slot == 0 {
            (&self.frisket, SpaceId::new("primary"))
        } else {
            (
                self.lenses.get(slot - 1)?.as_ref()?,
                SpaceId::new(format!("lens-{}", slot - 1)),
            )
        };
        let frame = layout.outer_workspace().ok()?;
        let visible = frame.active_ids();
        let contains = |pane: &PaneId| visible.iter().any(|tile| tile.0 == pane.0);
        if slot == 0
            && let Some(pane) = self.maximized
        {
            return Some(pane);
        }
        self.active_pane
            .filter(contains)
            .or_else(|| self.pane_context.last_focused(&space).filter(contains))
            .or_else(|| (visible.len() == 1).then(|| PaneId(visible[0].0)))
    }

    pub(crate) fn window_context(&self, slot: usize) -> String {
        let layout = if slot == 0 {
            Some(&self.frisket)
        } else {
            self.lenses.get(slot - 1).and_then(Option::as_ref)
        };
        let mut titles = Vec::new();
        if let Some(frame) = layout.and_then(|space| space.outer_workspace().ok()) {
            for tile in frame.active_ids() {
                let pane = PaneId(tile.0);
                if slot == 0 && self.maximized.is_some_and(|id| id != pane) {
                    continue;
                }
                let Some((content, graph)) = frame.panes.get(&tile.0) else {
                    continue;
                };
                let member_title = |member| {
                    let canvas = self.graph_runtimes.canvas(*graph)?;
                    let (key, _) = canvas.graph().get_node_by_id(member)?;
                    Some(canvas.graph().node_display_label(key))
                };
                let mut title = match content {
                    PaneContent::Orrery => self
                        .sessions
                        .iter()
                        .find(|(_, manifest)| manifest.root_graph_id == *graph)
                        .and_then(|(_, manifest)| manifest.display_name.clone())
                        .unwrap_or_else(|| "Document graph".into()),
                    PaneContent::Workbench => self
                        .workbench_for_pane(pane)
                        .and_then(|wb| {
                            let view = self
                                .active_tile(pane)
                                .filter(|view| {
                                    wb.slot_views().any(|s| s.members.get(s.active) == Some(view))
                                })
                                .or_else(|| {
                                    wb.slot_views()
                                        .find_map(|s| s.members.get(s.active).copied())
                                })?;
                            let title = member_title(wb.document_for_view(view))?;
                            Some(self.reading_title(view, title))
                        })
                        .unwrap_or_else(|| "Reading".into()),
                    PaneContent::Tile(member) => {
                        let title = member_title(*member).unwrap_or_else(|| "Document".into());
                        let shown = self
                            .reading
                            .active
                            .get(&pane)
                            .filter(|target| target.detached && target.member == *member);
                        match shown {
                            Some(target) => self.reading_title(target.id(), title),
                            None => title,
                        }
                    },
                    _ => pane_label(content),
                };
                title.retain(|ch| !ch.is_control());
                if title.trim().is_empty() {
                    title = pane_label(content);
                }
                if !titles.contains(&title) {
                    titles.push(title);
                }
            }
        }
        if slot > 0 {
            titles.push(format!("Lens {slot}"));
        }
        if titles.is_empty() {
            "Workspace".into()
        } else {
            titles.join(" · ")
        }
    }

    pub(crate) fn native_window_title(&self, slot: usize) -> String {
        format!("{} | Turnstone", self.window_context(slot))
    }
}
