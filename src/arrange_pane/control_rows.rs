// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The controls the followed graph pane publishes (plan D46), shown as one
//! group per control group at the head of the pane. A use leaves as
//! [`ArrangeIntent::Control`], which the shell submits to the pane that
//! published it, the way Inspect submits a record action.

use cambium::{SurfaceControl, SurfaceControlKind, SurfaceControlSubmission};

use super::*;

/// What the followed pane published, with who published it and the
/// follower's admission for it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FollowedControls {
    /// The followed pane's own name, for the heading.
    pub(super) title: String,
    pub(super) source: crate::panes::PaneId,
    pub(super) admission: uuid::Uuid,
    pub(super) controls: cambium::SurfaceControls,
}

fn heading(group: &str, title: &str) -> String {
    let mut letters = group.chars();
    let name: String = letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default();
    format!("{name} · {title}")
}

fn use_of(
    followed: &FollowedControls,
    control: &SurfaceControl,
) -> impl Fn(String) -> ArrangeIntent + Clone + 'static {
    let (source, admission) = (followed.source, followed.admission);
    let (revision, id) = (followed.controls.revision.clone(), control.id.clone());
    move |value| ArrangeIntent::Control {
        source,
        admission,
        submission: SurfaceControlSubmission {
            revision: revision.clone(),
            id: id.clone(),
            value,
        },
    }
}

fn row(followed: &FollowedControls, control: &SurfaceControl) -> ArrangeView {
    let key = format!("control.{}", control.id);
    let intent = use_of(followed, control);
    match &control.kind {
        SurfaceControlKind::Choice { options, selected } => {
            let options = options
                .iter()
                .map(|option| (option.id.clone(), option.label.clone()));
            let spec = spec(
                &key,
                &control.label,
                choice_control(options),
                SettingValue::Text(selected.clone().unwrap_or_default()),
            );
            Box::new(setting_row(
                &spec,
                control.label.as_str(),
                move |_state: &mut ArrangeState, value: SettingValue| match value {
                    SettingValue::Text(id) => Some(intent(id)),
                    _ => None,
                },
            ))
        },
        SurfaceControlKind::Toggle { on } => {
            let spec = spec(
                &key,
                &control.label,
                SettingControl::Toggle,
                SettingValue::Boolean(*on),
            );
            Box::new(setting_row(
                &spec,
                control.label.as_str(),
                move |_state: &mut ArrangeState, value: SettingValue| match value {
                    SettingValue::Boolean(on) => {
                        Some(intent(if on { "on" } else { "off" }.into()))
                    },
                    _ => None,
                },
            ))
        },
        SurfaceControlKind::Action => Box::new(
            button(
                control.label.clone(),
                move |_state: &mut ArrangeState, _: PointerClick| Some(intent(String::new())),
            )
            .attr("class", "setting-apply"),
        ),
    }
}

/// A published control as one plain-text row: `Label: selected option` for a
/// choice, `Label: on|off` for a toggle, the bare label for an action.
fn row_text(control: &SurfaceControl) -> String {
    match &control.kind {
        SurfaceControlKind::Choice { options, selected } => {
            let shown = selected
                .as_ref()
                .map(|id| {
                    options
                        .iter()
                        .find(|option| &option.id == id)
                        .map_or_else(|| id.clone(), |option| option.label.clone())
                })
                .unwrap_or_else(|| "none".to_string());
            format!("{}: {shown}", control.label)
        },
        SurfaceControlKind::Toggle { on } => {
            format!("{}: {}", control.label, if *on { "on" } else { "off" })
        },
        SurfaceControlKind::Action => control.label.clone(),
    }
}

/// The plain-text rows of the controls an Arrange pane follows, or `None`
/// when no Arrange pane follows a pane that publishes any (plan D55).
pub(super) fn published_rows(app: &App) -> Option<Vec<String>> {
    app.frisket.iter_leaves().find_map(|(pane, content, _)| {
        let is_arrange = matches!(content,
            crate::panes::PaneContent::Registered(kind)
                if kind.as_str() == crate::panes::kind::ARRANGE);
        let (_, _, controls) = app.followed_controls(pane).filter(|_| is_arrange)?;
        (!controls.controls.is_empty())
            .then(|| controls.controls.iter().map(row_text).collect())
    })
}

/// The followed pane's groups, or nothing when it published no control.
pub(super) fn control_views(state: &ArrangeState) -> Option<ArrangeView> {
    let followed = state.followed.as_ref()?;
    if followed.controls.controls.is_empty() {
        return None;
    }
    let mut groups: Vec<&str> = Vec::new();
    for control in &followed.controls.controls {
        if !groups.contains(&control.group.as_str()) {
            groups.push(&control.group);
        }
    }
    let mut views: Vec<ArrangeView> = Vec::new();
    for group in groups {
        views.push(section(&heading(group, &followed.title)));
        views.extend(
            followed
                .controls
                .controls
                .iter()
                .filter(|control| control.group == group)
                .map(|control| row(followed, control)),
        );
    }
    views.push(Box::new(
        el::<_, ArrangeState, ArrangeIntent>("div", state.control_status.clone())
            .attr("class", "arrange-control-status")
            .attr("role", "status")
            .attr("aria-live", "polite")
            .attr("aria-label", "Graph control status"),
    ));
    Some(Box::new(
        el::<_, ArrangeState, ArrangeIntent>("div", views).attr("class", "arrange-followed-controls"),
    ))
}

#[cfg(test)]
#[path = "control_rows_tests.rs"]
mod tests;