use super::*;

impl PrimaryPressAdmissionHost for Shell {
    fn pointer_open_mere(&self, slot: usize) { self.open_window_mere(slot); }

    fn pointer_map_detail(&mut self, target: crate::chrome_view::MapDetail, choice: Option<bool>) {
        self.app.change_map_detail(target, choice);
    }

    fn pointer_window_caption(&mut self, command: cambium_rootstock::WindowCommand) {
        if let Some(window) = self.window.as_ref() {
            let _ = self
                .proxy
                .send_event(crate::shell::ShellEvent::WindowCaption(
                    window.id(),
                    command,
                ));
        }
    }

    fn pointer_press_action(&mut self, action: Action) {
        if let Action::InvokeNamed(id)=action {self.invoke_named(id);}
        else {self.act(action);}
    }
    fn pointer_context_link(
        &mut self,
        hit: crate::surface::HitResult,
    ) -> Option<crate::page_askers::ContentLink> {
        let crate::surface::SurfaceKind::Content(node) = hit.kind else {
            return None;
        };
        let url = self.document_link_at(node, hit.id, hit.local).flatten()?;
        let asker = self
            .document_at(hit.id, hit.local)
            .and_then(|(page, (x, y))| page.session().link_asker_at(x, y));
        Some(crate::page_askers::ContentLink {
            source: node,
            url,
            asker: self.app.asker_in(node, asker),
        })
    }

    fn pointer_omnibar_open(&self) -> bool {
        self.app.omnibar.open
    }
    fn pointer_retire_primary_pointers(&mut self) {
        self.pointer_cancel_primary_content();
    }
}
