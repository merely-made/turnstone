use super::*;

pub(super) fn fresh_dom() -> DomHandle {
    std::rc::Rc::new(std::cell::RefCell::new(ScriptedDom::new()))
}
