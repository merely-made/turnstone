use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::ReadingState;
use super::place::{past_first_screen, tall_enough};
use crate::surface::SurfaceId;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingProgress {
    pub member: Uuid,
    pub furthest: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_y: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<tabard::ReadingAnchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub read_at_ms: u64,
}

pub(crate) struct PageSample<'a> {
    pub surface: SurfaceId,
    pub member: Uuid,
    pub address: &'a str,
    pub title: Option<&'a str>,
    pub window_h: f32,
    pub content_h: f32,
    pub scroll_y: f32,
    pub restored: bool,
    pub anchor: Option<&'a tabard::ReadingAnchor>,
    pub at_ms: u64,
}

pub(crate) type SeenPages = HashMap<SurfaceId, (String, f32)>;
pub(crate) type PendingPlaces = BTreeMap<(Uuid, String), f32>;

pub(crate) fn page_address(address: &str) -> &str {
    let address = address.trim();
    address.split_once('#').map_or(address, |(page, _)| page)
}

pub(crate) fn same_page(one: &str, other: &str) -> bool {
    page_address(one) == page_address(other)
}

fn usable(y: f32) -> bool {
    y.is_finite() && y > 0.0
}

pub(super) fn newest(
    progress: &BTreeMap<String, ReadingProgress>,
    room: usize,
) -> BTreeMap<String, ReadingProgress> {
    if progress.len() <= room {
        return progress.clone();
    }
    let mut pages: Vec<_> = progress.iter().collect();
    pages.sort_by_key(|(_, page)| (page.done, std::cmp::Reverse(page.read_at_ms)));
    pages.truncate(room);
    pages
        .into_iter()
        .map(|(address, page)| (address.clone(), page.clone()))
        .collect()
}

pub(super) fn checked(
    mut saved: BTreeMap<String, ReadingProgress>,
    room: usize,
) -> Result<BTreeMap<String, ReadingProgress>, String> {
    for page in saved.values_mut() {
        if !page.furthest.is_finite() {
            return Err("Invalid reading progress".into());
        }
        page.furthest = page.furthest.clamp(0.0, 1.0);
        page.scroll_y = page.scroll_y.filter(|y| usable(*y));
        if let Some(anchor) = &page.anchor {
            anchor.validate()?;
        }
    }
    Ok(newest(&saved, room))
}

impl ReadingState {
    pub fn mark_done(&mut self, address: &str) -> bool {
        let address = page_address(address);
        self.pending_scroll_restore
            .retain(|(_, page), _| page != address);
        match self.progress.get_mut(address) {
            Some(page) if !page.done => {
                page.done = true;
                true
            },
            _ => false,
        }
    }

    pub(crate) fn restore_place(&mut self, member: Uuid, address: &str, y: f32) {
        if usable(y) {
            let place = (member, page_address(address).to_owned());
            self.pending_scroll_restore.insert(place, y);
        }
    }

    pub(crate) fn place_to_restore(
        &self,
        member: Uuid,
        address: &str,
        window_h: f32,
        content_h: f32,
    ) -> Option<f32> {
        let place = (member, page_address(address).to_owned());
        self.pending_scroll_restore
            .get(&place)
            .copied()
            .filter(|y| tall_enough(*y, window_h, content_h))
    }

    pub(crate) fn observe_page(&mut self, page: PageSample<'_>, reopen_threshold: f32) -> bool {
        let address = page_address(page.address);
        if address.is_empty() || page.window_h <= 0.0 || page.content_h <= page.window_h {
            return false;
        }
        let place = (address.to_owned(), page.scroll_y);
        let before = self.seen.insert(page.surface, place);
        let moved = !page.restored
            && page.scroll_y > 0.5
            && before.is_some_and(|(was, y)| was == address && (page.scroll_y - y).abs() > 1.0);
        if moved || page.restored {
            let place = (page.member, address.to_owned());
            self.pending_scroll_restore.remove(&place);
        }
        let known = self.progress.contains_key(address);
        if known && !moved
            || !known && !past_first_screen(page.scroll_y, page.window_h, page.content_h)
        {
            return false;
        }
        let reached = ((page.scroll_y + page.window_h) / page.content_h).clamp(0.0, 1.0);
        let entry = self.progress.entry(address.to_owned()).or_default();
        if entry.done {
            if reached < reopen_threshold {
                entry.done = false;
                entry.furthest = reached;
            }
        } else {
            entry.furthest = entry.furthest.max(reached);
        }
        entry.member = page.member;
        entry.scroll_y = Some(page.scroll_y).filter(|y| usable(*y));
        entry.anchor = page.anchor.cloned();
        if let Some(title) = page.title {
            entry.title = Some(title.to_owned());
        }
        entry.read_at_ms = page.at_ms;
        if self.progress.len() > self.limits.remembered_ids {
            self.progress = newest(&self.progress, self.limits.remembered_ids);
        }
        true
    }
}
