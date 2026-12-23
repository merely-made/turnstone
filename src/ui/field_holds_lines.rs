use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

pub(crate) fn field_holds_lines(dom: &ScriptedDom, field: NodeId) -> bool {
    dom.attribute(field, &Namespace::from(""), &LocalName::from("aria-multiline")) == Some("true")
}
