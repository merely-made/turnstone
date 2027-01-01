use super::*;
use cambium::TextInput;

pub(super) fn press(
    label: &str,
    id: &str,
    action: impl Fn(&mut SettingsState) + 'static,
) -> SettingsView {
    Box::new(
        button(
            label,
            move |s: &mut SettingsState, _: cambium::PointerClick| action(s),
        )
        .attr("class", "shell-control pack-switch personal-action")
        .attr("data-action", id.to_owned())
        .attr("aria-label", label.to_owned()),
    )
}
pub(super) fn note(label: impl Into<String>) -> SettingsView {
    Box::new(
        el::<_, SettingsState, ()>("div", label.into())
            .attr("class", "list-row muted")
            .attr(
                "style",
                "white-space:normal;overflow-wrap:anywhere;height:auto",
            ),
    )
}
pub(super) fn title(label: impl Into<String>) -> SettingsView {
    Box::new(
        el::<_, SettingsState, ()>("div", label.into())
            .attr("class", "list-section-title")
            .attr("role", "heading")
            .attr("aria-level", "2"),
    )
}
pub(super) fn row(controls: Vec<SettingsView>) -> SettingsView {
    Box::new(
        el::<_, SettingsState, ()>("div", controls)
            .attr("class", "pack-switch-row")
            .attr(
                "style",
                "display:flex; flex-wrap:wrap; gap:4px; align-items:center",
            ),
    )
}
pub(super) fn stack(items: Vec<SettingsView>) -> SettingsView {
    Box::new(el::<_, SettingsState, ()>("div", items))
}
pub(super) fn field(
    label: &'static str,
    id: &'static str,
    get: impl Fn(&mut SettingsState) -> &mut TextInput + 'static,
) -> SettingsView {
    let input = cambium::lens(
        move |t: &mut TextInput| {
            if matches!(id, "Lua source" | "Workflow TOML") {
                cambium::textarea_typed(t)
            } else {
                cambium::text_field_typed(t)
            }
            .attr("aria-label", label)
            .attr("data-field", id)
        },
        get,
    );
    Box::new(el::<_, SettingsState, ()>(
        "div",
        (
            el("div", label).attr("class", "pane-prompt"),
            el("div", input).attr("class", "pane-input"),
        ),
    ))
}
pub(super) fn command_link(label: &str, id: &str) -> SettingsView {
    let owned = id.to_owned();
    press(label, id, move |s| {
        #[cfg(target_arch="wasm32")]
        s.invoke_control(&owned);
        #[cfg(not(target_arch="wasm32"))]
        s.live_settings
            .request_action(crate::action::Action::InvokeNamed(owned.clone()))
    })
}
