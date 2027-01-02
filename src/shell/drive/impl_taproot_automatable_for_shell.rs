use super::*;

impl taproot::Automatable for Shell {
    fn with_surfaces<R>(&self, f: impl FnOnce(&[taproot::ProbeSurface<'_>]) -> R) -> R {
        self.adapter_with_surfaces(f)
    }

    fn selector_target(&self, selector: &taproot::Selector) -> taproot::SelectorTarget {
        self.adapter_selector_target(selector)
    }

    fn click_target(&mut self, selector: &taproot::Selector) -> Option<bool> {
        self.adapter_click_target(selector)
    }

    fn text_target(&self, text: &str) -> Result<Option<taproot::TextTarget>, String> {
        self.adapter_text_target(text)
    }

    fn snapshot(&self) -> taproot::ProbeSnapshot {
        self.adapter_snapshot()
    }

    fn drain_events(&mut self) -> Vec<String> {
        self.adapter_drain_events()
    }

    fn act(&mut self, label: &str) -> bool {
        self.adapter_act(label)
    }

    fn act_id(&mut self, id: &str) -> bool {
        let catalog = self.app.command_catalog();
        let Some(action) = catalog
            .action(id)
            .filter(|action| crate::action::placement_id(action).as_deref() == Some(id))
        else {
            return false;
        };
        Shell::act(self, action.clone());
        true
    }

    fn busy(&mut self) -> Option<bool> {
        self.adapter_busy()
    }

    fn press(&mut self, x: f32, y: f32) {
        self.adapter_press(x, y)
    }

    fn moved(&mut self, x: f32, y: f32) {
        self.adapter_moved(x, y)
    }

    fn release(&mut self, x: f32, y: f32) {
        self.adapter_release(x, y)
    }
}
