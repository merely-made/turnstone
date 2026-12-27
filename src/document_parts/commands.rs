use super::*;
impl View {
    pub(super) fn command(&mut self, id: Uuid, cmd: &'static str) {
        if let Err(message) = self.check_command(cmd) {
            self.status = message;
            return;
        }
        let Some(map) = self.maps.get_mut(&id) else {
            return;
        };
        if matches!(cmd, "Expand" | "Mark" | "Mix" | "Layout") {
            self.jobs.push(Job::Remember(id))
        }
        match cmd {
            "Close" => {
                self.visible.retain(|m| *m != id);
                map.rows.clear();
                map.generation += 1;
                self.active = self.visible.last().copied();
                self.current = None;
                self.input = None;
                self.closed.push(id);
                self.trim_closed();
            },
            "Limits" => {
                let Limits {
                    rows,
                    depth,
                    cached_parts,
                } = self.limits;
                self.input = Some(("Limits", format!("{rows} {depth} {cached_parts}")));
            },
            "Expand" => {
                if let Some(o) = &mut self.current
                    && map.toggle(o)
                {
                    // Keep keyboard focus on the parent. The next Down enters
                    // its first child. Earlier offers stay invalid, and a
                    // subsequent action still checks the reprojected row.
                    o.generation = map.generation;
                }
            },
            "Next" | "Prev" => {
                map.page(cmd == "Next");
                self.current = None;
            },
            "Mix" => {
                map.arrangement.mixed = !map.arrangement.mixed;
                self.status = if map.arrangement.mixed {
                    "Mixed · move to arrange, Clip to keep"
                } else {
                    "Bounded · pull outside to clip"
                }
                .into()
            },
            "Layout" => {
                map.arrangement.layout = match map.arrangement.layout {
                    Layout::Outline => Layout::Table,
                    Layout::Table => Layout::Source,
                    Layout::Source => Layout::Outline,
                }
            },
            "Context" => {
                if let Some(o) = self.current.as_ref()
                    && map.open_context(o)
                {
                    self.current = None;
                    self.jobs.push(Job::Remember(id));
                } else {
                    self.status = "Select a part to open a context card".into();
                }
            },
            "Mark" => {
                map.arrangement.mark = match map.arrangement.mark {
                    Mark::Card => Mark::Context,
                    Mark::Context => Mark::Emblem,
                    Mark::Emblem => Mark::Favicon,
                    Mark::Favicon => Mark::Card,
                }
            },
            "Multi" => {
                self.extend = !self.extend;
                self.status = if self.extend {
                    "Add selections across documents"
                } else {
                    "Single selection"
                }
                .into()
            },
            "Use" => {
                self.this_use = !self.this_use;
                self.status = if self.this_use {
                    "Select a specific use"
                } else {
                    "Select the underlying part"
                }
                .into()
            },
            "Inspect" => {
                if let Some(t) = self.ordered.last()
                    && let Some(p) = self.maps.values().find_map(|m| m.part(t))
                {
                    let mut fields = vec![format!(
                        "{}{} · {} · {}",
                        self.current
                            .as_ref()
                            .filter(|o| o.target.part == t.part && o.target.edition == t.edition)
                            .map(
                                |o| associations::at(self.annotations.get(&id), t, &o.place.path)
                                    .map(|l| format!("{l} · "))
                                    .collect::<String>()
                            )
                            .unwrap_or_default(),
                        if t.inclusion.is_empty() {
                            "Part"
                        } else {
                            "This use"
                        },
                        p.kind,
                        p.id,
                    )];
                    let selectors = if t.selectors.is_empty() {
                        &p.selectors
                    } else {
                        &t.selectors
                    };
                    for selector in selectors {
                        fields.push(match selector {
                            Selector::Text {
                                unit, start, end, ..
                            } => format!("{unit} {start}..{end}"),
                            Selector::Native { scheme, value } => format!("{scheme}: {value}"),
                            Selector::Region {
                                space,
                                x,
                                y,
                                width,
                                height,
                            } => format!("{width}×{height} at {x},{y} ({space})"),
                            Selector::Time {
                                track,
                                start,
                                end,
                                rate,
                            } => format!("{track} {start}..{end} at {rate}/s"),
                        });
                    }
                    for role in &p.roles {
                        let qualifier = if role.inferred {
                            "inferred"
                        } else {
                            "declared"
                        };
                        fields.push(format!("{} ({qualifier}: {})", role.name, role.evidence));
                    }
                    fields.extend(p.actions.iter().cloned());
                    fields.push(t.edition.revision.clone());
                    fields.push(t.edition.resource.clone());
                    self.status = fields.join(" · ");
                }
            },
            "Clip" | "Keep" if !self.ordered.is_empty() => {
                self.jobs.push(Job::Clip(self.ordered.clone(), None))
            },
            "Share" if !self.ordered.is_empty() => self.input = Some(("Share", String::new())),
            "Copy" if !self.ordered.is_empty() => self.jobs.push(Job::Copy(self.ordered.clone())),
            "Open link" if self.ordered.len() == 1 => {
                if let Err(e) = self.open_link(self.ordered[0].clone()) {
                    self.status = e
                }
            },
            "Link" if self.ordered.len() == 2 => self
                .jobs
                .push(Job::Link(self.ordered[0].clone(), self.ordered[1].clone())),
            "Link" => self.status = "Use Multi to select two endpoints in order".into(),
            "View" | "Select" | "Keep…" | "Links" => {
                self.toolbar = match cmd {
                    "View" => 0,
                    "Select" => 1,
                    "Keep…" => 2,
                    _ => 3,
                };
            },
            "Whole" => {
                if let [part] = map.reading().roots.as_slice() {
                    let target = Target::part(map.edition(), part);
                    if !self.extend {
                        self.ordered.clear();
                        for m in self.maps.values_mut() {
                            m.selected.clear();
                        }
                    }
                    self.status = self
                        .add_target(target)
                        .map_or_else(|e| e, |_| "Selected document".into());
                }
            },
            "Read" => self.jobs.push(Job::Read(
                id,
                self.ordered
                    .iter()
                    .rev()
                    .find(|t| &t.edition == map.edition())
                    .cloned(),
            )),
            "Edit" => {
                if let [t] = self.ordered.as_slice()
                    && map.part(t).is_some_and(|p| p.actions.contains("edit"))
                {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.jobs.push(Job::Read(id, Some(t.clone())));
                    #[cfg(target_arch = "wasm32")]
                    self.jobs.push(Job::EditNote(id, t.clone()));
                } else {
                    self.status = "This selection has no editable native source here".into();
                }
            },
            #[cfg(all(feature = "authoring", not(target_arch = "wasm32")))]
            "Pair" => self.jobs.push(Job::Pair(id)),
            "From Read" => self.jobs.push(Job::FromRead(id)),
            "Insert" if self.ordered.len() == 1 => {
                self.jobs.push(Job::Insert(self.ordered[0].clone()))
            },
            "Refresh" | "Observed" => self.jobs.push(Job::Expand(id, cmd == "Observed")),
            "Undo" => self.jobs.push(Job::Undo(id)),
            "Follow" => {
                self.following = !self.following;
                self.status = if self.following {
                    "New references follow identity · quotes stay fixed"
                } else {
                    "New references fixed to this edition"
                }
                .into()
            },
            "Refs" => self.jobs.push(Job::Browse(id)),
            "Visit" => self.jobs.push(Job::Visit(id)),
            "Set" => {
                let mut nodes = vec![id];
                for target in &self.ordered {
                    if let Some(source) = self.source(target)
                        && !nodes.contains(&source)
                    {
                        nodes.push(source);
                    }
                }
                self.jobs.push(Job::Group(nodes))
            },
            "Members" => self.jobs.push(Job::Members(id, true)),
            "Ungroup" => self.jobs.push(Job::Ungroup(id)),
            "Interval" => self.input = Some((cmd, String::new())),
            "Source" => self.jobs.push(Job::Return(id)),
            "Clips here" => self.jobs.push(Job::ClipsHere(id)),
            "Find" | "Highlight" | "Range" | "Tag" | "Note" | "Crop" | "Time" | "Share crop"
            | "Crop + text" | "Crop + parts" => self.input = Some((cmd, String::new())),
            _ => self.status = "Select a part first".into(),
        }
    }
    pub(super) fn submit(&mut self, name: &str, value: &str) -> Result<(), String> {
        if name == "Limits" {
            return self.set_limits(value);
        }
        self.check_command(name)?;
        if name == "Find" {
            self.maps
                .get_mut(&self.active.ok_or("Missing view")?)
                .ok_or("Missing reading")?
                .filter(value.to_string());
            self.current = None;
            return Ok(());
        }
        let mut t = self.ordered.last().ok_or("Select a part first")?.clone();
        match name {
            "Share" if !value.trim().is_empty() => self
                .jobs
                .push(Job::Clip(self.ordered.clone(), Some(value.into()))),
            "Time" | "Interval" => {
                let p = self
                    .maps
                    .values()
                    .find_map(|m| m.part(&t))
                    .ok_or("Missing track")?;
                let Some(Selector::Time {
                    track, rate, end, ..
                }) = p
                    .selectors
                    .iter()
                    .find(|s| matches!(s, Selector::Time { .. }))
                else {
                    return Err("No known track duration".into());
                };
                let mut fields = value.split_whitespace().map(|s| s.parse::<u64>());
                let (Some(Ok(a)), Some(Ok(b)), None) =
                    (fields.next(), fields.next(), fields.next())
                else {
                    return Err("Use start end in milliseconds".into());
                };
                let (a, b) = media::ticks([a, b], *rate, *end)?;
                t.selectors = vec![Selector::Time {
                    track: track.clone(),
                    start: a,
                    end: b,
                    rate: *rate,
                }];
                if name == "Time" {
                    self.jobs.push(Job::Clip(vec![t], None));
                } else {
                    let m = self.source(&t).ok_or("Document closed")?;
                    self.reveal(m, &t)?;
                    self.status = "Interval selected · not kept".into();
                }
            },
            "Tag" if !value.trim().is_empty() => self.jobs.push(Job::Tag(t, value.into())),
            "Note" if !value.trim().is_empty() => self.jobs.push(Job::Note(t, value.into())),
            "Range" | "Highlight" => {
                let text = self
                    .maps
                    .values()
                    .find_map(|m| m.part(&t))
                    .and_then(|p| p.text.as_deref())
                    .ok_or("Select text")?;
                let mut matches = text.match_indices(value);
                let Some((start, _)) = matches.next().filter(|_| !value.is_empty()) else {
                    return Err("Exact text not found".into());
                };
                if matches.next().is_some() {
                    return Err("Ambiguous passage; include more context".into());
                }
                t.selectors = vec![Selector::Text {
                    unit: "utf8".into(),
                    start: start as u64,
                    end: (start + value.len()) as u64,
                    quote: value.into(),
                    prefix: String::new(),
                    suffix: String::new(),
                }];
                if name == "Range" {
                    let m = self.source(&t).ok_or("Document closed")?;
                    self.reveal(m, &t)?;
                    self.status = "Selected exact range · not kept".into();
                } else {
                    self.jobs.push(Job::Clip(vec![t], None));
                }
            },
            "Crop" | "Share crop" | "Crop + text" | "Crop + parts" => {
                let crop = media::Crop::parse(name, value, &self.ordered)?;
                self.jobs.push(Job::Crop(crop))
            },
            _ => return Err("Enter a value".into()),
        }
        Ok(())
    }
}
