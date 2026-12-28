//! Inert selection reader. It belongs only to this Map appearance. It never
//! installs a new page, requests content or controls a media player.
use super::*;
use commands::selector_label;

mod paint;
#[cfg(test)]
mod tests;

const BACK: &str = "Back to Map";
const PRIOR: &str = "Previous page";
const NEXT: &str = "Next page";

pub(super) struct Selection {
    member: Uuid,
    target: Target,
    heading: String,
    contents: String,
    visual: Option<Visual>,
    start: usize,
    next: usize,
    previous: Vec<usize>,
}

enum Visual {
    Image(u64, netrender::ImageData),
    Interval { left: f32, right: f32 },
}

/// The retained-session API can find text or scroll a CSS rectangle. It
/// cannot focus a particular spreadsheet cell, set a playhead or isolate a
/// pixel crop. Finding a coincidentally equal string isn't a substitute.
pub fn native_reveal_candidate(doc: &Reading, target: &Target) -> bool {
    doc.parts
        .iter()
        .find(|p| p.id == target.part)
        .is_some_and(|p| {
            !p.kind.starts_with("table.")
                && p.kind != "raster"
                && !target
                    .selectors
                    .iter()
                    .chain(&p.selectors)
                    .any(|s| matches!(s, Selector::Time { .. }))
                && target
                    .selectors
                    .iter()
                    .all(|s| matches!(s, Selector::Text { .. }))
        })
}

fn raster(bytes: &[u8], limit: u64, rect: Option<[u32; 4]>) -> Result<Visual, String> {
    let (pixels, _) = media::raster(bytes, rect, limit)?;
    let key = u64::from_le_bytes(blake3::hash(&pixels).as_bytes()[..8].try_into().unwrap());
    let rgba = image::load_from_memory_with_format(&pixels, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?
        .into_rgba8();
    Ok(Visual::Image(
        key,
        netrender::ImageData::from_bytes(rgba.width(), rgba.height(), rgba.into_raw()),
    ))
}

fn interval(
    part: &chirograph::document::Part,
    t: &Target,
) -> Result<Option<(String, Visual)>, String> {
    let Some(
        full @ Selector::Time {
            track,
            start: min,
            end: max,
            rate,
        },
    ) = part
        .selectors
        .iter()
        .find(|s| matches!(s, Selector::Time { .. }))
    else {
        return Ok(None);
    };
    let selected = match t.selectors.as_slice() {
        [] => full,
        [one] => one,
        _ => return Err("Select one interval".into()),
    };
    let Selector::Time {
        track: selected_track,
        start,
        end,
        rate: unit,
    } = selected
    else {
        return Err("This isn't a track interval".into());
    };
    if selected_track != track
        || unit != rate
        || *rate == 0
        || start >= end
        || start < min
        || end > max
    {
        return Err("Interval outside the held track".into());
    }
    let project = |at: u64| (at - min) as f32 / (max - min) as f32;
    Ok(Some((
        format!(
            "Track {track} · ticks [{start}, {end}) at {rate}/s\n{:.6}–{:.6} s · playback not started",
            *start as f64 / *rate as f64,
            *end as f64 / *rate as f64
        ),
        Visual::Interval {
            left: project(*start),
            right: project(*end),
        },
    )))
}

impl Selection {
    fn new(
        member: Uuid,
        doc: &Reading,
        target: &Target,
        image_bytes: impl FnOnce() -> Result<(Vec<u8>, u64), String>,
    ) -> Result<Self, String> {
        if !doc.contains(target) {
            return Err("Selection changed · refresh Parts".into());
        }
        let part = doc
            .parts
            .iter()
            .find(|p| p.id == target.part)
            .ok_or("Missing part")?;
        let mut heading = format!("{} · {}", part.kind, target.part);
        if !target.inclusion.is_empty() {
            heading.push_str(" · This use: ");
            heading.push_str(&target.inclusion.join(" / "));
        }
        let (contents, visual) = if let Some((text, range)) = interval(part, target)? {
            (text, Some(range))
        } else if part.kind == "raster"
            || part
                .selectors
                .iter()
                .any(|s| matches!(s, Selector::Region{space,..} if space=="image-pixels"))
        {
            let (bytes, limit) = image_bytes()?;
            let supplied_region = part
                .selectors
                .iter()
                .find(|s| matches!(s,Selector::Region{space,..} if space=="image-pixels"));
            let rect = match if target.selectors.is_empty() {
                supplied_region.map_or(&[][..], std::slice::from_ref)
            } else {
                target.selectors.as_slice()
            } {
                [] => None,
                [
                    Selector::Region {
                        space,
                        x,
                        y,
                        width,
                        height,
                    },
                ] if space == "image-pixels" => {
                    let bad = "Selection outside the held image";
                    Some([
                        u32::try_from(*x).map_err(|_| bad)?,
                        u32::try_from(*y).map_err(|_| bad)?,
                        u32::try_from(*width).map_err(|_| bad)?,
                        u32::try_from(*height).map_err(|_| bad)?,
                    ])
                },
                _ => return Err("This region has no independently held pixels".into()),
            };
            let visual = raster(&bytes, limit, rect)?;
            let Visual::Image(_, image) = &visual else {
                unreachable!()
            };
            let [x, y, ..] = rect.unwrap_or_default();
            (
                format!("{} × {} pixels · at {x}, {y}", image.width, image.height),
                Some(visual),
            )
        } else {
            let text = selected_text(doc, target)?;
            let mut labels = target
                .selectors
                .iter()
                .map(selector_label)
                .collect::<Vec<_>>();
            if part.kind.starts_with("table.") || part.kind.starts_with("pdf.") {
                labels.extend(part.selectors.iter().map(selector_label));
            }
            if !labels.is_empty() {
                heading.push_str(" · ");
                heading.push_str(&labels.join(" · "));
            }
            (text, None)
        };
        Ok(Self {
            member,
            target: target.clone(),
            heading,
            contents,
            visual,
            start: 0,
            next: 0,
            previous: vec![],
        })
    }

    fn advance(&mut self, forward: bool) {
        if forward {
            if self.next > self.start && self.next < self.contents.len() {
                self.previous.push(self.start);
                self.start = self.next;
            }
        } else if let Some(start) = self.previous.pop() {
            self.start = start;
        }
    }
}

impl Views {
    pub fn reading_selection(&self, pane: PaneId) -> bool {
        self.panes
            .get(&pane)
            .is_some_and(|v| v.selection_reader.is_some())
    }

    pub fn scroll_selection(&mut self, pane: PaneId, dy: f32) -> bool {
        let Some(view) = self
            .panes
            .get_mut(&pane)
            .filter(|v| v.selection_reader.is_some())
        else {
            return false;
        };
        if dy != 0. {
            view.read_command(if dy > 0. { NEXT } else { PRIOR });
        }
        true
    }
}

impl View {
    pub fn show_selection(
        &mut self,
        member: Uuid,
        target: &Target,
        image_bytes: impl FnOnce() -> Result<(Vec<u8>, u64), String>,
    ) -> Result<(), String> {
        let map = self.maps.get(&member).ok_or("Expand the source first")?;
        let selected = Selection::new(member, map.reading(), target, image_bytes)?;
        self.status = format!("Read selection · {}", selected.heading);
        self.selection_reader = Some(selected);
        self.input = None;
        self.generation += 1;
        self.buttons.clear();
        self.drag = None;
        Ok(())
    }

    pub(super) fn retire_selection(&mut self, member: Uuid) {
        if self
            .selection_reader
            .as_ref()
            .is_some_and(|s| s.member == member)
        {
            self.selection_reader = None;
            self.status.clear();
        }
    }

    pub(super) fn read_command(&mut self, cmd: &str) {
        let Some(reader) = self.selection_reader.as_mut() else {
            return;
        };
        match cmd {
            NEXT | PRIOR => reader.advance(cmd == NEXT),
            BACK => {
                self.status = format!("Back on Map · {}", reader.target.part);
                self.selection_reader = None;
            },
            _ => return,
        }
        self.generation += 1;
        self.buttons.clear();
        self.drag = None;
    }
    pub(super) fn read_key(&mut self, key: &str) -> bool {
        if self.selection_reader.is_none() {
            return false;
        }
        match key {
            "Escape" | "Backspace" | "Enter" => self.read_command(BACK),
            "Down" | "PageDown" | " " => self.read_command(NEXT),
            "Up" | "PageUp" => self.read_command(PRIOR),
            _ => {},
        }
        true
    }
}
