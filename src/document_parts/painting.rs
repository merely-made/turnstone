use super::*;
const GROUPS: &[&str] = &["View", "Select", "Keep…", "Links"];
const TOOLS: [&[&str]; 4] = [
    &[
        "Expand", "Prev", "Next", "Mix", "Layout", "Mark", "Context", "Read", "Refresh", "Observed",
    ],
    &[
        "Whole",
        "Multi",
        "Use",
        "Find",
        "Range",
        "From Read",
        "Inspect",
        "Copy",
        "Read",
    ],
    &[
        "Clip",
        "Keep",
        "Highlight",
        "Crop",
        "Time",
        "Insert",
        "Share",
        "Set",
        "Members",
        "Source",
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
        self.size = (w, h);
        self.buttons.clear();
        if w < 142.
            || h < 118.
            || (focus.is_none() && self.visible.is_empty() && self.status.is_empty())
        {
            return;
        }
        let labels = self.labels.get_or_insert_with(|| {
            // The document overlay has its own text system. Browser hosts
            // cannot fall back to system fonts registered by the page tree.
            let mut labels = Labels::default();
            labels.register_font(
                include_bytes!("../../ports/graphshell/web/IBMPlexSans-Regular.ttf").to_vec(),
            );
            labels
        });
        let mut counts = BTreeMap::<Uuid, [usize; 2]>::new();
        for (from, links) in &self.crossing {
            for (a, b) in links {
                let Some((to, _)) = canvas.graph().get_node_by_url(&b.edition.resource) else {
                    continue;
                };
                let Some(node) = canvas.graph().get_node(to) else {
                    continue;
                };
                let to = node.id;
                if *from == to {
                    continue;
                }
                counts.entry(*from).or_default()[1] += 1;
                counts.entry(to).or_default()[0] += 1;
                let at = |id: Uuid, t: &Target| {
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
        {
            let rect = BoardRect::new((x + 6.).min(w - 86.), y.min(h - 28.), 82., 26.);
            self.buttons.push((rect, Hit::Open(member)));
            labels.add(scene, rect, "+ Parts", ACTIVE);
        }
        let footer = if self.active.is_some() {
            footer_height(w, self.toolbar)
        } else {
            0.
        };
        for (n, id) in self.visible.iter().copied().enumerate() {
            let Some(map) = self.maps.get_mut(&id) else {
                continue;
            };
            let Some((cx, cy)) = anchor(canvas, id) else {
                map.rows.clear();
                continue;
            };
            let width = 320f32.min(w - 12.);
            let top = (cy + 20. * n as f32).clamp(6., (h - footer - 150.).max(6.));
            let left = (cx + 8.).clamp(6., (w - width - 6.).max(6.));
            map.page_size = (((h - footer - top - 38.) / 32.).floor() as usize).clamp(1, 18);
            map.project(BoardRect::new(
                left,
                top + 28.,
                width,
                map.page_size as f32 * 32. + 9.,
            ));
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
                "Time" => "start end in ms",
                "Share" => "approved credit for this selection",
                "Crop" => "x y width height or blank for screen",
                "Find" => "role, kind or text",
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
