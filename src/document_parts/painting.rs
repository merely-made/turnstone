use super::*;
mod panels;
const GROUPS: &[&str] = &["View", "Select", "Keep…", "Links"];
const TOOLS: [&[&str]; 4] = [
    &[
        "Expand", "Prev", "Next", "Mix", "Layout", "Mark", "Context", "Read", "Refresh",
        "Observed", "Limits",
    ],
    &[
        "Whole",
        "Multi",
        "Use",
        "Find",
        "Range",
        "From Read",
        "Edit",
        #[cfg(all(feature = "authoring", not(target_arch = "wasm32")))]
        "Pair",
        "Inspect",
        "Copy",
        "Read",
    ],
    &[
        "Clip",
        "Keep",
        "Highlight",
        "Crop",
        "Share crop",
        "Crop + text",
        "Crop + parts",
        "Time",
        "Interval",
        "Insert",
        "Share",
        "Set",
        "Members",
        "Ungroup",
        "Source",
        "Clips here",
    ],
    &[
        "Open link",
        "Link",
        "Tag",
        "Note",
        "Follow",
        "Refs",
        "Visit",
        "Undo",
    ],
];
fn commands(group: usize) -> impl Iterator<Item = &'static str> {
    GROUPS.iter().chain(TOOLS[group].iter()).copied()
}
fn footer_height(width: f32, group: usize) -> f32 {
    let (mut x, mut h) = (6., 76.);
    for cmd in commands(group) {
        let size = cmd.len() as f32 * 7.6 + 20.;
        if x + size > width {
            h += 29.;
            x = 6.;
        }
        x += size + 2.;
    }
    h
}
const TOOL: [f32; 4] = [0.09, 0.18, 0.23, 1.];
const ACTIVE: [f32; 4] = [0.035, 0.36, 0.35, 1.];

fn anchor(canvas: &Canvas, member: Uuid) -> Option<(f32, f32)> {
    let key = canvas.graph().get_node_key_by_id(member)?;
    if !canvas.node_in_scope(key) {
        return None;
    }
    let b = canvas
        .node_billboard(key)
        .filter(|b| b.is_valid())?
        .screen_rect();
    Some((b.max.x, b.min.y))
}
impl View {
    pub fn draw(
        &mut self,
        canvas: &Canvas,
        focus: Option<Uuid>,
        scene: &mut netrender::Scene,
        width: u32,
        height: u32,
    ) {
        let (w, h) = (width as f32, height as f32);
        self.revalidate(canvas.graph());
        self.size = (w, h);
        self.buttons.clear();
        if ((w < 142. || h < 118.) && self.selection_reader.is_none())
            || (focus.is_none()
                && self.visible.is_empty()
                && self.crossing.values().all(Vec::is_empty)
                && self.status.is_empty())
        {
            return;
        }
        self.labels.get_or_insert_with(|| {
            // The document overlay has its own text system. Browser hosts
            // cannot fall back to system fonts registered by the page tree.
            let mut labels = Labels::default();
            labels.register_font(
                include_bytes!("../../ports/graphshell/web/IBMPlexSans-Regular.ttf").to_vec(),
            );
            labels
        });
        if self.draw_selection(scene, width, height) {
            return;
        }
        let labels = self.labels.as_mut().unwrap();
        let footer = if self.active.is_some() {
            footer_height(w, self.toolbar)
        } else {
            0.
        };
        let panels = panels::place(
            self.visible
                .iter()
                .copied()
                .filter_map(|id| {
                    let (x, y) = anchor(canvas, id)?;
                    Some((id, x, y))
                })
                .collect(),
            w,
            h - footer,
        );
        // Project before routing edges, so endpoints track this frame's
        // layout even when a panel was just opened, resized or collapsed.
        for id in &self.visible {
            let Some(map) = self.maps.get_mut(id) else {
                continue;
            };
            let Some(area) = panels.get(id) else {
                map.rows.clear();
                continue;
            };
            map.page_size =
                (((area.height - 38.) / 32.).floor() as usize).clamp(1, self.limits.rows.max(1));
            map.project(BoardRect::new(
                area.x,
                area.y + 28.,
                area.width,
                map.page_size as f32 * 32. + 9.,
            ));
        }
        let mut counts = BTreeMap::<Uuid, [usize; 2]>::new();
        for (from, links) in &self.crossing {
            for (a, b) in links {
                let to = canvas
                    .graph()
                    .get_node_by_url(&b.edition.resource)
                    .and_then(|(key, _)| canvas.graph().get_node(key))
                    .map(|node| node.id);
                if to == Some(*from) {
                    continue;
                }
                // Keep the outbound count if the destination has left this graph.
                counts.entry(*from).or_default()[1] += 1;
                let Some(to) = to else { continue };
                counts.entry(to).or_default()[0] += 1;
                let at = |id: Uuid, t: &Target| {
                    // A closed map may still have cached rows at its last zoom.
                    if !self.visible.contains(&id) {
                        return anchor(canvas, id);
                    }
                    self.maps
                        .get(&id)
                        .and_then(|m| {
                            m.rows.iter().find(|r| {
                                r.target.edition == t.edition
                                    && r.target.part == t.part
                                    && (t.inclusion.is_empty() || t.inclusion == r.place.path)
                            })
                        })
                        .map(|r| (r.rect.x + r.rect.width / 2., r.rect.y + r.rect.height / 2.))
                        .or_else(|| anchor(canvas, id))
                };
                if let (Some((x, y)), Some((x2, y2))) = (at(*from, a), at(to, b)) {
                    let angle = (y2 - y).atan2(x2 - x);
                    let transform = netrender::Transform::rotate_2d(angle)
                        .then(&netrender::Transform::translate_2d(x, y));
                    let layer = scene.push_transform(transform);
                    scene.push_rect_transformed(
                        0.,
                        -1.,
                        (x2 - x).hypot(y2 - y),
                        1.,
                        [0.32, 0.68, 0.60, 0.75],
                        layer,
                    );
                }
            }
        }
        for (member, [incoming, outgoing]) in counts {
            if let Some((x, y)) = anchor(canvas, member) {
                let badge = BoardRect::new(x, y - 26., 90., 24.);
                labels.add(scene, badge, &format!("←{incoming}  →{outgoing}"), TOOL);
                self.buttons.push((badge, Hit::Open(member)));
            }
        }
        if let Some(member) = focus
            && !self.visible.contains(&member)
            && let Some((x, y)) = anchor(canvas, member)
            && x >= 0.
            && y < h
            && x < w
            && y >= 0.
            && let Some(rect) = panels::badge(
                BoardRect::new(x + 6., y, 82., 26.),
                w, h - footer, &panels, &self.buttons,
            )
        {
            self.buttons.push((rect, Hit::Open(member)));
            labels.add(scene, rect, "+ Parts", ACTIVE);
        }
        for id in self.visible.iter().copied() {
            let Some(map) = self.maps.get_mut(&id) else {
                continue;
            };
            let Some(area) = panels.get(&id) else {
                continue;
            };
            let (left, top, width) = (area.x, area.y, area.width);
            let mut badges = Vec::new();
            for row in &mut map.rows {
                let count =
                    associations::at(self.annotations.get(&id), &row.target, &row.place.path)
                        .count();
                if count > 0 {
                    row.label = format!("[{count}] {}", row.label);
                    if matches!(map.arrangement.mark, Mark::Emblem | Mark::Card) {
                        badges.push((row.rect, format!("[{count}]")));
                    }
                }
            }
            let header = BoardRect::new(left, top, width - 54., 27.);
            let info = format!(
                "{} · {:?} · {}{}",
                if map.arrangement.mixed {
                    "Mixed"
                } else {
                    "Bounded"
                },
                map.arrangement.layout,
                map.offset + map.rows.len(),
                if map.has_more { "+" } else { "" }
            );
            labels.add(
                scene,
                header,
                &info,
                if Some(id) == self.active {
                    ACTIVE
                } else {
                    TOOL
                },
            );
            self.buttons.push((header, Hit::Open(id)));
            let close = BoardRect::new(left + width - 53., top, 53., 27.);
            labels.add(scene, close, "Close", TOOL);
            self.buttons.push((close, Hit::Command(id, "Close")));
            labels.paint_source(scene, map, Some((canvas, id)));
            // Emblems and snapshot cards paint a role or the underlying
            // text, rather than the accessible row label with its count.
            for (r, badge) in badges {
                let width = (10. + badge.len() as f32 * 8.).min(r.width);
                labels.add(
                    scene,
                    BoardRect::new(r.x + r.width - width, r.y, width, r.height),
                    &badge,
                    TOOL,
                );
            }
        }
        if let Some(id) = self.active {
            let mut x = 6.;
            let mut y = h - 68.;
            for cmd in commands(self.toolbar) {
                let size = cmd.len() as f32 * 7.6 + 20.;
                if x + size > w {
                    x = 6.;
                    y -= 29.
                }
                let rect = BoardRect::new(x, y, size, 27.);
                let color = if GROUPS[self.toolbar] == cmd
                    || (cmd == "Follow" && self.following)
                    || (cmd == "Multi" && self.extend)
                    || (cmd == "Use" && self.this_use)
                {
                    ACTIVE
                } else {
                    TOOL
                };
                labels.add(scene, rect, cmd, color);
                self.buttons.push((rect, Hit::Command(id, cmd)));
                x += size + 2.;
            }
        }
        let status = if let Some((cmd, text)) = &self.input {
            let hint = match *cmd {
                "Highlight" | "Range" => "exact passage",
                "Time" => "start end in ms · clip",
                "Interval" => "start end in ms · select only",
                "Share" => "approved credit for this selection",
                "Crop" => "x y width height or blank for screen",
                "Share crop" => "x y width height | credit · pixels only",
                "Crop + text" => "x y width height | credit · plus selected text",
                "Crop + parts" => "x y width height | credit · plus selected passages and links",
                "Find" => "role, kind or text",
                "Limits" => "visible rows, depth, cached closed parts · space separated",
                _ => "value",
            };
            format!("{cmd} ({hint})  ›  {text}▏")
        } else if let Some((Hit::Item(id, offer), [sx, sy], [x, y])) = &self.drag
            && (x - sx).hypot(y - sy) > 5.
        {
            let clip = self
                .maps
                .get(id)
                .is_some_and(|m| matches!(m.preview_drop(offer, *x, *y), DropResult::Clip(_)));
            let effect = if clip { "Clip to Map" } else { "Move" };
            labels.add(
                scene,
                BoardRect::new(*x + 5., *y, 115., 28.),
                effect,
                ACTIVE,
            );
            format!("{effect} · Escape to cancel")
        } else {
            self.status.clone()
        };
        if !status.is_empty() {
            labels.add(
                scene,
                BoardRect::new(6., h - 38., w - 12., 32.),
                &status,
                [0.045, 0.08, 0.11, 1.],
            );
        }
        if let Err(error) = labels.finish(scene, width, height) {
            tracing::warn!(%error,"Map part labels unavailable")
        }
    }
}
