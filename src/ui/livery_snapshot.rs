use cambium::reactive_diagnostics::DiagnosticKind;
use cambium_rootstock::{Interaction, LayoutUpdate, OwnedLayout, PaintPlanes, WindowDom};
use layout_dom_api::DomMutation;

use super::*;

pub(super) struct LiverySnapshot {
    layout: OwnedLayout,
    root: DomNodeId,
    sheet: String,
    size: (u32, u32),
    content_extent: (f32, f32),
    interaction: Interaction,
    #[cfg(test)]
    defer_check: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Refresh {
    Unchanged,
    Kept,
    StartedOver,
}

#[cfg(test)]
thread_local! {
    static LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn count_layouts<R>(work: impl FnOnce() -> R) -> (R, usize) {
    LAYOUTS.with(|count| count.set(0));
    let result = work();
    (result, LAYOUTS.with(std::cell::Cell::get))
}

// Only the scale replay defers its independent rebuild until the timer has
// stopped. Every measured frame still has its styles and geometry checked.
#[cfg(test)]
impl RetainedLayout {
    pub(crate) fn defer_roster_check(&mut self) {
        let snapshot = self.snapshot.as_mut().expect("warm roster");
        assert!(!std::mem::replace(&mut snapshot.defer_check, true));
    }

    pub(crate) fn verify_roster_frame(&mut self, dom: &ScriptedDom) -> LayoutUpdate {
        let snapshot = self.snapshot.as_mut().expect("warm roster");
        assert!(std::mem::take(&mut snapshot.defer_check));
        snapshot.assert_matches_a_fresh_layout(&WindowDom::new(dom, snapshot.root));
        snapshot.layout.last_update()
    }
}

struct WorkUnderWay;

impl Drop for WorkUnderWay {
    fn drop(&mut self) {
        if std::thread::panicking() {
            crate::reactive_render::completed(DiagnosticKind::RendererWorkFailed);
        }
    }
}

fn lay_out(dom: &WindowDom<'_>, sheet: &str, (w, h): (u32, u32)) -> OwnedLayout {
    OwnedLayout::new(dom, &[sheet], w as f32, h as f32, &[], &HashMap::new())
}

fn report(dom: &WindowDom<'_>, work: LayoutUpdate) {
    #[cfg(test)]
    LAYOUTS.with(|count| count.set(count.get() + 1));
    crate::reactive_render::completed(DiagnosticKind::RendererStyleCompleted);
    crate::reactive_render::completed(DiagnosticKind::RendererLayoutCompleted);
    tracing::debug!(
        target: "turnstone::layout",
        style_ms = work.style_us as f64 / 1000.0,
        layout_ms = work.layout_us as f64 / 1000.0,
        nodes = {
            let mut nodes = 0_usize;
            walk_dom(dom, dom.document(), &mut |_| nodes += 1);
            nodes
        },
        kept = work.retained,
        restyled = work.restyled_elements,
        laid_out = work.laid_out_fragments,
        "interface laid out"
    );
}

impl LiverySnapshot {
    pub(super) fn new(dom: &WindowDom<'_>, sheet: &str, size: (u32, u32)) -> Self {
        let _under_way = WorkUnderWay;
        let layout = lay_out(dom, sheet, size);
        report(dom, layout.last_update());
        Self {
            content_extent: content_extent(dom, layout.fragments()),
            layout,
            root: dom.document(),
            sheet: sheet.to_owned(),
            size,
            interaction: Interaction::default(),
            #[cfg(test)]
            defer_check: false,
        }
    }

    pub(super) fn refresh(
        held: &mut Option<Self>,
        changes: &mut Changes,
        dom: &WindowDom<'_>,
        sheet: &str,
        size: (u32, u32),
    ) -> Refresh {
        changes.note(dom.dom());
        let changes = changes.take(dom);
        match held {
            Some(held) if held.root == dom.document() => {
                held.update(dom, sheet, size, changes.as_deref())
            },
            _ => {
                *held = Some(Self::new(dom, sheet, size));
                Refresh::StartedOver
            },
        }
    }

    fn update(
        &mut self,
        dom: &WindowDom<'_>,
        sheet: &str,
        size: (u32, u32),
        changes: Option<&[DomMutation<DomNodeId>]>,
    ) -> Refresh {
        let new_sheet = self.sheet != sheet;
        if changes.is_some_and(<[_]>::is_empty) && !new_sheet && self.size == size {
            return Refresh::Unchanged;
        }
        let _under_way = WorkUnderWay;
        if new_sheet {
            self.layout.replace_sheets(&[sheet]);
            self.sheet = sheet.to_owned();
        }
        self.size = size;
        let work = self
            .layout
            .update(dom, (size.0 as f32, size.1 as f32), changes);
        report(dom, work);
        self.content_extent = content_extent(dom, self.layout.fragments());
        #[cfg(test)]
        if !self.defer_check {
            self.assert_matches_a_fresh_layout(dom);
        }
        if work.retained {
            Refresh::Kept
        } else {
            Refresh::StartedOver
        }
    }

    pub(super) fn interact(&mut self, dom: &WindowDom<'_>, interaction: Interaction) -> bool {
        if self.interaction == interaction {
            return false;
        }
        self.interaction = interaction;
        let _under_way = WorkUnderWay;
        if !self.layout.interact(dom, interaction) {
            return false;
        }
        report(dom, self.layout.last_update());
        self.content_extent = content_extent(dom, self.layout.fragments());
        #[cfg(test)]
        self.assert_matches_a_fresh_layout(dom);
        true
    }

    #[cfg(test)]
    fn assert_matches_a_fresh_layout(&self, dom: &WindowDom<'_>) {
        let mut fresh = lay_out(dom, &self.sheet, self.size);
        fresh.interact(dom, self.interaction);
        assert!(
            self.layout.styles() == fresh.styles(),
            "kept styles differ from a fresh layout"
        );
        walk_dom(dom, dom.document(), &mut |node| {
            assert_eq!(
                self.layout.painted_rect(dom, node),
                fresh.painted_rect(dom, node),
                "kept place of {node:?} differs from a fresh layout"
            );
        });
    }

    pub(super) fn sheet(&self) -> &str {
        &self.sheet
    }

    pub(super) fn styles(&self) -> &StylePlane<DomNodeId> {
        self.layout.styles()
    }

    pub(super) fn fragments(&self) -> &LiveryLayout<DomNodeId> {
        self.layout.fragments()
    }

    pub(super) fn content_extent(&self) -> (f32, f32) {
        self.content_extent
    }

    pub(super) fn paint_planes(&mut self) -> PaintPlanes<'_> {
        self.layout.paint_planes()
    }
}
