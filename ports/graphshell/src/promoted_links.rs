// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Promoted link Resources: journaled captures through the owner's journal.
//! The read-only half (types, resolution, comparison, the withdraw rule) is
//! `graphshell_host::promoted_links`, re-exported here.
use crate::app::GraphshellApp;
use mere::model::author::Author;
use mere::model::{GraphScope, NodeProperty};
use muniment::Backend;
use scenograph::link::{LinkKey, LinkSource};
use std::collections::BTreeSet;
use uuid::Uuid;

pub use graphshell_host::promoted_links::{
    LinkDrift, PromotedLinkInspection, REVIEW_COMMENT, WriteCorrelation, compare, inspect, list,
    own_statement, resolve, source, withdraw_policy,
};

pub fn freeze<B: Backend + Clone>(
    app: &mut GraphshellApp<B>,
    key: &LinkKey,
    expected_source: &LinkSource,
    nonce: Uuid,
) -> Result<Uuid, String> {
    if app.host.link_source() != *expected_source {
        return Err("The source changed; reopen the link before freezing".into());
    }
    let (stratum, first, second) = resolve(app.host.graph(), key)?;
    let source = source(expected_source)?;
    // Preflight on a clone before the journal owns any captures.
    let owner = app.host.graph().clone().freeze_link_with_nonce(
        stratum,
        first,
        second,
        source.clone(),
        nonce,
    )?;
    app.host
        .mutate_product_graph(|graph| {
            graph.freeze_link_with_nonce(stratum, first, second, source, nonce)
        })
        .map_err(|e| e.to_string())??;
    Ok(owner)
}

pub fn comment<B: Backend + Clone>(
    app: &mut GraphshellApp<B>,
    owner: Uuid,
    text: &str,
    nonce: Uuid,
    at_ms: u64,
) -> Result<(), String> {
    app.host.graph().open_frozen_link(owner)?;
    if nonce.is_nil() || text.trim().is_empty() || text.len() > 16_384 {
        return Err("Enter a review comment of at most 16384 bytes".into());
    }
    let mut property = NodeProperty::new(REVIEW_COMMENT.into(), text.trim().into());
    property.statement_id = format!("urn:uuid:{nonce}");
    property.graph_scope = GraphScope::User;
    property.asserted_at_ms = Some(at_ms);
    // Attribution comes from the actual journal author inside the edit.
    app.host
        .mutate_product_graph(|graph| graph.append_resource_properties(owner, vec![property]))
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn can_withdraw<B: Backend + Clone>(
    app: &GraphshellApp<B>,
    target: &cambium::LinkMemberTarget,
) -> bool {
    if app.host.link_source() != target.source {
        return false;
    }
    let graph = app.host.graph();
    let Some((_, claim)) = graph.find_held_assertion(&target.assertion_id) else {
        return false;
    };
    let actor = Author::person(app.host.selected_persona().persona.clone()).asserter_iri();
    if !own_statement(&actor, claim) {
        return false;
    }
    let Ok((stratum, a, b)) = resolve(graph, &target.link) else {
        return false;
    };
    let Ok(from) = target.from.parse::<Uuid>() else {
        return false;
    };
    let Ok(to) = target.to.parse::<Uuid>() else {
        return false;
    };
    if BTreeSet::from([a, b]) != BTreeSet::from([from, to]) {
        return false;
    }
    crate::link_inspection::inspect_statement_at_owner(
        graph,
        &target.assertion_id,
        stratum,
        from,
        to,
    )
    .is_ok()
}

pub fn withdraw<B: Backend + Clone>(
    app: &mut GraphshellApp<B>,
    target: &cambium::LinkMemberTarget,
    at_ms: u64,
) -> Result<(), String> {
    if !can_withdraw(app, target) {
        return Err("Only a personal assertion authored by the current persona can be withdrawn at its exact source".into());
    }
    app.host
        .mutate_product_graph(|graph| {
            graph.withdraw_semantic_assertion(&target.assertion_id, Some(at_ms), None)
        })
        .map_err(|e| e.to_string())?
        .then_some(())
        .ok_or_else(|| "The assertion is no longer held".into())
}

#[cfg(test)]
#[path = "promoted_links/tests.rs"]
mod tests;
