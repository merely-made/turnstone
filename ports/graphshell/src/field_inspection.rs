// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Held field/coupling reads and authored-region discovery, re-exported from
//! `graphshell_host::field_inspection` with the port's `FormeWorkspace` helper.

pub use graphshell_host::field_inspection::*;

#[cfg(test)]
use kernel::graph::{
    Coupling, CouplingId, CouplingResponse, Field, FieldDefinition, FieldExtent, FieldId, Graph,
};
#[cfg(test)]
use uuid::Uuid;

#[cfg(feature = "workspace-editor")]
pub fn inspect_forme(
    workspace: &crate::forme_workspace::FormeWorkspace,
    expected: uuid::Uuid,
) -> Result<FormeInspection, String> {
    if workspace.document.id.as_uuid() != expected {
        return Err(format!("Forme {expected} is no longer presented here"));
    }
    Ok(FormeInspection {
        id: expected,
        graph_id: workspace.document.graph_id,
        label: workspace.document.label.clone(),
        bounds: workspace.bounds,
        locked: workspace.locked,
        visible: workspace.visible,
        members: workspace.members(),
        arrangement: serde_json::to_value(&workspace.document.arrangement)
            .map_err(|error| format!("Cannot disclose this forme's arrangement: {error}"))?,
    })
}

#[cfg(test)]
#[path = "field_inspection/tests.rs"]
mod tests;
