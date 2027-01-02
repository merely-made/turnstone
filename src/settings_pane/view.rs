use super::*;

#[path = "choice_controls.rs"]
pub(super) mod choice_controls;
#[path = "block_view.rs"]
mod block_view;
#[path = "command_pack_controls.rs"]
mod command_pack_controls;
#[path = "filter_list_controls.rs"]
mod filter_list_controls;
#[path = "let_in_controls.rs"]
mod let_in_controls;
#[path = "mod_project_controls.rs"]
mod mod_project_controls;
#[path = "network_controls.rs"]
mod network_controls;
#[path = "pack_controls.rs"]
mod pack_controls;
#[path = "site_controls.rs"]
mod site_controls;
#[path = "site_data_controls.rs"]
mod site_data_controls;

pub(super) fn settings_view(state: &SettingsState) -> SettingsView {
    if let Some(role) = state.bench.role {
        return Box::new(
            el::<_, SettingsState, ()>("div", block_view::dedicated(state, role))
                .attr("class", "pane settings-pane")
                .attr("style", crate::panes::WHOLE_SLOT),
        );
    }
    let content = if state.bench.active() || state.bench.buttons.is_some() {
        block_view::body(state)
    }else{application(state)};
    Box::new(el::<_,SettingsState,()>("div",(block_view::header(state),content,
        status_note::<SettingsState,()>("list-row muted",state.live_settings.notice().unwrap_or_else(||state.status.clone()))))
        .attr("class","pane settings-pane").attr("style",crate::panes::WHOLE_SLOT))
}

fn application(state:&SettingsState)->SettingsView{
    let body = composition::managed_rows(state);
    Box::new(
        el::<_, SettingsState, ()>(
            "div",
            (
                editor::editor_toolbar(state),
                editor::container_toggle_controls(state),
                arrangement_manager(state),
                el::<_, SettingsState, ()>("div", APPLICATION_REFERENCE)
                    .attr("class", "list-row muted"),
                status_note::<SettingsState, ()>(
                    "list-row muted",
                    state.provider.appearance_notice(),
                ),
                el::<_, SettingsState, ()>(
                    "div",
                    (
                        button(
                            "Edit themes",
                            |state: &mut SettingsState, _: cambium::PointerClick| {
                                state
                                    .live_settings
                                    .request_action(crate::action::Action::OpenThemeWorkshop);
                            },
                        )
                        .attr("class", "setting-apply")
                        .attr("data-action", "edit-themes"),
                        button(
                            "Discard edits and reload",
                            |state: &mut SettingsState, _: cambium::PointerClick| {
                                commands::reload_settings(state);
                            },
                        )
                        .attr("class", "setting-reload")
                        .attr("data-action", "reload-settings"),
                    ),
                )
                .attr("class", "pack-switch-row"),
                pack_controls::view(state),
                (
                    crate::status_filter::view(
                        "Filter pack status",
                        &state.pack_filter,
                        &state.pack_status,
                        |s: &mut SettingsState| &mut s.pack_filter,
                    ),
                    let_in_controls::view(state),
                    command_pack_controls::view(state),
                ),
                (
                    mod_project_controls::view(state),
                    site_data_controls::view(state),
                    network_controls::view(state),
                    filter_list_controls::view(state),
                    site_controls::view(state),
                ),
                el::<_, SettingsState, ()>("div", Keyed::new(vec![(state.reload_epoch, body)])),
            ),
        ),
    )
}

fn arrangement_manager(state: &SettingsState) -> SettingsView {
    if !state.editor.enabled {
        return Box::new(el::<_, SettingsState, ()>("div", ()));
    }
    let rows = state
        .arrangement
        .accepted()
        .components
        .iter()
        .map(|descriptor| {
            let label = state
                .rows
                .get(&descriptor.key)
                .map(|row| row.session.snapshot().observed_spec.label)
                .unwrap_or_else(|| descriptor.kind.0.clone());
            (
                descriptor.key.clone(),
                Box::new(
                    el::<_, SettingsState, ()>(
                        "div",
                        (
                            el::<_, SettingsState, ()>("div", label),
                            editor::row_controls(state, &descriptor.key),
                        ),
                    )
                    .attr("class", "settings-arrangement-item"),
                ) as SettingsView,
            )
        })
        .collect::<Vec<_>>();
    Box::new(
        el::<_, SettingsState, ()>(
            "div",
            (
                editor::container_controls(state),
                el::<_, SettingsState, ()>("div", Keyed::new(rows)),
            ),
        )
        .attr("class", "settings-arrangement-manager"),
    )
}
