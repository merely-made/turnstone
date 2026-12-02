// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn saved_revision_labels_only_add_ids_when_the_labels_collide() {
    let choices = vec![
        RevisionChoice {
            id: Uuid::from_u128(1),
            cursor: 3,
            shapes: "Turtle first.ttl".into(),
        },
        RevisionChoice {
            id: Uuid::from_u128(2),
            cursor: 3,
            shapes: "Turtle second.ttl".into(),
        },
    ];
    assert_eq!(
        revision_label(&choices[0], &choices),
        "View saved revision 3 · Turtle first.ttl"
    );
    let mut duplicates = choices;
    duplicates[1].shapes = duplicates[0].shapes.clone();
    assert_ne!(
        revision_label(&duplicates[0], &duplicates),
        revision_label(&duplicates[1], &duplicates)
    );
}
