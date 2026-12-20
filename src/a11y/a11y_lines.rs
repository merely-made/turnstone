use super::*;

pub fn a11y_lines(app: &App) -> Vec<String> {
    tree_lines(&project_app(app))
}
