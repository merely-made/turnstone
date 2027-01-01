use super::*;
use genet_scripted_dom::NodeId;
use layout_dom_api::{LocalName, Namespace};

pub(super) struct Drag {
    key: String,
    at: (f32, f32),
    size: (u32, u32),
    revision: u64,
}

impl SettingsPane {
    pub(super) fn result_attr(&self, node: NodeId, name: &str) -> Option<String> {
        let dom = self.dom.borrow();
        std::iter::successors(Some(node), |n| dom.parent(*n)).find_map(|n| {
            dom.attribute(n, &Namespace::default(), &LocalName::from(name))
                .map(str::to_owned)
        })
    }
    pub(super) fn start_result_drag(
        &mut self,
        node: NodeId,
        x: f32,
        y: f32,
        w: u32,
        h: u32,
    ) -> bool {
        self.result_drag = None;
        let Some(key) = self.result_attr(node, "data-grip") else {
            return false;
        };
        let revision = self.runner.state().bench.personal.library().revision;
        self.result_drag = Some(Drag {
            key,
            at: (x, y),
            size: (w, h),
            revision,
        });
        true
    }
    pub(crate) fn dragging_result(&self) -> bool {
        self.result_drag.is_some()
    }
    pub(crate) fn cancel_result_drag(&mut self) -> bool {
        self.member.take().is_some() | self.result_drag.take().is_some()
    }
    pub(crate) fn drop_result(&mut self, at: Option<(f32, f32)>) {
        let Some(Drag {
            key,
            at: origin,
            size: (w, h),
            revision,
        }) = self.result_drag.take()
        else {
            return;
        };
        let Some((x, y)) = at else { return };
        let state = self.runner.state();
        let lib = state.bench.personal.library();
        if lib.revision != revision || !blocks::index(state).iter().any(|e| e.id == key) {
            return;
        }
        let mut chrome = ShellChromeConfig::default();
        state.live_settings.snapshot().apply_to(&mut chrome);
        let sheet = crate::ui::cambium_sheet(&chrome.appearance);
        let Some(node) = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            &sheet,
            w,
            h,
            x,
            y,
            &self.scroll,
        ) else {
            return;
        };
        let panel = self.result_attr(node, "data-panel");
        let same = (x - origin.0).hypot(y - origin.1) <= 6.
            && self.result_attr(node, "data-grip").as_ref() == Some(&key);
        if !same
            && !panel
                .as_ref()
                .is_some_and(|id| lib.panels.iter().any(|p| &p.id == id))
        {
            return;
        }
        self.runner.update(|s| {
            if let Some(id) = panel {
                s.bench.target = id;
            }
            s.bench.add(key);
        });
    }
}
