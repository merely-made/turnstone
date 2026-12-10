// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! What the Places pane lists, read from the place state each frame.

use crate::action::Action;
use crate::app::App;

/// The row the pane shows when the place has nothing to report.
pub(super) const EMPTY: &str = "No place is joined, so there is nothing to report.";

/// One row of the pane: a read-only status line, or a founder's revoke row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PlacesRow {
    /// A status line, exactly as `PlaceState::status_lines` words it.
    Status(String),
    /// One other member a founder may revoke. `name` is the palette row's own
    /// label, so the button says who it revokes.
    Revoke {
        member: [u8; 32],
        who: String,
        name: String,
    },
}

/// The status rows, then the founder's revoke rows. The same two sources the
/// retired Omnibar mode and the palette read, so the pane never words either
/// differently.
pub(crate) fn places_rows(app: &App) -> Vec<PlacesRow> {
    let mut rows: Vec<PlacesRow> = app
        .place
        .status_lines()
        .into_iter()
        .map(PlacesRow::Status)
        .collect();
    rows.extend(
        app.place_member_actions()
            .into_iter()
            .filter_map(|(name, action)| match action {
                Action::RevokePlaceMember { member } => Some(PlacesRow::Revoke {
                    member,
                    who: name
                        .strip_prefix("Revoke place member ")
                        .unwrap_or(&name)
                        .to_string(),
                    name,
                }),
                _ => None,
            }),
    );
    rows
}

/// The pane's rows as plain text, so a scenario's `assert row` and `wait-row`
/// can read them: a status line as worded, a revoke row by its button label.
pub(crate) fn places_row_texts(app: &App) -> Vec<String> {
    places_rows(app)
        .into_iter()
        .map(|row| match row {
            PlacesRow::Status(line) => line,
            PlacesRow::Revoke { name, .. } => name,
        })
        .collect()
}
