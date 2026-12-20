use super::*;

impl Drop for OuterFrame {
    fn drop(&mut self) {
        use layout_dom_api::LayoutDomMut;
        let handle = self.controls.dom.clone();
        self.controls.withdraw_mounts(self.window_root);
        let mut dom = handle.borrow_mut();
        if dom.is_live(self.window_scope) {
            dom.remove(self.window_scope);
        }
    }
}
