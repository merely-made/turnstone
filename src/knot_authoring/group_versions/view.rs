// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn control(label: &'static str, action: Action) -> AuthoringView {
    Box::new(
        button(label, move |state: &mut AuthoringState, _| {
            state.requests.push(AuthoringRequest::GroupVersion(action));
        })
        .attr("class", "knot-effect"),
    )
}

pub(in crate::knot_authoring) fn view(state: &AuthoringState) -> AuthoringView {
    let p = &state.group_versions;
    let toggle = control(
        if p.open {
            "Close Place version access"
        } else {
            "Place version access"
        },
        Action::Toggle,
    );
    if !p.open {
        return toggle;
    }
    let notice = p
        .notice
        .as_ref()
        .map(|notice| el("div", notice.clone()).attr("aria-live", "polite"));
    let reviewed = p.preview.as_ref().map(|preview| {
        el("pre", preview.summary.clone()).attr("aria-label", "Version and recipient review")
    });
    let authority = p.authority.as_ref().map(|(request, _)| {
        let confirm = match request.edit {
            AuthorityEdit::Grant => control("Confirm read grant", Action::ConfirmGrant),
            AuthorityEdit::Withdraw => {
                control("Confirm withdrawal and rotation", Action::ConfirmWithdrawal)
            },
        };
        let expiry = request
            .lifetime_ms
            .map(|duration| format!(" • expires after {} h", duration / 3_600_000))
            .unwrap_or_else(|| {
                if request.edit == AuthorityEdit::Grant {
                    " • no expiry".into()
                } else {
                    String::new()
                }
            });
        el(
            "div",
            (
                el(
                    "pre",
                    format!(
                        "{}\nVersion {}\nCopy {}{}",
                        review_destination(request.scope.moot, request.person),
                        request.scope.version,
                        request.scope.capture.to_hex(),
                        expiry,
                    ),
                ),
                confirm,
            ),
        )
    });
    let opened = p.opened.as_ref().map(|version| {
        let capture = &version.capture;
        let context = capture.context.scope();
        let parts: Vec<_> = capture
            .working
            .parts
            .iter()
            .map(|(role, part)| {
                el("pre", String::from_utf8_lossy(&part.bytes).into_owned())
                    .attr("aria-label", format!("Read-only kept source: {role}"))
            })
            .collect();
        let facets: Vec<_> = capture
            .owned_facets
            .iter()
            .map(|(role, part)| {
                let text = std::str::from_utf8(&part.bytes)
                    .map(str::to_string)
                    .unwrap_or_else(|_| format!("{} bytes (binary)", part.bytes.len()));
                el("div", (el("strong", role.clone()), el("pre", text)))
            })
            .collect();
        let evidence: Vec<_> = capture
            .evidence
            .iter()
            .map(|(role, record)| {
                let output = std::str::from_utf8(&record.output.bytes)
                    .map(str::to_string)
                    .unwrap_or_else(|_| {
                        format!("{} bytes (binary output)", record.output.bytes.len())
                    });
                let inputs = record
                    .inputs
                    .iter()
                    .map(|(role, part)| format!("{role}: {} bytes", part.bytes.len()))
                    .collect::<Vec<_>>()
                    .join("\n");
                el(
                    "div",
                    (
                        el("strong", role.clone()),
                        el(
                            "pre",
                            format!(
                                "{:?} • {} {}\nSource {}\nRevision {}\n{} bytes of retained settings",
                                record.kind,
                                record.extractor,
                                record.version,
                                record.source.to_hex(),
                                record.revision,
                                record.settings.len(),
                            ),
                        ),
                        el("pre", inputs),
                        el("pre", output),
                    ),
                )
            })
            .collect();
        el("div", (
            el("h4", "Shared kept version · read-only"),
            el("pre", format!(
                "Version {}\nSource format: {}\nDomain: {}\nRevision: {}\nSelection: {}\nEvidence profile: {}",
                version.scope.version, capture.binding.format,
                context.domain, context.revision, context.selection, capture.evidence_profile,
            )),
            el("div", parts),
            el("div", (el("h4", "Owned facets"), el("div", facets))),
            (!evidence.is_empty())
                .then(|| el("div", (el("h4", "Retained interpretation"), el("div", evidence)))),
            el("div", (el("h4", "Retained RDF"), el("pre", version.rdf.clone()))),
        ))
    });
    Box::new(
        el(
            "div",
            (
                toggle,
                el(
                    "div",
                    (
                        field("Active Place id", |p| &mut p.place),
                        field("Reader Personae root", |p| &mut p.person),
                        field("Grant duration in hours (blank: no expiry)", |p| {
                            &mut p.lifetime
                        }),
                    ),
                )
                .attr("class", "knot-toolbar knot-access-fields"),
                el(
                    "div",
                    (
                        field("Input artifact path", |p| &mut p.input),
                        field("New output path", |p| &mut p.output),
                        field("New receipt path (optional)", |p| &mut p.receipt),
                    ),
                )
                .attr("class", "knot-toolbar knot-access-fields"),
                el(
                    "div",
                    (
                        control("Review kept version for reader", Action::Review),
                        control("Review read grant", Action::ReviewGrant),
                        authority,
                        control("Save version offer", Action::Offer),
                        control("Seal and save for reader", Action::Share),
                        control("Review withdrawal", Action::ReviewWithdrawal),
                        control(
                            "Review withdrawal from signed offer",
                            Action::ReviewOfferedWithdrawal,
                        ),
                    ),
                )
                .attr("class", "knot-toolbar"),
                el(
                    "div",
                    (
                        control("Prepare version prekey", Action::PrepareReader),
                        control("Open shared version", Action::Open),
                        control("Verify replacement receipt", Action::Acknowledge),
                    ),
                )
                .attr("class", "knot-toolbar"),
                (notice, reviewed, opened),
            ),
        )
        .attr("class", "knot-access-panel"),
    )
}

fn field(label: &'static str, field: fn(&mut Panel) -> &mut TextInput) -> AuthoringView {
    Box::new(lens(
        move |input: &mut TextInput| {
            el(
                "label",
                (
                    el("span", label).attr("class", "knot-access-label"),
                    cambium::text_field(input),
                ),
            )
        },
        move |state: &mut AuthoringState| field(&mut state.group_versions),
    ))
}
