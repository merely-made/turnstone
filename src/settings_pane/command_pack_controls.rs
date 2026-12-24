use super::*;
use super::let_in_controls;
use crate::action::Action;
use crate::let_in::LetIn;

pub(super) fn action_button(
    label: &'static str,
    aria: String,
    action: impl Fn() -> Action + 'static,
) -> SettingsView {
    Box::new(
        button(
            label,
            move |state: &mut SettingsState, _: cambium::PointerClick| {
                state.live_settings.request_action(action());
            },
        )
        .attr("aria-label", aria)
        .attr("class", "setting-apply pack-switch"),
    )
}

pub(super) fn line(text: String) -> SettingsView {
    Box::new(el::<_, SettingsState, ()>("div", text).attr("class", "list-row muted"))
}

fn held_row(pack: &crate::command_packs::HeldPack) -> (String, SettingsView) {
    let path = pack.root.to_string_lossy().into_owned();
    let name = pack
        .root
        .file_name()
        .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
    let dev = pack.level == crate::command_packs::Level::Dev;
    let (admit, forget) = (path.clone(), path.clone());
    let parts = vec![
        ("name", line(format!("Not loaded: {name} \u{2014} {}", pack.why))),
        (
            "admit",
            action_button("Admit again", format!("Admit {name} again"), move || {
                Action::InstallCommandPack {
                    path: admit.clone(),
                    dev,
                }
            }),
        ),
        (
            "forget",
            action_button("Forget", format!("Forget {name}"), move || {
                Action::ForgetCommandPack {
                    path: forget.clone(),
                }
            }),
        ),
    ];
    (
        path,
        Box::new(
            el::<_, SettingsState, ()>("div", Keyed::new(parts)).attr("class", "pack-switch-row"),
        ),
    )
}

/// What the pack's update is, and the buttons to take it or undo the last one.
fn update_parts(row: &crate::command_packs::PackRow) -> Vec<(&'static str, SettingsView)> {
    let id = &row.id;
    let mut parts = Vec::new();
    let signed = match &row.release {
        Some(release) => format!("Version {}, signed by {}", release.version, release.author),
        None => "Unsigned: changes to it always ask".into(),
    };
    parts.push(("signed", line(signed)));
    if let Some(update) = &row.update {
        let version = &update.release.version;
        parts.push(("waiting", line(format!("Version {version} is waiting: {}", update.why))));
        let named = id.clone();
        parts.push((
            "update",
            action_button("Update", format!("Update {id} to {version}"), move || {
                Action::UpdateCommandPack { id: named.clone() }
            }),
        ));
    }
    if let Some(previous) = &row.previous {
        let named = id.clone();
        parts.push((
            "back",
            action_button("Go back", format!("Take {id} back to {previous}"), move || {
                Action::GoBackCommandPack { id: named.clone() }
            }),
        ));
    }
    parts
}

fn policy_row(current: crate::command_packs::UpdatePolicy) -> SettingsView {
    let mut parts = vec![(
        "now",
        line(format!("Signed updates that ask for nothing new: {}", current.label())),
    )];
    for policy in crate::command_packs::UpdatePolicy::ALL {
        if policy != current {
            let label = policy.label();
            parts.push((
                label,
                action_button(label, format!("Set updates to {label}"), move || {
                    Action::SetUpdatePolicy(policy)
                }),
            ));
        }
    }
    parts.push((
        "check",
        action_button("Check now", "Check command packs for updates".into(), || {
            Action::CheckCommandPackUpdates
        }),
    ));
    Box::new(el::<_, SettingsState, ()>("div", Keyed::new(parts)).attr("class", "pack-switch-row"))
}

pub(super) fn view(state: &SettingsState) -> SettingsView {
    let listing = state.live_settings.command_packs();
    if listing.rows.is_empty() && listing.available.is_empty() && listing.held.is_empty() {
        return Box::new(el::<_, SettingsState, ()>("div", ()));
    }
    let let_in = state.live_settings.let_in();
    let rows = Keyed::new(
        listing
            .rows
            .iter()
            .map(|row| {
                let (id, dev) = (row.id.clone(), row.level.other() == crate::command_packs::Level::Dev);
                let who = LetIn::Pack(id.clone());
                let changes = let_in.packs.get(&id).cloned().unwrap_or_default();
                let mut buttons = vec![
                    ("pause", let_in_controls::pause_button(&who, &id, row.paused)),
                    (
                        "reload",
                        action_button("Reload", format!("Reload {id}"), {
                            let id = id.clone();
                            move || Action::ReloadCommandPack { id: id.clone() }
                        }),
                    ),
                    (
                        "unload",
                        action_button("Remove", format!("Remove {id}"), {
                            let id = id.clone();
                            move || Action::UnloadCommandPack { id: id.clone() }
                        }),
                    ),
                    (
                        "level",
                        action_button(
                            if dev {
                                "Use dev mode"
                            } else {
                                "Use conformant"
                            },
                            format!("Set {id} admission level"),
                            {
                                let id = id.clone();
                                move || Action::SetCommandPackLevel {
                                    id: id.clone(),
                                    dev,
                                }
                            },
                        ),
                    ),
                ];
                if let Some(undo) = let_in_controls::undo_button(&who, &id, &changes) {
                    buttons.insert(1, ("undo", undo));
                }
                let mut parts = vec![
                    (
                        "name",
                        line(format!(
                            "{} \u{2014} Command pack \u{2014} {} \u{2014} {}",
                            row.id,
                            row.level.label(),
                            if row.paused { "Paused" } else { row.status.as_str() }
                        )),
                    ),
                    ("commands", line(format!("Commands: {}", row.commands.join("; ")))),
                    ("grants", line(format!("May: {}", row.grants))),
                    ("digest", line(format!("Checksum: {}", row.digest))),
                ];
                parts.extend(update_parts(row));
                parts.push(("changed", line(changes.line())));
                if let Some(failure) = &row.last_failure {
                    parts.push(("failure", line(format!("Last failed reload: {failure}"))));
                }
                parts.push((
                    "actions",
                    Box::new(el::<_, SettingsState, ()>("div", Keyed::new(buttons))) as SettingsView,
                ));
                (
                    row.id.clone(),
                    Box::new(
                        el::<_, SettingsState, ()>("div", Keyed::new(parts))
                            .attr("class", "pack-switch-row")
                            .attr("aria-label", format!("Command pack {}", row.id)),
                    ) as SettingsView,
                )
            })
            .collect::<Vec<_>>(),
    );
    let held = Keyed::new(listing.held.iter().map(held_row).collect::<Vec<_>>());
    let available = Keyed::new(
        listing
            .available
            .iter()
            .map(|path| {
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let text = path.to_string_lossy().into_owned();
                let (conformant, dev) = (text.clone(), text);
                (
                    name.clone(),
                    Box::new(
                        el::<_, SettingsState, ()>(
                            "div",
                            Keyed::new(vec![
                                ("name", line(format!("Not installed: {name}"))),
                                (
                                    "conformant",
                                    action_button("Install", format!("Install {name}"), move || {
                                        Action::InstallCommandPack {
                                            path: conformant.clone(),
                                            dev: false,
                                        }
                                    }),
                                ),
                                (
                                    "dev",
                                    action_button(
                                        "Install in dev mode",
                                        format!("Install {name} in dev mode"),
                                        move || Action::InstallCommandPack {
                                            path: dev.clone(),
                                            dev: true,
                                        },
                                    ),
                                ),
                            ]),
                        )
                        .attr("class", "pack-switch-row"),
                    ) as SettingsView,
                )
            })
            .collect::<Vec<_>>(),
    );
    Box::new(
        el::<_, SettingsState, ()>(
            "section",
            (
                el::<_, SettingsState, ()>("div", rows),
                el::<_, SettingsState, ()>("div", held),
                el::<_, SettingsState, ()>("div", available),
                policy_row(listing.policy),
            ),
        )
        .attr("aria-label", "Command packs"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_packs::{HeldPack, Level, PackListing, PackRow, UpdatePolicy};
    use command_packs::{PendingUpdate, Release, Version};

    #[test]
    fn the_section_shows_level_commands_and_grants_and_queues_actions() {
        let root = tempfile::tempdir().unwrap();
        let live = LiveSettingsHandle::new(&ApplicationSettings::default());
        let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
        let release = |version| Release {
            author: "did:key:zAuthor".into(),
            name: "demo-pack".into(),
            version,
        };
        live.publish_command_packs(PackListing {
            policy: UpdatePolicy::Ask,
            rows: vec![PackRow {
                id: "demo-pack".into(),
                name: "Demo pack".into(),
                level: Level::Conformant,
                paused: false,
                digest: "sha256:00".into(),
                status: "Active".into(),
                commands: vec!["Demo: fit the view (demo-pack:fit)".into()],
                grants: "Curation".into(),
                last_failure: Some("not admitted: bad".into()),
                release: Some(release(Version::new(1, 1, 0))),
                update: Some(PendingUpdate {
                    release: release(Version::new(1, 2, 0)),
                    digest: "sha256:01".into(),
                    added: vec!["Destructive".into()],
                    why: "it asks for more: Destructive".into(),
                }),
                previous: Some("1.0.0".into()),
            }],
            available: vec![root.path().join("other")],
            held: vec![HeldPack {
                root: root.path().join("edited"),
                level: Level::Conformant,
                why: "its files changed".into(),
            }],
        });
        pane.sync();
        let button = |name: &str| taproot::Selector::role("button").with_attr("aria-label", name);
        for name in [
            "Remove demo-pack",
            "Pause demo-pack",
            "Install other",
            "Install other in dev mode",
            "Admit edited again",
            "Forget edited",
            "Set updates to Apply",
            "Set updates to Never",
            "Check command packs for updates",
        ] {
            let found = taproot::matching_estimated_fixture(&*pane.dom_ref(), &button(name));
            assert!(!found.is_empty(), "{name}");
        }
        let reload = taproot::matching_estimated_fixture(&*pane.dom_ref(), &button("Reload demo-pack"));
        let _: Vec<()> = pane
            .runner
            .dispatch_click(reload[0], cambium::PointerClick::at((0.0, 0.0)));
        let level = taproot::matching_estimated_fixture(&*pane.dom_ref(), &button("Set demo-pack admission level"));
        let _: Vec<()> = pane
            .runner
            .dispatch_click(level[0], cambium::PointerClick::at((0.0, 0.0)));
        for name in ["Update demo-pack to 1.2.0", "Take demo-pack back to 1.0.0"] {
            let found = taproot::matching_estimated_fixture(&*pane.dom_ref(), &button(name));
            let _: Vec<()> = pane
                .runner
                .dispatch_click(found[0], cambium::PointerClick::at((0.0, 0.0)));
        }
        assert_eq!(
            live.take_actions(),
            [
                Action::ReloadCommandPack { id: "demo-pack".into() },
                Action::SetCommandPackLevel { id: "demo-pack".into(), dev: true },
                Action::UpdateCommandPack { id: "demo-pack".into() },
                Action::GoBackCommandPack { id: "demo-pack".into() },
            ]
        );
    }
}
