// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(in super::super) fn dispatch_primary_context_press(
    host: &mut impl PrimaryPressAdmissionHost,
    button: MouseButton,
    hit: Option<crate::surface::HitResult>,
    at: (f32, f32),
) -> bool {
    use crate::surface::SurfaceKind;
    if button != MouseButton::Right
        || hit.is_some_and(|hit| matches!(hit.kind, SurfaceKind::Graph(_)))
    {
        return false;
    }
    // The pointer palette (D21): a page under the pointer offers its link.
    let link = hit.and_then(|hit| match hit.kind {
        SurfaceKind::Content(node) => host.pointer_context_link(hit).map(|url| (node, url)),
        _ => None,
    });
    dispatch_primary_action_press(host, Action::OmnibarOpenAt { at, link });
    true
}
