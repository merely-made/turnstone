use super::*;

pub(super) fn tree_at<'a>(mut tree: &'a TileTree, path: &TilePath) -> Option<&'a TileTree> {
    for index in &path.0 {
        let TileTree::Split { children, .. } = tree else {
            return None;
        };
        tree = &children.get(*index)?.tree;
    }
    Some(tree)
}
