use super::*;
use crate::chrome_layout::Drawer;
use crate::panes::{is_utility_drawer_kind, workspace_bridge::OuterWorkspace};
use layout_dom_api::LayoutDomMut;

fn class(dom: &ScriptedDom, node: NodeId, name: &str) -> bool {
    attr(dom, node, "class").is_some_and(|classes| classes.split_whitespace().any(|c| c == name))
}

fn style(dom: &mut ScriptedDom, node: NodeId, value: &str) {
    let original = attr(dom, node, "style").unwrap_or_default();
    let base = original
        .split("--turnstone-drawer:1;")
        .next()
        .unwrap_or_default();
    let next = if value.is_empty() {
        base.to_owned()
    } else {
        format!("{base}--turnstone-drawer:1;{value}")
    };
    if next != original {
        dom.set_attribute(node, cambium::attr_qual("style"), &next);
    }
}

pub(super) fn project(
    dom: &mut ScriptedDom,
    root: NodeId,
    workspace: &Workspace,
    frame: &OuterWorkspace,
    drawer: Drawer,
) {
    let nodes = nodes_at(dom, root);
    let mut active = Vec::new();
    for &node in &nodes {
        if !class(dom, node, "frisket-tabbar") {
            continue;
        }
        let Some(encoded) = attr(dom, node, "data-stack") else {
            continue;
        };
        let path = cambium::decode_pane_path(&encoded);
        let Some((&index, parent)) = path.0.split_last() else {
            continue;
        };
        let Some(TileTree::Split {
            axis: workbench::SplitAxis::Row,
            children,
        }) = tree_at(workspace.tiled(), parent)
        else {
            continue;
        };
        if index == 0 || index + 1 != children.len() {
            continue;
        }
        let TileTree::Stack(stack) = &children[index].tree else {
            continue;
        };
        if stack.tabs.is_empty()
            || !stack.tabs.iter().all(|tile| {
                frame
                    .panes
                    .get(&tile.id.0)
                    .is_some_and(|(pane, _)| is_utility_drawer_kind(pane.kind_id().as_str()))
            })
        {
            continue;
        }
        let Some(branch) = dom.parent(node).and_then(|stack| dom.parent(stack)) else {
            continue;
        };
        if !class(dom, branch, "frisket-branch") {
            continue;
        }
        let Some(split) = dom.parent(branch) else {
            continue;
        };
        let Some(divider) = dom
            .dom_children(split)
            .into_iter()
            .take_while(|n| *n != branch)
            .last()
        else {
            continue;
        };
        if !class(dom, divider, "frisket-divider") {
            continue;
        }
        let stage: Vec<_> = dom
            .dom_children(split)
            .into_iter()
            .take_while(|child| *child != branch)
            .filter(|child| class(dom, *child, "frisket-branch"))
            .collect();
        let total: f32 = children[..index].iter().map(|child| child.fraction).sum();
        if stage.len() != index || total <= 0.0 {
            continue;
        }
        for (node, child) in stage.into_iter().zip(children) {
            let grow = child.fraction / total;
            style(dom, node, &format!("flex-grow:{grow};"));
            active.push(node);
        }
        let width = drawer.width;
        let placement = if drawer.docked {
            format!("flex:0 0 {width}px;width:{width}px;")
        } else {
            format!("position:absolute;right:0px;top:0px;width:{width}px;height:100%;z-index:1;")
        };
        style(dom, branch, &placement);
        style(dom, divider, "display:none;");
        active.extend([branch, divider]);
    }
    for node in nodes {
        if !active.contains(&node)
            && (class(dom, node, "frisket-branch") || class(dom, node, "frisket-divider"))
        {
            style(dom, node, "");
        }
    }
}
