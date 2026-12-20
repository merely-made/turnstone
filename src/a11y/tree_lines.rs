use super::*;

pub fn tree_lines(tree: &UxTree) -> Vec<String> {
    forest_lines(&[tree.to_tree_update(None)])
}
