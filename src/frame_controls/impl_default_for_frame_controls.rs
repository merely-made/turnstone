use super::*;

impl Default for FrameControls {
    fn default() -> Self {
        let dom = Rc::new(RefCell::new(ScriptedDom::new()));
        let root = dom.borrow().document();
        Self::new_at(dom, root)
    }
}
