use super::*;

pub(in crate::web_tree) fn reader_step(page: &TreePage, forward: bool) -> Option<Uuid> {
    let pane = page.forme.as_ref()?;
    if !pane.stage.record.focused(turnstone::panes::kind::WORKBENCH)
        && !(pane.stage.record.reading_active()
            && pane.stage.record.reading_source()
            && (crossing(page, false).is_some() || crossing(page, true).is_some()))
    {
        return None;
    }
    let preferences = &pane.current().preferences;
    let view = preferences.focused_reading?;
    let trail = preferences.trail_for_view(view)?;
    let available = if forward {
        trail.can_forward()
    } else {
        trail.can_back()
    };
    (available && trail.current() == Some(&view)).then_some(view)
}

pub(in crate::web_tree) fn crossing(page: &TreePage, forward: bool) -> Option<&serde_json::Value> {
    let prefs = &page.forme.as_ref()?.model().preferences;
    turnstone::panes::named::history::crossing(
        &page.instrument.scope.navigation,
        &prefs.arrangement_crossings,
        forward,
    )
}

pub(super) fn history_target(page: &TreePage, forward: bool) -> Option<HistoryTarget> {
    if let Some(edge) = crossing(page, forward) {
        let visit = page.instrument.scope.navigation.destination(forward)?;
        return Some(HistoryTarget::Trail(if forward {
            edge["name"].as_str().unwrap_or("Next arrangement").into()
        } else {
            format!("{} · previous layout", label(page, &visit.place))
        }));
    }
    if reader_step(page, forward).is_some() {
        return Some(HistoryTarget::Page);
    }
    page.instrument
        .scope
        .navigation
        .destination(forward)
        .map(|v| HistoryTarget::Trail(label(page, &v.place)))
}
