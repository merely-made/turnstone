use super::*;

pub fn app_event_scope(event: &AppEvent) -> Option<ScopePath> {
    let described = event.describe();
    let name = described.split_whitespace().next()?;
    ScopePath::parse(&format!("{APP_SCOPE_ROOT}/{name}")).ok()
}
