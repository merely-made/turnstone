use super::*;

impl Default for OuterFrame {
    fn default() -> Self {
        Self::new(cambium::DomHandle::new(std::cell::RefCell::new(
            ScriptedDom::new(),
        )))
    }
}
