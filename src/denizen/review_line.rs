use super::*;

pub fn review_line(pending: &PendingInstall) -> String {
    let rings = pending
        .rings
        .iter()
        .map(|r| r.name())
        .collect::<Vec<_>>()
        .join(", ");
    let wakes = match &pending.watch_url {
        Some(url) => match url.strip_prefix("every/") {
            Some(period) => format!(" — wakes on: every {period}"),
            None => format!(" — wakes on: {url}"),
        },
        None => String::new(),
    };
    let deadband = pending.deadband.map_or_else(String::new, |band| {
        format!(
            " — deadband: change >= {}, interval >= {} ms",
            band.minimum_change(),
            band.minimum_interval_ms()
        )
    });
    format!(
        "Install {} ({}) — grants: {}, own world{}{} — Confirm",
        pending.label,
        pending.body.noun(),
        rings,
        wakes,
        deadband
    )
}
