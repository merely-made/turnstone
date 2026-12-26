use super::*;
use crate::action::Action;

pub(super) fn group(label: &str, controls: Vec<SettingsView>) -> SettingsView {
    let row = |rows| el::<_, SettingsState, ()>("div", rows).attr("class", "pack-switch-row");
    if label.is_empty() {
        return Box::new(row((None, controls)));
    }
    let title = el::<_, SettingsState, ()>("div", label.to_owned());
    let title = Some(title.attr("class", "pack-switch-label"));
    let controls =
        el::<_, SettingsState, ()>("div", controls).attr("class", "pack-switch-controls");
    let controls: Vec<SettingsView> = vec![Box::new(controls)];
    Box::new(
        row((title, controls))
            .attr("role", "group")
            .attr("aria-label", label.to_owned()),
    )
}

pub(super) fn press(
    label: &str,
    name: &str,
    pressed: Option<bool>,
    action: Option<Action>,
) -> SettingsView {
    let disabled = action.is_none();
    let control = button(
        label,
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            if let Some(action) = &action {
                state.live_settings.request_action(action.clone());
            }
        },
    )
    .attr("aria-label", name.to_owned())
    .attr("aria-disabled", if disabled { "true" } else { "false" })
    .attr("class", "setting-apply pack-switch");
    match pressed {
        Some(true) => Box::new(control.attr("aria-pressed", "true")),
        Some(false) => Box::new(control.attr("aria-pressed", "false")),
        None => Box::new(control),
    }
}

pub(super) fn on_off(
    label: &str,
    on: Option<bool>,
    action: impl Fn(bool) -> Action,
) -> [SettingsView; 2] {
    [("On", true), ("Off", false)].map(|(answer, to)| {
        let name = format!("{label}: {answer}");
        press(answer, &name, Some(on == Some(to)), Some(action(to)))
    })
}
