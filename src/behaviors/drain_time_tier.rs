use super::*;

pub(super) fn drain_time_tier(
    app: &mut App,
    origin: crate::host_journal::RuntimeOrigin,
) -> Vec<Effect> {
    if app.time_watches.is_empty() {
        return Vec::new();
    }
    let Some(now_ms) = app.now_ms else {
        return Vec::new();
    };
    let due = app.time_watches.due(now_ms);
    let mut effects = Vec::new();
    for subject in due {
        if !binding_matches(app, origin) {
            routing_refused(app);
            effects.push(Effect::Redraw);
            break;
        }
        app.denizens.authority.set_now(crate::denizen::now_ms());
        let Some(member) = member_of(app, subject, &[]) else {
            app.record_event(AppEvent::DenizenRefused(
                "clock behavior wake refused by current subject routing or read authority".into(),
            ));
            effects.push(Effect::Redraw);
            continue;
        };
        effects.extend(app.run_denizen_for_clock(member, now_ms));
        if !binding_matches(app, origin) {
            routing_refused(app);
            effects.push(Effect::Redraw);
            break;
        }
    }
    effects
}
