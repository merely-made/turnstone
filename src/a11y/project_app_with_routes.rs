use super::*;

pub fn project_app_with_routes(app: &App) -> (UxTree, ActionEnvelopes) {
    project_app_with_routes_and_contributions(app, std::collections::HashMap::new())
}
