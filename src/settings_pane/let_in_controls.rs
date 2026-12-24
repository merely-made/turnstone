use super::command_pack_controls::{action_button, line};
use super::*;
use crate::action::Action;
use crate::let_in::{Changes, LetIn, ResidentRow};

type Parts = Vec<(&'static str, SettingsView)>;

pub(super) fn pause_button(who: &LetIn, name: &str, paused: bool) -> SettingsView {
    let label = if paused { "Resume" } else { "Pause" };
    let who = who.clone();
    action_button(label, format!("{label} {name}"), move || Action::SetLetInPaused {
        who: who.clone(),
        paused: !paused,
    })
}

pub(super) fn undo_button(who: &LetIn, name: &str, changes: &Changes) -> Option<SettingsView> {
    let who = who.clone();
    (changes.undoable > 0).then(|| {
        action_button("Undo its changes", format!("Undo what {name} changed"), move || {
            Action::UndoLetInChanges { who: who.clone() }
        })
    })
}

fn row(name: &str, parts: Parts) -> SettingsView {
    Box::new(
        el::<_, SettingsState, ()>("div", Keyed::new(parts))
            .attr("class", "pack-switch-row")
            .attr("aria-label", name.to_string()),
    )
}

fn resident(item: &ResidentRow) -> (String, SettingsView) {
    let (member, name) = (item.member, &item.name);
    let who = LetIn::Resident(member);
    let kind = if item.component { "Component" } else { "Script" };
    let mut parts: Parts = vec![
        ("name", line(format!("{name} \u{2014} {kind} \u{2014} {}", item.state))),
        ("may", line(format!("May: {}", item.may))),
        ("digest", line(format!("Checksum: {}", item.checksum))),
        ("signed", line(item.signed.clone())),
        ("changed", line(item.changes.line())),
        (
            "run",
            action_button("Run", format!("Run {name}"), move || Action::RunDenizen { member }),
        ),
        ("pause", pause_button(&who, name, item.paused)),
    ];
    parts.extend(undo_button(&who, name, &item.changes).map(|button| ("undo", button)));
    if let Some(previous) = &item.previous {
        parts.push((
            "back",
            action_button("Go back", format!("Take {name} back to {previous}"), move || {
                Action::GoBackDenizen { member }
            }),
        ));
    }
    parts.push((
        "remove",
        action_button("Remove", format!("Remove {name}"), move || Action::UninstallDenizen {
            member,
        }),
    ));
    (member.to_string(), row(name, parts))
}

pub(super) fn view(state: &SettingsState) -> SettingsView {
    let listing = state.live_settings.let_in();
    let mut rows: Vec<_> = listing.residents.iter().map(resident).collect();
    rows.extend(listing.removed.iter().map(|(who, name, changes)| {
        let mut parts: Parts = vec![
            ("name", line(format!("{name} \u{2014} Removed"))),
            ("changed", line(changes.line())),
        ];
        parts.extend(undo_button(who, name, changes).map(|button| ("undo", button)));
        (format!("removed-{who:?}"), row(name, parts))
    }));
    if let Some(problem) = listing.problem {
        rows.push(("problem".into(), line(problem)));
    }
    let empty = rows.is_empty();
    if empty {
        rows.push(("none".into(), line("No scripts or components on this map.".into())));
    }
    Box::new(
        el::<_, SettingsState, ()>(
            "section",
            (
                el::<_, SettingsState, ()>("div", "What you've let in")
                    .attr("class", "list-section-title"),
                super::site_data_controls::note("Undo covers changes to the map. Pages it opened elsewhere, files and messages stay as they are.".into()),
                el::<_, SettingsState, ()>("div", Keyed::new(rows)),
            ),
        )
        .attr("aria-label", "What you've let in"),
    )
}

#[cfg(test)]
#[path = "let_in_tests.rs"]
mod tests;
