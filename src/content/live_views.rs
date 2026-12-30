mod back_menu;
use crate::action::{ContentControl, Effect};
use crate::app::App;
use crate::observe::AppEvent;
use crate::panes::PaneContent;
use crate::reading_view::ReadTarget;
use kernel::graph::{NodeHistoryProjection, NodeHistoryTransitionKind, SharedNavigationMemory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug)]
pub(crate) struct LiveView {
    pub member: Uuid,
    pub address: String,
    pub scale: Option<f32>,
    pub source: Option<crate::page_source::Stamp>,
}

#[derive(Default)]
pub(crate) struct Lineages {
    owners: BTreeMap<Uuid, Page>,
}

struct Page {
    origin: Uuid,
    current: Uuid,
    history: SharedNavigationMemory,
    projection: std::sync::OnceLock<NodeHistoryProjection>,
    native_back: usize,
    native_forward: usize,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SavedPage {
    origin: Uuid,
    current: Uuid,
    entries: Vec<String>,
    cursor: usize,
}

impl Lineages {
    pub(crate) fn restore(saved: BTreeMap<Uuid, SavedPage>, limit: usize) -> Result<Self, String> {
        if saved.len() > limit {
            return Err("Too many live reading views".into());
        }
        let mut state = Self::default();
        for (view, page) in saved {
            if view.is_nil()
                || page.origin.is_nil()
                || page.current.is_nil()
                || page.cursor >= page.entries.len()
                || page.entries.iter().any(String::is_empty)
            {
                return Err("Invalid live reading cursor".into());
            }
            state.owners.insert(view, Page::restore(view, page));
        }
        Ok(state)
    }

    pub(crate) fn saved(&self) -> BTreeMap<Uuid, SavedPage> {
        self.owners
            .iter()
            .map(|(&view, page)| (view, page.saved(view)))
            .collect()
    }

    pub(crate) fn contains(&self, view: Uuid) -> bool {
        self.owners.contains_key(&view)
    }
}

impl Page {
    fn restore(view: Uuid, saved: SavedPage) -> Self {
        let mut history = SharedNavigationMemory::empty();
        history.seed_linear(view, saved.entries, saved.cursor);
        Self {
            origin: saved.origin,
            current: saved.current,
            history,
            projection: Default::default(),
            native_back: 0,
            native_forward: 0,
        }
    }

    fn projection(&self, view: Uuid) -> &NodeHistoryProjection {
        self.projection
            .get_or_init(|| self.history.projection(view))
    }

    fn saved(&self, view: Uuid) -> SavedPage {
        let projection = self.projection(view);
        SavedPage {
            origin: self.origin,
            current: self.current,
            entries: projection.entries.clone(),
            cursor: projection.current_index,
        }
    }

    fn step(&self, view: Uuid, back: bool) -> Option<(String, String)> {
        let trail = self.projection(view);
        let i = trail.current_index;
        let next = if back {
            i.checked_sub(1)?
        } else {
            i.checked_add(1)?
        };
        Some((
            trail.entries.get(i)?.clone(),
            trail.entries.get(next)?.clone(),
        ))
    }

    fn commit(
        &mut self,
        view: Uuid,
        url: &str,
        current: Uuid,
        step: Option<super::SurfaceTraversal>,
    ) {
        let now = crate::denizen::now_ms();
        if let Some(step) = step
            .as_ref()
            .filter(|s| s.distance > 1 && s.back && s.target == url)
        {
            let trail = self.projection(view);
            if trail.entries.get(trail.current_index) == Some(&step.from)
                && trail
                    .current_index
                    .checked_sub(step.distance)
                    .is_some_and(|i| trail.entries[i] == url)
            {
                for _ in 0..step.distance {
                    self.history.back(view, now);
                }
                // The engine received one Navigate, not N native Backs.
                self.native_back = 0;
                self.native_forward = 0;
                self.current = current;
                self.projection.take();
                return;
            }
        }
        let step = step.filter(|s| {
            s.target == url
                && self
                    .step(view, s.back)
                    .is_some_and(|(from, target)| from == s.from && target == url)
        });
        if let Some(step) = step {
            if step.back {
                self.history.back(view, now);
                if self.native_back > 0 {
                    self.native_back -= 1;
                    self.native_forward += 1;
                } else {
                    self.native_forward = 0;
                }
            } else {
                self.history.forward(view, now);
                if self.native_forward > 0 {
                    self.native_back += 1;
                    self.native_forward -= 1;
                } else {
                    self.native_back = 0;
                }
            }
        } else {
            self.history
                .record_visit(view, url, NodeHistoryTransitionKind::LinkClick, now);
            self.native_back += 1;
            self.native_forward = 0;
        }
        self.projection.take();
        self.current = current;
    }
}

impl App {
    pub(crate) fn live_document(&self, target: ReadTarget) -> Uuid {
        self.reading
            .pages
            .owners
            .get(&target.id())
            .filter(|page| {
                page.origin == target.member
                    && self
                        .content
                        .facts(target.member)
                        .is_none_or(|facts| facts.lane == super::ContentLane::Surface)
            })
            .map_or(target.member, |page| page.current)
    }

    pub(crate) fn restore_live_document(
        &mut self,
        view: Uuid,
        origin: Uuid,
        current: Uuid,
    ) -> Vec<Effect> {
        let Some(graph) = self.graph_runtimes.graph_containing_member(origin) else {
            return Vec::new();
        };
        let Some(canvas) = self.graph_runtimes.canvas(graph) else {
            return Vec::new();
        };
        let Some((_, destination)) = canvas.graph().get_node_by_id(current) else {
            return Vec::new();
        };
        let address = destination.url().to_owned();
        if !crate::shell::web_link(&address) {
            return Vec::new();
        }
        if view != origin {
            self.ensure_live_origin(origin);
        }
        let prior = self
            .reading
            .pages
            .owners
            .get(&view)
            .filter(|page| page.origin == origin);
        if prior.is_some_and(|page| page.current == current)
            || (prior.is_none() && origin == current && origin == view)
        {
            return Vec::new();
        }
        let mut effects = vec![Effect::SaveReadingPreferences, Effect::Redraw];
        if let Some(page) = self
            .reading
            .pages
            .owners
            .get_mut(&view)
            .filter(|page| page.origin == origin)
        {
            let step = [true, false].into_iter().find_map(|back| {
                let (from, target) = page.step(view, back)?;
                (target == address).then_some(super::SurfaceTraversal {
                    distance: 1,
                    from,
                    target,
                    back,
                    request: None,
                })
            });
            page.commit(view, &address, current, step);
            page.native_back = 0;
            page.native_forward = 0;
        } else {
            self.reading.pages.owners.insert(
                view,
                Page::restore(
                    view,
                    SavedPage {
                        origin,
                        current,
                        entries: vec![address.clone()],
                        cursor: 0,
                    },
                ),
            );
        }
        if self.node_uses_web_surface(view) {
            self.content.take_surface_traversal(view);
            effects.extend(self.send_live_control(view, ContentControl::Navigate(address)));
        }
        if let Some(target) = self
            .focused_read_target()
            .filter(|target| target.id() == view)
        {
            self.publish_member_context(target.pane, Some(current));
        }
        effects
    }

    pub(crate) fn live_restart(&mut self, origin: Uuid, view: Uuid) -> Option<String> {
        let page = self
            .reading
            .pages
            .owners
            .get_mut(&view)
            .filter(|page| page.origin == origin)?;
        page.native_back = 0;
        page.native_forward = 0;
        let graph = self.graph_runtimes.graph_containing_member(origin)?;
        let canvas = self.graph_runtimes.canvas(graph)?;
        let (_, current) = canvas.graph().get_node_by_id(page.current)?;
        let address = current.url();
        crate::shell::web_link(address).then(|| address.to_owned())
    }

    pub(crate) fn focused_surface_session(&self, member: Uuid) -> Uuid {
        self.focused_read_target()
            .filter(|target| {
                (self.node_uses_web_surface(target.member) || self.is_source(*target))
                    && (target.member == member || self.live_document(*target) == member)
            })
            .map_or(member, |target| target.id())
    }

    // A surface may arrive after Open. Before its first link changes the
    // address of the original member, retain the showing's existing cursor
    // just as we do for a duplicate. The layout still names the original.
    pub(crate) fn owns_live_navigation(&mut self, view: Uuid) -> bool {
        if !self.node_uses_web_surface(view) {
            return false;
        }
        if !self.reading.pages.contains(view)
            && [false, true]
                .into_iter()
                .any(|forward| self.reading.scope.crossing(forward).is_some())
            && self.frisket.iter_leaves().any(|(pane, content, _)| {
                matches!(content, PaneContent::Workbench)
                    && self
                        .workbench_for_pane(pane)
                        .is_some_and(|w| w.has_tile(view) && w.document_for_view(view) == view)
            })
        {
            self.ensure_live_origin(view);
        }
        self.reading.pages.contains(view)
    }

    fn ensure_live_origin(&mut self, origin: Uuid) {
        if self.reading.pages.contains(origin) {
            return;
        }
        let Some(canvas) = self
            .graph_runtimes
            .graph_containing_member(origin)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
        else {
            return;
        };
        let Some((key, node)) = canvas.graph().get_node_by_id(origin) else {
            return;
        };
        let path = canvas.graph().node_history_projection(key);
        let (entries, cursor) = if path
            .entries
            .get(path.current_index)
            .is_some_and(|entry| entry == node.url())
        {
            (path.entries, path.current_index)
        } else {
            (vec![node.url().to_owned()], 0)
        };
        let page = Page::restore(
            origin,
            SavedPage {
                origin,
                current: origin,
                entries,
                cursor,
            },
        );
        self.reading.pages.owners.insert(origin, page);
    }

    pub(crate) fn retain_surface_start(&mut self, source: ReadTarget, view: Uuid) {
        if !self.node_uses_web_surface(source.member) {
            return;
        }
        let Some(page) = self.live_start(source.member, source.id()) else {
            return;
        };
        self.ensure_live_origin(source.member);
        let owner = source
            .view
            .filter(|view| self.reading.pages.contains(*view))
            .unwrap_or(source.member);
        let Some(prior) = self.reading.pages.owners.get(&owner) else {
            return;
        };
        let next = Page::restore(view, prior.saved(owner));
        self.reading.pages.owners.insert(view, next);
        self.content.live_views.insert(view, page);
    }

    pub(crate) fn live_start(&self, member: Uuid, source: Uuid) -> Option<LiveView> {
        let graph = self.graph_runtimes.graph_containing_member(member)?;
        let canvas = self.graph_runtimes.canvas(graph)?;
        let current = self
            .reading
            .pages
            .owners
            .get(&source)
            .filter(|page| page.origin == member)
            .map_or(member, |page| page.current);
        let (_, node) = canvas.graph().get_node_by_id(current)?;
        let prior = self
            .content
            .live_views
            .get(&source)
            .filter(|page| page.member == member);
        Some(LiveView {
            member,
            address: node.url().to_owned(),
            scale: prior.map_or_else(
                || self.browser.get(member).and_then(|b| b.page_scale),
                |page| page.scale,
            ),
            source: None,
        })
    }

    pub(crate) fn live_view_open(&self, member: Uuid, view: Uuid) -> bool {
        if self.graph_runtimes.graph_containing_member(view).is_some() {
            return false;
        }
        self.forme_runtimes.iter().any(|runtime| {
            let workbench = &runtime.workbench;
            workbench.document_for_view(view) == member && workbench.has_tile(view)
        }) || self.reading.active.values().any(|target| {
            target.detached
                && target.member == member
                && target.view == Some(view)
                && self.pane_content(target.pane) == Some(&PaneContent::Tile(member))
        })
    }

    pub(crate) fn live_can_step(&self, view: Uuid, back: bool) -> Option<bool> {
        let page = self.reading.pages.owners.get(&view)?;
        let projection = page.projection(view);
        let can_step = if back {
            projection.current_index > 0
        } else {
            projection.current_index + 1 < projection.entries.len()
        };
        Some(!self.content.surface_traversal_pending(view) && can_step)
    }

    pub(crate) fn live_step(&mut self, view: Uuid, back: bool) -> Vec<Effect> {
        let Some(page) = self.reading.pages.owners.get(&view) else {
            return Vec::new();
        };
        let Some((from, target)) = page
            .step(view, back)
            .filter(|_| !self.content.surface_traversal_pending(view))
        else {
            return vec![Effect::Redraw];
        };
        let control = match back {
            true if page.native_back > 0 => ContentControl::Back,
            false if page.native_forward > 0 => ContentControl::Forward,
            _ if crate::shell::web_link(&target) => ContentControl::Navigate(target.clone()),
            _ => return vec![Effect::Redraw],
        };
        self.content
            .begin_surface_traversal(view, from, target, back);
        self.send_live_control(view, control)
    }

    pub(crate) fn step_closed_page(&mut self, view: Uuid, back: bool) -> Option<Vec<Effect>> {
        let (from, target) = self.reading.pages.owners.get(&view)?.step(view, back)?;
        self.content
            .begin_surface_traversal(view, from, target.clone(), back);
        Some(self.commit_live_page(view, target))
    }

    pub(crate) fn missing_native_step(&mut self, view: Uuid, back: bool) -> Option<String> {
        let page = self.reading.pages.owners.get_mut(&view)?;
        let step = self.content.surface_traversals.get(&view)?;
        if step.back != back || !crate::shell::web_link(&step.target) {
            return None;
        }
        page.native_back = 0;
        page.native_forward = 0;
        Some(step.target.clone())
    }

    pub(crate) fn send_live_control(&mut self, view: Uuid, control: ContentControl) -> Vec<Effect> {
        self.content.note_surface_started(view);
        let mut effects = self.invalidate_document_find_for(view);
        effects.push(Effect::ControlContent {
            node: view,
            control,
        });
        effects.push(Effect::Redraw);
        effects
    }

    pub(crate) fn commit_live_page(&mut self, view: Uuid, url: String) -> Vec<Effect> {
        let Some(page) = self.reading.pages.owners.get_mut(&view) else {
            return Vec::new();
        };
        let Some(graph) = self.graph_runtimes.graph_containing_member(page.origin) else {
            return Vec::new();
        };
        let Some(canvas) = self.graph_runtimes.canvas_mut(graph) else {
            return Vec::new();
        };
        if canvas
            .graph()
            .get_node_by_id(page.current)
            .is_some_and(|(_, node)| node.url() == url)
        {
            return Vec::new();
        }
        let current = if let Some((_, node)) = canvas.graph().get_node_by_url(&url) {
            node.id
        } else {
            let selected = canvas.selected_members();
            let target = canvas.follow_link(page.current, &url, false);
            canvas.set_selected_members(&selected);
            let Some(member) = target else {
                return Vec::new();
            };
            member
        };
        let step = self.content.take_surface_traversal(view);
        page.commit(view, &url, current, step);
        if let Some(target) = self
            .focused_read_target()
            .filter(|target| target.id() == view)
        {
            self.publish_member_context(target.pane, Some(current));
        }
        self.note(AppEvent::ContentNavigated { node: current, url });
        let mut effects = self.invalidate_document_find_for(view);
        effects.extend([
            Effect::SaveSession,
            Effect::SaveReadingPreferences,
            Effect::Redraw,
        ]);
        if let Some(save) = self.graph_snapshot_save_effect(graph) {
            effects.push(save);
        }
        effects
    }

    pub(crate) fn surface_document(&self, view: Uuid) -> Uuid {
        self.reading
            .pages
            .owners
            .get(&view)
            .map_or(view, |page| page.current)
    }
}

#[cfg(test)]
mod tests;
