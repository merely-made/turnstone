// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The centre pill: the current page's address and its trust mark (D10, D20).
/// Activating it opens the address line over the same slot.
pub(super) fn address_pill(
    address: &str,
    trust: Option<crate::browse::TrustMark>,
    short: bool,
) -> ChromeView {
    let mut parts: Vec<ChromeView> = Vec::new();
    if let Some(mark) = trust {
        parts.push(Box::new(
            el::<_, ChromeState, ChromeIntent>(
                "span",
                if short && mark.warns() {
                    "!"
                } else if short && mark == crate::browse::TrustMark::PinnedCertificate {
                    "◆"
                } else {
                    mark.label()
                },
            )
            .attr("title", mark.label())
            .attr(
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
        el::<_, ChromeState, ChromeIntent>("span", address.to_string())
            .attr("class", "address-text"),
    ));
    Box::new(cambium::clickable(
        el::<_, ChromeState, ChromeIntent>("button", parts)
            .attr("class", "browser-status address-pill")
            .attr("title", address.to_owned())
            .attr("aria-label", address_name(address, trust)),
        |_: &mut ChromeState, _: PointerClick| ChromeIntent::Address,
    ))
}

/// Separate siblings keep editing the address and inspecting a page distinct.
pub(super) fn with_report(state: &ChromeState, pill: ChromeView) -> ChromeView {
    let button = super::toolbar::Item::popup(
        "page.connection-report",
        "info",
        "Connection report",
        ChromeMenu::ConnectionReport,
    )
    .button(state);
    Box::new(el("div", (button, pill)).attr("class", "address-with-report"))
}

fn address_name(address: &str, trust: Option<crate::browse::TrustMark>) -> String {
    match trust {
        Some(mark) => format!("Address: {address}, {}", mark.label()),
        None => format!("Address: {address}"),
    }
}

pub(super) fn compact_address(state: &ChromeState) -> ChromeView {
    let name = address_name(
        state
            .address
            .as_deref()
            .unwrap_or("Search or enter address"),
        state.trust,
    );
    let mut parts: Vec<ChromeView> = vec![Box::new(
        el(
            "span",
            (
                el("span", ()).attr("class", "shell-icon-part shell-icon-part-0"),
                el("span", ()).attr("class", "shell-icon-part shell-icon-part-1"),
            ),
        )
        .attr("class", "shell-activity-mark shell-mark-search")
        .attr("aria-hidden", "true"),
    )];
    if state.trust.is_some_and(|mark| mark.warns()) {
        parts.push(Box::new(
            el("span", "!")
                .attr("class", "address-trust-warn")
                .attr("title", "Not encrypted"),
        ));
    }
    parts.push(Box::new(
        el("span", "Search or enter address")
            .attr("class", "action-hint")
            .attr("aria-hidden", "true"),
    ));
    Box::new(cambium::clickable(
        el("button", parts)
            .attr("class", "browser-status address-pill address-compact")
            .attr("title", name.clone())
            .attr("aria-label", name)
            .attr("aria-expanded", state.open.to_string()),
        |_: &mut ChromeState, _: PointerClick| ChromeIntent::Address,
    ))
}
