// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The record a resident or invited graph session publishes to the panes
//! that follow it (synthesis plan D1, D4, D7).

use cambium::{DetailRow, DetailSection, SurfaceRecord};
use chirograph::PortableCardV1;
use mere_view::ViewStatus;

fn status_label(status: &ViewStatus) -> &str {
    match status {
        ViewStatus::Ready => "ready",
        ViewStatus::Empty(note) | ViewStatus::Building(note) | ViewStatus::Unavailable(note) => {
            &note.message
        },
    }
}

/// The graph's state first, then the focused record's card as rows.
pub(crate) fn surface_record(
    kind: &str,
    graph_title: &str,
    status: &ViewStatus,
    focused: Option<&str>,
    card: Option<&PortableCardV1>,
) -> SurfaceRecord {
    let title = card.map(|card| card.title.as_str()).or(focused);
    let mut sections = vec![DetailSection::new(
        kind,
        vec![
            DetailRow::new("Graph", graph_title),
            DetailRow::new("Status", status_label(status)),
            DetailRow::new("Focused record", title.unwrap_or("none")),
        ],
    )];
    if let Some(card) = card {
        let mut rows = vec![DetailRow::new("Title", card.title.as_str())];
        if let Some(id) = focused {
            rows.push(DetailRow::new("Record id", id));
        }
        rows.extend(
            card.values
                .iter()
                .map(|value| DetailRow::new(value.label.as_str(), value.value.as_str())),
        );
        if !card.badges.is_empty() {
            rows.push(DetailRow::new("Badges", card.badges.join(", ")));
        }
        if !card.media.is_empty() {
            rows.push(DetailRow::new("Media", card.media.len().to_string()));
        }
        sections.push(DetailSection::new("Record", rows));
    }
    SurfaceRecord {
        id: focused.map(str::to_owned),
        title: title.unwrap_or(graph_title).to_owned(),
        sections,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_focused_card_becomes_rows_and_an_unfocused_graph_says_none() {
        let idle = surface_record("Resident graph", "notes", &ViewStatus::Ready, None, None);
        assert_eq!((idle.id.as_deref(), idle.title.as_str()), (None, "notes"));
        assert_eq!(idle.sections.len(), 1);
        assert_eq!(idle.sections[0].rows[2], DetailRow::new("Focused record", "none"));

        let card = PortableCardV1 {
            title: "Field Notes".into(),
            values: vec![chirograph::CardValueV1 {
                label: "Address".into(),
                value: "https://example.org/notes".into(),
            }],
            badges: vec!["kept".into(), "signed".into()],
            media: Vec::new(),
        };
        let focused = surface_record(
            "Resident graph",
            "notes",
            &ViewStatus::Ready,
            Some("urn:example:rec-1"),
            Some(&card),
        );
        assert_eq!(focused.id.as_deref(), Some("urn:example:rec-1"));
        assert_eq!(focused.title, "Field Notes");
        assert_eq!(
            focused.sections[1].rows,
            vec![
                DetailRow::new("Title", "Field Notes"),
                DetailRow::new("Record id", "urn:example:rec-1"),
                DetailRow::new("Address", "https://example.org/notes"),
                DetailRow::new("Badges", "kept, signed"),
            ]
        );
    }
}
