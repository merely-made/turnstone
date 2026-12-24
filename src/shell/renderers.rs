use std::collections::HashMap;

use crate::panes::PaneId;

#[derive(Default)]
pub(crate) struct PaneRenderers {
    pub(crate) dom: cambium::DomHandle,
    pub(crate) native_images: super::native_composition::Images,
    pub(crate) native_masks: super::native_composition::Masks,
    pub(crate) placeholder: HashMap<PaneId, crate::inline_pane::InlinePane>,
    pub(crate) contributed: crate::contributed_surface::ContributedSurfaceSessions,
    pub(crate) roster: HashMap<PaneId, crate::cambium_pane::RosterGrid>,
    pub(crate) gloss: HashMap<PaneId, crate::swatch_pane::SwatchPane>,
    pub(crate) trail: HashMap<PaneId, crate::trail_pane::TrailPane>,
    pub(crate) inspector: HashMap<PaneId, crate::inspector_pane::InspectorPane>,
    pub(crate) workbench: HashMap<PaneId, crate::workbench_pane::WorkbenchPane>,
    pub(crate) settings: HashMap<PaneId, crate::settings_pane::SettingsPane>,
    pub(crate) arrange: HashMap<PaneId, crate::arrange_pane::ArrangePane>,
    pub(crate) publish: HashMap<PaneId, crate::publish_pane::PublishPane>,
    pub(crate) shared_knot: HashMap<PaneId, crate::share_reader_pane::SharedKnotPane>,
    pub(crate) device_receipts: HashMap<PaneId, crate::device_receipts_pane::DeviceReceiptsPane>,
    pub(crate) frozen_projection:
        HashMap<PaneId, crate::frozen_projection_pane::FrozenProjectionPane>,
    pub(crate) transcript: HashMap<PaneId, crate::transcript_pane::TranscriptPane>,
    pub(crate) overmap: HashMap<PaneId, crate::swatch_pane::SwatchPane>,
}

impl PaneRenderers {
    pub(crate) fn refresh_inline_paint(
        &mut self,
        pane: PaneId,
        width: u32,
        height: u32,
        scale: f32,
    ) {
        macro_rules! find { ($($map:ident),+) => { $(if let Some(view)=self.$map.get_mut(&pane) { view.scene(width, height, scale); return; })+ }; }
        find!(
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
    }
    pub(crate) fn blur_inline(&mut self, pane: PaneId) {
        macro_rules! find { ($($map:ident),+) => { $(if let Some(view)=self.$map.get_mut(&pane) { view.blur_inline(); return; })+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
    }
    pub(crate) fn inline_accepts_text(&self, pane: PaneId) -> bool {
        macro_rules! find { ($($map:ident),+) => { $(if let Some(view)=self.$map.get(&pane) { return view.inline_accepts_text(); })+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        false
    }
    pub(crate) fn pane_field_holds_lines(&self, pane: PaneId) -> bool {
        match (self.inline_mount(pane), self.inline_focus(pane)) {
            (Some(mount), Some(field)) => {
                crate::ui::field_holds_lines(&mount.dom().borrow(), field)
            },
            _ => self
                .contributed
                .get(pane)
                .is_some_and(|view| view.field_holds_lines()),
        }
    }
    pub(crate) fn inline_cursor_area(&self, pane: PaneId) -> Option<(f32, f32, f32, f32)> {
        macro_rules! find { ($($map:ident),+) => { $(if let Some(view)=self.$map.get(&pane) { return view.inline_cursor_area(); })+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        None
    }
    pub(crate) fn inline_focus(&self, pane: PaneId) -> Option<genet_scripted_dom::NodeId> {
        macro_rules! find { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get(&pane) { return view.inline_focus(); }
        )+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        None
    }
    pub(crate) fn reveal_inline_focus(&mut self, pane: PaneId) {
        macro_rules! find { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get_mut(&pane) { return view.reveal_focus(); }
        )+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
    }
    pub(crate) fn focus_inline(&mut self, pane: PaneId, node: genet_scripted_dom::NodeId) -> bool {
        macro_rules! find { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get_mut(&pane) { return view.focus_inline(node); }
        )+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        false
    }
    pub(crate) fn inline_selector(
        &self,
        pane: PaneId,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        macro_rules! find { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get(&pane) { return view.inline_selector(selector); }
        )+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        Ok(None)
    }
    pub(crate) fn owner_roots(&self) -> Vec<genet_scripted_dom::NodeId> {
        let mut roots = Vec::new();
        macro_rules! roots { ($($map:ident),+) => { $(
            roots.extend(self.$map.values().filter_map(|view| view.inline_mount().map(|m| m.node())));
        )+ }; }
        roots!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        roots
    }
    pub(crate) fn inline_mount(&self, pane: PaneId) -> Option<cambium::RetainedMount> {
        macro_rules! find { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get(&pane) {
                if let Some(mount) = view.inline_mount() { return Some(mount); }
            }
        )+ }; }
        find!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
        None
    }
    pub(crate) fn bind_inline(&mut self, pane: PaneId, layout: &crate::ui::InlineLayoutHandle) {
        macro_rules! bind { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get_mut(&pane) { view.bind_inline(layout); return; }
        )+ }; }
        bind!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
    }
    pub(crate) fn unbind_inline(&mut self, pane: PaneId) {
        macro_rules! unbind { ($($map:ident),+) => { $(
            if let Some(view) = self.$map.get_mut(&pane) { view.unbind_inline(); return; }
        )+ }; }
        unbind!(
            placeholder,
            roster,
            gloss,
            overmap,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            transcript
        );
    }
    pub(crate) fn evict(&mut self, pane: PaneId) {
        let Self {
            dom: _,
            native_images: _,
            native_masks: _,
            placeholder,
            contributed,
            roster,
            gloss,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            device_receipts,
            frozen_projection,
            overmap,
            transcript,
        } = self;
        contributed.remove(pane);
        placeholder.remove(&pane);
        roster.remove(&pane);
        gloss.remove(&pane);
        trail.remove(&pane);
        inspector.remove(&pane);
        workbench.remove(&pane);
        settings.remove(&pane);
        arrange.remove(&pane);
        publish.remove(&pane);
        shared_knot.remove(&pane);
        device_receipts.remove(&pane);
        frozen_projection.remove(&pane);
        overmap.remove(&pane);
        transcript.remove(&pane);
    }

    pub(crate) fn scroll_pane(
        &mut self,
        pane: PaneId,
        local: (f32, f32),
        dx: f32,
        dy: f32,
    ) -> bool {
        if self
            .gloss
            .get_mut(&pane)
            .is_some_and(|view| view.scroll_inspection_at(local, dy))
        {
            return true;
        }
        macro_rules! deliver {
            ($($map:ident),+ $(,)?) => {
                $(if let Some(view) = self.$map.get_mut(&pane) {
                    view.scroll_by(dx, dy);
                    return true;
                })+
            };
        }
        deliver!(
            device_receipts,
            frozen_projection,
            roster,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            transcript,
        );
        false
    }

    pub(crate) fn any_bars_visible(&mut self) -> bool {
        if self.contributed.any_bars_visible() {
            return true;
        }
        macro_rules! visible {
            ($($map:ident),+ $(,)?) => {
                $(if self.$map.values_mut().any(|view| view.bars_visible()) {
                    return true;
                })+
            };
        }
        visible!(
            device_receipts,
            frozen_projection,
            roster,
            trail,
            inspector,
            workbench,
            settings,
            arrange,
            publish,
            shared_knot,
            transcript,
        );
        false
    }

    pub(crate) fn bars_visible_in(&mut self, surfaces: &[crate::surface::Surface]) -> bool {
        surfaces.iter().any(|surface| {
            let crate::surface::SurfaceKind::Pane(pane) = surface.kind else {
                return false;
            };
            if let Some(view) = self.contributed.get_mut(pane) {
                return view.bars_visible();
            }
            macro_rules! visible { ($($map:ident),+ $(,)?) => { $(
                if let Some(view) = self.$map.get_mut(&pane) { return view.bars_visible(); }
            )+ }; }
            visible!(
                device_receipts,
                frozen_projection,
                roster,
                trail,
                inspector,
                workbench,
                settings,
                arrange,
                publish,
                shared_knot,
                transcript
            );
            false
        })
    }

    #[cfg(test)]
    pub(crate) fn retained(&self) -> usize {
        self.contributed.len()
            + self.placeholder.len()
            + self.roster.len()
            + self.gloss.len()
            + self.trail.len()
            + self.inspector.len()
            + self.workbench.len()
            + self.settings.len()
            + self.publish.len()
            + self.shared_knot.len()
            + self.device_receipts.len()
            + self.frozen_projection.len()
            + self.overmap.len()
            + self.transcript.len()
    }
}

#[cfg(test)]
#[path = "renderers/tests.rs"]
mod tests;
