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
    let signed = match (&pending.release, &pending.signature_problem) {
        (Some(release), _) => format!(
            " — version {}, signed by {}",
            release.version, release.author
        ),
        (None, Some(why)) => format!(" — unsigned: {why}"),
        (None, None) => " — unsigned".to_string(),
    };
    let (verb, update) = match &pending.update_of {
        Some(update) => (
            "Update",
            update.why.as_ref().map(|why| format!(" — {why}")).unwrap_or_default(),
        ),
        None => ("Install", String::new()),
    };
    format!(
        "{verb} {} ({}) — grants: {}, own world{}{}{signed}{update} — Confirm",
        pending.label,
        pending.body.noun(),
        rings,
        wakes,
        deadband
    )
}
