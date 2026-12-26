use super::{NodeDocuments, Shell, content_pool::HostPlacement, hosted_recovery::is_hosted_engine};
use crate::action::Update;
use crate::app::App;
use crate::content::NodeContent;
use crate::panes::{PaneContent, PaneId};
use crate::reading_view::ReadTarget;
use crate::surface::{SurfaceId, SurfaceKind};
use std::collections::HashMap;
use uuid::Uuid;

pub(super) struct SurfaceOwner {
    pub member: Uuid,
    pub session: Uuid,
    pub profile: Uuid,
}

impl SurfaceOwner {
    pub(super) fn member(member: Uuid) -> Self {
        Self {
            member,
            session: member,
            profile: member,
        }
    }

    fn view(member: Uuid, view: Uuid) -> Self {
        Self {
            member,
            session: view,
            profile: member,
        }
    }
}

fn torn_out(app: &App, pane: PaneId, member: Uuid) -> Option<ReadTarget> {
    app.reading
        .active
        .get(&pane)
        .copied()
        .filter(|target| target.detached && target.member == member)
}

pub(super) fn has_showing(app: &App, contents: &NodeDocuments, target: ReadTarget) -> bool {
    app.is_source(target) || contents.contains_key(&target.member)
}

pub(super) fn tile_has_showing(
    app: &App,
    contents: &NodeDocuments,
    pane: PaneId,
    member: Uuid,
) -> bool {
    contents.contains_key(&member)
        || torn_out(app, pane, member).is_some_and(|target| app.is_source(target))
}

pub(super) fn live_appearances(app: &App) -> HashMap<SurfaceId, (Uuid, Uuid)> {
    let mut visible = HashMap::new();
    for (pane, kind, _) in app.frisket.iter_leaves().chain(
        app.lenses
            .iter()
            .flatten()
            .flat_map(|space| space.iter_leaves()),
    ) {
        let window = app.pane_window_slot(pane) as u64;
        let mut add = |target: ReadTarget| {
            if let Some(view) = target.view
                && (app.is_source(target) || app.node_uses_web_surface(target.member))
            {
                visible.insert(target.appearance(window), (target.member, view));
            }
        };
        match kind {
            PaneContent::Workbench => {
                let Some(workbench) = app.workbench_for_pane(pane) else {
                    continue;
                };
                for slot in workbench.slot_views() {
                    if let Some(&view) = slot.members.get(slot.active)
                        && workbench.document_for_view(view) != view
                    {
                        add(app.read_target(pane, view));
                    }
                }
            },
            PaneContent::Tile(member) => {
                if let Some(target) = torn_out(app, pane, *member) {
                    add(target);
                }
            },
            _ => {},
        }
    }
    visible
}

impl Shell {
    pub(super) fn sync_live_views(&mut self, placements: &[HostPlacement]) {
        let closed: Vec<_> = self
            .app
            .content
            .live_views
            .iter()
            .filter_map(|(&view, page)| {
                let wanted = self.app.reading.sources.contains(&view)
                    || self.app.node_uses_web_surface(page.member);
                (!wanted || !self.app.live_view_open(page.member, view)).then_some(view)
            })
            .collect();
        for view in closed {
            self.close_node_content(view);
            self.app.invalidate_document_find_for(view);
            self.app.content.forget_node(view);
            self.app.content.live_views.remove(&view);
        }
        if !self.app.content.source_copies.is_empty() {
            let sources = &self.app.reading.sources;
            let content = &mut self.app.content;
            let shown: std::collections::HashSet<_> = content
                .live_views
                .iter()
                .filter(|(view, _)| sources.contains(view))
                .map(|(_, page)| page.member)
                .collect();
            content
                .source_copies
                .retain(|member, _| shown.contains(member));
        }

        let views = live_appearances(&self.app);
        self.content_sessions.visible_views.clear();
        for host in placements {
            let Some(&(member, view)) = views.get(&host.surface.id) else {
                continue;
            };
            if host.surface.kind != SurfaceKind::Content(member) {
                continue;
            }
            self.content_sessions
                .visible_views
                .insert(host.surface.id, view);
            if self.app.reading.sources.contains(&view) {
                let scale = host.scale_factor;
                let side = |length: f32| (length / scale).round().max(1.0) as u32;
                self.sync_source_view(
                    member,
                    view,
                    (side(host.surface.rect.w), side(host.surface.rect.h)),
                );
                continue;
            }
            if self.content_sessions.contains_key(&view)
                || self
                    .app
                    .content
                    .get(view)
                    .is_some_and(|state| *state == NodeContent::Requested || state.did_not_open())
                || !self.app.live_view_open(member, view)
            {
                continue;
            }
            let Some(route) = self
                .content_sessions
                .get(&member)
                .map(|content| content.route().clone())
                .filter(|route| is_hosted_engine(&route.decision.engine_id))
            else {
                continue;
            };
            let Some(page) = self.app.live_start(member, view) else {
                continue;
            };
            if !self.app.reading.pages.contains(view) {
                self.app.restore_live_document(view, member, member);
            }
            let url = self
                .app
                .live_restart(member, view)
                .unwrap_or_else(|| page.address.clone());
            self.app.content.live_views.insert(view, page);
            self.app.content.note_requested(view);
            match self.spawn_browser_surface(
                SurfaceOwner::view(member, view),
                &url,
                &route.decision,
                route.source,
            ) {
                Update::ContentSpawned { facts, .. } => {
                    self.app.content.note_live(view, facts);
                    self.app.content.note_surface_started(view);
                },
                Update::ContentFailed { error, .. } => {
                    self.app.content.note_failed(view, error.clone());
                    self.app.refuse_workbench(error);
                },
                _ => unreachable!(),
            }
        }
    }
}
