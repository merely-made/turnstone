use super::*;
impl View {
    pub(super) fn command(&mut self, id: Uuid, cmd: &'static str) {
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
                self.active = self.visible.last().copied();
                self.current = None;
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
                    self.status = format!(
                        "{} · {} · {} · {:?} · {} / {} · {:?}",
                        if t.inclusion.is_empty() {
                            "Part"
                        } else {
                            "This use"
                        },
                        p.kind,
                        p.id,
                        p.roles,
                        t.edition.resource,
                        t.edition.revision,
                        p.actions
                    );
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
            "Source" => self.jobs.push(Job::Return(id)),
            "Find" | "Highlight" | "Range" | "Tag" | "Note" | "Crop" | "Time" => {
                self.input = Some((cmd, String::new()))
            },
            _ => self.status = "Select a part first".into(),
        }
    }
    pub(super) fn submit(&mut self, name: &str, value: &str) -> Result<(), String> {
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
            "Time" => {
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
                let ticks = |ms: u64| {
                    ms.checked_mul(*rate)
                        .map(|n| n / 1000)
                        .ok_or("Interval overflow")
                };
                let (a, b) = (ticks(a)?, ticks(b)?);
                if a >= b || b > *end {
                    return Err("Outside track".into());
                }
                t.selectors = vec![Selector::Time {
                    track: track.clone(),
                    start: a,
                    end: b,
                    rate: *rate,
                }];
                self.jobs.push(Job::Clip(vec![t], None));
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
            "Crop" => {
                let rect = if value.trim().is_empty() {
                    None
                } else {
                    let numbers = value
                        .split_whitespace()
                        .map(str::parse)
                        .collect::<Result<Vec<u32>, _>>()
                        .map_err(|_| "Use x y width height")?;
                    Some(numbers.try_into().map_err(|_| "Use x y width height")?)
                };
                self.jobs.push(Job::Crop(t, rect))
            },
            _ => return Err("Enter a value".into()),
        }
        Ok(())
    }
}
