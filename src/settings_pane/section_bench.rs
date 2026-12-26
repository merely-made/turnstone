use super::*;
use crate::action::Action;

pub(super) struct SectionBench {
    pub live: LiveSettingsHandle,
    pub pane: SettingsPane,
    section: &'static str,
    _root: tempfile::TempDir,
}

impl SectionBench {
    pub fn new(section: &'static str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let live = LiveSettingsHandle::new(&ApplicationSettings::default());
        let pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
        Self {
            live,
            pane,
            section,
            _root: root,
        }
    }

    pub fn found(&self, name: &str) -> Vec<genet_scripted_dom::NodeId> {
        let button = taproot::Selector::role("button").with_attr("aria-label", name);
        taproot::matching_estimated_fixture(&*self.pane.dom_ref(), &button)
    }

    pub fn press(&mut self, name: &str) -> Vec<Action> {
        let found = self.found(name);
        assert_eq!(found.len(), 1, "{name}");
        self.click(found[0])
    }

    pub fn press_text(&mut self, text: &str) -> Vec<Action> {
        let button = taproot::Selector::role("button").containing(text);
        let found = taproot::matching_estimated_fixture(&*self.pane.dom_ref(), &button);
        assert_eq!(found.len(), 1, "{text}");
        self.click(found[0])
    }

    fn click(&mut self, node: genet_scripted_dom::NodeId) -> Vec<Action> {
        let press = cambium::PointerClick::at((0.0, 0.0));
        let _: Vec<()> = self.pane.runner.dispatch_click(node, press);
        self.live.take_actions()
    }

    pub fn text(&self) -> String {
        let dom = self.pane.dom_ref();
        let section = crate::ui::section_in(&dom, dom.document(), self.section).unwrap();
        dom.outer_html(section)
    }
}
