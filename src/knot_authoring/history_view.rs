use super::*;

fn version_rows(entries: &[(String, String)]) -> Vec<AuthoringView> {
    entries
        .iter()
        .map(|(id, label)| {
            let request = AuthoringRequest::OpenVersion {
                id: id.clone(),
                label: label.clone(),
            };
            Box::new(button(
                format!("Open kept version: {label}"),
                move |state: &mut AuthoringState, _: PointerClick| {
                    state.requests.push(request.clone());
                },
            )) as AuthoringView
        })
        .collect()
}

pub(super) fn view(state: &AuthoringState) -> Option<AuthoringView> {
    let entries = state.kept_versions.as_ref()?;
    let earlier: Vec<AuthoringView> = state
        .earlier_histories
        .iter()
        .enumerate()
        .map(|(index, (candidate, versions))| {
            Box::new(el(
                "div",
                (
                    el("div", candidate.label()),
                    button(
                        "Continue this history",
                        move |state: &mut AuthoringState, _: PointerClick| {
                            state
                                .requests
                                .push(AuthoringRequest::SettleHistory { earlier: Some(index) });
                        },
                    )
                    .attr("class", "knot-continue-history"),
                    version_rows(versions),
                ),
            )) as AuthoringView
        })
        .collect();
    let undecided = (!earlier.is_empty()).then(|| {
        el(
            "div",
            (
                el(
                    "div",
                    "This file may continue an earlier history. Nothing is joined until you choose.",
                ),
                earlier,
                button(
                    "Start a separate history",
                    |state: &mut AuthoringState, _: PointerClick| {
                        state
                            .requests
                            .push(AuthoringRequest::SettleHistory { earlier: None });
                    },
                )
                .attr("class", "knot-separate-history"),
            ),
        )
        .attr("aria-label", "Earlier histories")
    });
    Some(Box::new(el(
        "div",
        (
            undecided,
            state.exchanged.clone().map(|line| el("div", line)),
            entries.is_empty().then(|| el("div", "No kept versions")),
            version_rows(entries),
            state
                .lineage
                .iter()
                .map(|line| Box::new(el("div", line.clone())) as AuthoringView)
                .collect::<Vec<_>>(),
            evidence(state),
            button(
                "Close version history",
                |state: &mut AuthoringState, _: PointerClick| {
                    state.kept_versions = None;
                    state.earlier_histories.clear();
                },
            ),
        ),
    )))
}

fn evidence(state: &AuthoringState) -> Option<AuthoringView> {
    if state.offered.is_empty() {
        return None;
    }
    let rows: Vec<AuthoringView> = state
        .offered
        .iter()
        .map(|offer| {
            if offer.usual {
                return Box::new(el("div", format!("Usually kept: {}", offer.label)))
                    as AuthoringView;
            }
            let (id, keep) = (offer.id.clone(), !offer.chosen);
            let label = if offer.chosen {
                format!("Leave out of the next version: {}", offer.label)
            } else {
                format!("Add to the next version: {}", offer.label)
            };
            Box::new(
                button(label, move |state: &mut AuthoringState, _: PointerClick| {
                    state.requests.push(AuthoringRequest::ChooseEvidence {
                        id: id.clone(),
                        keep,
                    });
                })
                .attr("class", "knot-choose-evidence"),
            ) as AuthoringView
        })
        .collect();
    Some(Box::new(
        el("div", (el("div", "Results you can keep"), rows))
            .attr("aria-label", "Results for the next version"),
    ))
}

pub(super) fn relations(state: &AuthoringState) -> Option<AuthoringView> {
    use crate::document_versions::relations::{Change, Side};
    let (version, ..) = state.opened_version.as_ref()?;
    if state.review.relations.is_empty() {
        return None;
    }
    let groups: Vec<AuthoringView> = [
        (Side::Outgoing, "Outgoing relationships"),
        (Side::Incoming, "Incoming relationships"),
        (Side::Passage, "Passage relationships"),
    ]
    .into_iter()
    .filter_map(|(side, title)| {
        let rows: Vec<AuthoringView> = state
            .review
            .relations
            .iter()
            .enumerate()
            .filter(|(_, difference)| difference.side == side)
            .map(|(index, difference)| {
                let version = version.clone();
                let action = match &difference.choice {
                    Ok(choice) => Box::new(
                        button(
                            match choice.change {
                                Change::PutBack => "Put back",
                                Change::Remove { .. } => "Remove",
                            },
                            move |state: &mut AuthoringState, _: PointerClick| {
                                state.requests.push(AuthoringRequest::ChangeRelation {
                                    version: version.clone(),
                                    index,
                                });
                            },
                        )
                        .attr("class", "knot-change-relation"),
                    ) as AuthoringView,
                    Err(reason) => Box::new(el("div", reason.clone())) as AuthoringView,
                };
                Box::new(el("div", (el("div", difference.line.clone()), action))) as AuthoringView
            })
            .collect();
        (!rows.is_empty()).then(|| {
            Box::new(el(
                "div",
                (el("div", title).attr("class", "knot-heading"), rows),
            )) as AuthoringView
        })
    })
    .collect();
    Some(Box::new(el("div", groups).attr(
        "aria-label",
        "Relationship differences, changed one at a time",
    )))
}
