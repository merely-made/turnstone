// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The centre pill: the current page's address and its trust mark (D10, D20).
/// Activating it opens the address line over the same slot.
pub(super) fn address_pill(address: &str, trust: Option<crate::browse::TrustMark>) -> ChromeView {
    let mut parts: Vec<ChromeView> = Vec::new();
    if let Some(mark) = trust {
        parts.push(Box::new(
            el::<_, ChromeState, ChromeIntent>("span", mark.label().to_string()).attr(
                "class",
                if mark.warns() {
                    "address-trust address-trust-warn"
                } else {
                    "address-trust"
                },
            ),
        ));
    }
    parts.push(Box::new(
        el::<_, ChromeState, ChromeIntent>("span", address.to_string()).attr("class", "address-text"),
    ));
    Box::new(on_click(
        el::<_, ChromeState, ChromeIntent>("button", parts)
            .attr("class", "browser-status address-pill")
            .attr("aria-label", format!("Address: {address}")),
        |_: &mut ChromeState, _: PointerClick| ChromeIntent::Address,
    ))
}
