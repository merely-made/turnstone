use super::*;

pub fn project_app(app: &App) -> UxTree {
    let mut no_contribution = |_| None;
    project_app_capturing(app, &mut None, &mut no_contribution)
}
