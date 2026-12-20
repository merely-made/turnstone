use apparatus_core::Inspection;

pub(super) fn project_inspection(inspection: &Inspection) -> uxtree::UxTree {
    use accesskit::{Node, Role};
    use uxtree::node_id_for_path;

    let root_id = node_id_for_path("apparatus/inspection");
    let mut nodes = Vec::with_capacity(inspection.lines.len() + 1);
    let mut children = Vec::with_capacity(inspection.lines.len());
    for line in &inspection.lines {
        let id = node_id_for_path(&line.id);
        let mut node = Node::new(Role::Label);
        node.set_label(line.text.clone());
        children.push(id);
        nodes.push((id, node));
    }
    let mut root = Node::new(Role::Group);
    root.set_label("Diagnostics");
    root.set_children(children);
    nodes.push((root_id, root));
    uxtree::UxTree {
        root: root_id,
        nodes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apparatus_core::InspectionLine;

    #[test]
    fn structural_projection_keeps_all_readings_without_actions() {
        let inspection = Inspection {
            lines: vec![
                InspectionLine {
                    id: "record/1".into(),
                    text: "Cause: unavailable".into(),
                },
                InspectionLine {
                    id: "record/2".into(),
                    text: "Source: retained".into(),
                },
            ],
        };
        let tree = project_inspection(&inspection);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| { node.label() == Some("Cause: unavailable") })
        );
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| { node.label() == Some("Source: retained") })
        );
        assert!(tree.nodes.iter().all(|(_, node)| {
            !node.supports_action(accesskit::Action::Click)
                && !node.supports_action(accesskit::Action::Focus)
        }));
    }
}
