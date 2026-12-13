// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

pub fn is_knot_address(address: &str) -> bool {
    if inker::engine::is_retired_knot_format(address, None) {
        return false;
    }
    let lower = address.to_ascii_lowercase();
    if lower.starts_with("knot:") {
        return true;
    }
    let base = lower.split(['?', '#']).next().unwrap_or(&lower);
    let local = base.starts_with("file:") || !base.contains("://");
    local && [".djot", ".md", ".markdown", ".mkd", ".mdown"]
        .iter()
        .any(|extension| base.ends_with(*extension))
}
