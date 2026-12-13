// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::document_review::{self as client, Action, Reply};
use crate::document_versions::paired as owner;
use pandect::document::{
    Source,
    profile::schema,
    review::{
        Outcome, Review,
        paired::{Command, DraftEdit, GrantOffer},
        signed::Audience,
    },
};

fn control(label: impl Into<String>, action: Action) -> AuthoringView {
    Box::new(
        button(label.into(), move |state: &mut AuthoringState, _| {
            state
                .requests
                .push(AuthoringRequest::Review(action.clone()));
        })
        .attr("class", "knot-effect"),
    )
}

fn disposition(review: &Review, local: pandect::document::review::signed::Actor) -> &'static str {
    let applied = review.receipts().next().is_some();
    match (review.outcome(), applied) {
        (Outcome::Conflict, true) => "Conflict; an edit is already applied",
        (Outcome::Conflict, false) => "Conflicting decisions",
        (Outcome::Refused, true) => "Refused; the earlier edit remains applied",
        (_, true) => "Applied",
        (Outcome::Accepted, false)
            if review
                .proposal()
                .draft_edit()
                .is_ok_and(|edit| edit.owner == local) =>
        {
            "Accepted; ready on the owning device"
        },
        (Outcome::Accepted, false) => "Accepted, awaiting owner",
        (Outcome::Refused, false) => "Refused",
        (Outcome::Pending, false) => "Awaiting review",
    }
}

pub(super) fn view(state: &AuthoringState) -> AuthoringView {
    let panel = &state.petitions;
    let toolbar = control(
        if panel.open {
            "Close review"
        } else {
            "Review proposals"
        },
        Action::Toggle,
    );
    if !panel.open {
        return toolbar;
    }
    let notice = panel
        .notice
        .as_ref()
        .map(|s| el("div", s.clone()).attr("aria-live", "polite"));
    let rows = panel.listing.as_ref().map(|listing| {
        listing
            .reviews
            .iter()
            .filter_map(|review| {
                let id = review.proposal().digest().ok()?;
                let label = format!(
                    "{} · {}",
                    disposition(review, listing.local),
                    review.proposal().document
                );
                Some(control(label, Action::Select(id)))
            })
            .collect::<Vec<_>>()
    });
    let detail = panel.listing.as_ref().and_then(|listing| {
        let selected = panel.selected?;
        listing
            .reviews
            .iter()
            .find(|r| r.proposal().digest().ok() == Some(selected))
            .and_then(|review| proposal_view(review, listing.local, panel).ok())
    });
    let packet = lens(
        |input: &mut cambium::TextInput| cambium::text_field(input),
        |state: &mut AuthoringState| &mut state.petitions.packet,
    );
    let petitioner = lens(
        |input: &mut cambium::TextInput| cambium::text_field(input),
        |state: &mut AuthoringState| &mut state.petitions.petitioner,
    );
    let actions = (!panel.busy()).then(|| {
        (
            control("Import signed proposal", Action::Import),
            control("Sign proposal from this draft", Action::Sign),
            control("Grant review for this draft", Action::Grant),
            (panel.last_grant.is_some()
                || client::tagged(panel.packet.text(), client::GRANT_PACKET))
            .then(|| control("Revoke this grant", Action::Revoke)),
        )
    });
    Box::new(
        el(
            "section",
            (
                toolbar,
                (!panel.busy()).then(|| control("Refresh review", Action::Refresh)),
                notice,
                (rows, detail),
                (
                    el("div", "Review grant or signed proposal"),
                    el("div", packet).attr("class", "knot-proposal-packet"),
                    (!panel.busy()).then(|| control("Paste review packet", Action::PastePacket)),
                    (!panel.busy() && !panel.packet.text().is_empty())
                        .then(|| control("Copy review packet", Action::CopyPacket)),
                ),
                (el("div", "Petitioner's public key"), petitioner, actions),
            ),
        )
        .attr("class", "knot-access-panel")
        .attr("aria-label", "Document review"),
    )
}

fn proposal_view(
    review: &Review,
    local: pandect::document::review::signed::Actor,
    panel: &client::Panel,
) -> Result<AuthoringView, String> {
    let proposal = review.proposal();
    let edit: DraftEdit = proposal.draft_edit()?;
    let digest = proposal.digest()?;
    let heads = review.heads();
    let decide = !panel.busy() && matches!(review.outcome(), Outcome::Pending | Outcome::Conflict);
    let reconcile = review.outcome() == Outcome::Conflict;
    let evidence = review
        .decisions()
        .map(|(id, d)| {
            el(
                "div",
                format!(
                    "{} · {} · device {}{}",
                    if d.accept { "Accept" } else { "Refuse" },
                    d.approver,
                    d.signer,
                    if heads.contains(id) {
                        ""
                    } else {
                        " · reconciled"
                    }
                ),
            )
        })
        .collect::<Vec<_>>();
    let draft = std::str::from_utf8(&edit.source.parts[&edit.source.entry].bytes)
        .map_err(|e| e.to_string())?;
    let applied = review
        .receipts()
        .map(|r| el("div", format!("Applied edit: {}", r.operation)))
        .collect::<Vec<_>>();
    let choose = |accept| Action::Decide {
        proposal: digest,
        heads: heads.clone(),
        accept,
    };
    let missing_receipt =
        edit.owner == local && review.receipts().next().is_none() && !panel.busy();
    let may_compare = missing_receipt && review.outcome() == Outcome::Accepted;
    let compared = panel.comparison.as_ref().filter(|(id, _, _)| *id == digest);
    Ok(Box::new(
        el(
            "section",
            (
                el("div", disposition(review, local)),
                el("div", format!("Petitioner: {}", proposal.petitioner)),
                el("pre", draft.to_owned()).attr("aria-label", "Proposed draft"),
                edit.facets.as_ref().map(|f| {
                    el(
                        "div",
                        if f.is_empty() {
                            "Remove the owned facets".into()
                        } else {
                            format!("Replace {} owned facets", f.len())
                        },
                    )
                }),
                evidence,
                applied,
                decide.then(|| {
                    control(
                        if reconcile {
                            "Reconcile as accepted"
                        } else {
                            "Accept"
                        },
                        choose(true),
                    )
                }),
                decide.then(|| {
                    control(
                        if reconcile {
                            "Reconcile as refused"
                        } else {
                            "Refuse"
                        },
                        choose(false),
                    )
                }),
                may_compare.then(|| control("Compare with live draft", Action::Compare(digest))),
                compared.map(|(_, source, facets)| {
                    (
                        el("pre", source.clone()).attr("aria-label", "Current live draft"),
                        facets.then(|| el("div", "The proposal also changes owned facets.")),
                    )
                }),
                (may_compare && compared.is_some())
                    .then(|| control("Apply to live draft", Action::Apply(digest))),
                (missing_receipt && review.outcome() != Outcome::Pending)
                    .then(|| control("Resend local edit receipt", Action::Resend(digest))),
            ),
        )
        .attr("aria-label", "Selected proposal"),
    ))
}

impl KnotDocumentSession {
    pub(super) fn review_request(&mut self, action: Action) {
        if action == Action::Toggle {
            self.runner.update(|s| s.petitions.toggle());
            if self.runner.state().petitions.open {
                self.review_request(Action::Refresh);
            }
            return;
        }
        if !self.runner.state().petitions.open {
            return;
        }
        if let Action::Select(id) = action {
            self.runner.update(|s| {
                s.petitions.selected = Some(id);
                s.petitions.comparison = None;
            });
            return;
        }
        if self.runner.state().petitions.busy() {
            return;
        }
        if let Err(reason) = self.start_review_request(action) {
            self.runner.update(|s| s.petitions.notice = Some(reason));
        }
    }

    fn start_review_request(&mut self, action: Action) -> Result<(), String> {
        let panel = &self.runner.state().petitions;
        let wake = self.review_wake();
        let task: Box<dyn FnOnce() -> Result<Reply, String> + Send> = match action {
            Action::Refresh => Box::new(|| client::remotely(None).map(Reply::Read)),
            Action::Decide {
                proposal,
                heads,
                accept,
            } => Box::new(move || {
                client::remotely(Some(Command::Decide {
                    proposal,
                    heads,
                    accept,
                }))
                .map(Reply::Read)
            }),
            Action::Apply(id) => {
                Box::new(move || client::remotely(None).map(|list| Reply::Apply(list, id)))
            },
            Action::Compare(id) => {
                let (bridge, path, draft) = self.review_inputs()?;
                Box::new(move || {
                    let listing = client::remotely(None)?;
                    let review = find(&listing, id)?;
                    let (source, facets) = owner::compare(
                        &bridge,
                        &path,
                        draft,
                        review,
                        Audience(listing.audience),
                        listing.local,
                    )?;
                    Ok(Reply::Compared(id, source, facets))
                })
            },
            Action::Resend(id) => {
                let (bridge, path, _) = self.review_inputs()?;
                Box::new(move || {
                    let listing = client::remotely(None)?;
                    let receipt =
                        owner::receipt(&bridge, &path, find(&listing, id)?, listing.local)?;
                    client::deliver(receipt)
                })
            },
            Action::Import => {
                let packet = panel.packet.text().to_owned();
                Box::new(move || client::import(&packet))
            },
            Action::CopyPacket => {
                let packet = panel.packet.text().to_owned();
                Box::new(move || client::copy_packet(packet))
            },
            Action::PastePacket => Box::new(client::paste_packet),
            Action::Grant => {
                let petitioner = parse_principal(panel.petitioner.text())?;
                let (bridge, path, draft) = self.review_inputs()?;
                Box::new(move || {
                    let listing = client::remotely(None)?;
                    owner::grant(
                        &bridge,
                        &path,
                        draft,
                        Audience(listing.audience),
                        listing.local,
                        petitioner,
                    )
                    .map(Reply::Grant)
                })
            },
            Action::Revoke => {
                let id = if client::tagged(panel.packet.text(), client::GRANT_PACKET) {
                    client::parse::<GrantOffer>(panel.packet.text(), client::GRANT_PACKET)?.id
                } else {
                    panel
                        .last_grant
                        .as_ref()
                        .ok_or("no review grant is selected")?
                        .id
                };
                let (bridge, _, _) = self.review_inputs()?;
                Box::new(move || {
                    owner::revoke(&bridge, id).map(|()| Reply::Notice("Review grant revoked"))
                })
            },
            Action::Sign => {
                let offer: GrantOffer = client::parse(panel.packet.text(), client::GRANT_PACKET)?;
                let bridge = self
                    .hub
                    .checkpoint_hooks
                    .lock()
                    .map_err(|e| e.to_string())?
                    .clone()
                    .ok_or("unlock the petitioner's custody to sign")?;
                let text = self.runner.state().editor.source().as_bytes().to_vec();
                let format = self
                    .runner
                    .state()
                    .format
                    .ok_or("this editor has no native document format")?;
                Box::new(move || {
                    let listing = client::remotely(None)?;
                    let draft = Source::single(schema(format.media_type()), text);
                    let proposal = owner::petition(&bridge, &offer, listing.local, draft)?;
                    client::package(client::PROPOSAL_PACKET, &proposal).map(Reply::Packet)
                })
            },
            Action::Toggle | Action::Select(_) => return Ok(()),
        };
        self.runner.update(move |s| s.petitions.run(wake, task));
        Ok(())
    }

    pub(super) fn poll_review(&mut self) -> bool {
        if !self.runner.state().petitions.open {
            return false;
        }
        if let Some(reply) = self.runner.state().petitions.take() {
            self.runner.update(|s| s.petitions.complete());
            self.finish_review(reply);
            return true;
        }
        if self.runner.state().petitions.due() {
            self.review_request(Action::Refresh);
            return true;
        }
        false
    }

    fn finish_review(&mut self, reply: Result<Reply, String>) {
        match reply {
            Ok(Reply::Apply(listing, id)) => {
                let result = find(&listing, id).and_then(|review| {
                    self.apply_review(review, Audience(listing.audience), listing.local)
                });
                match result {
                    Ok(receipt) => {
                        let wake = self.review_wake();
                        self.runner.update(|s| {
                            s.petitions.notice =
                                Some("Applied to the draft; recording the paired receipt…".into());
                            s.petitions.run(wake, move || client::deliver(receipt));
                        });
                    },
                    Err(reason) => self.runner.update(|s| s.petitions.notice = Some(reason)),
                }
            },
            Ok(Reply::Read(listing)) => self.runner.update(|s| s.petitions.listing = Some(listing)),
            Ok(Reply::Compared(id, source, facets)) => self
                .runner
                .update(|s| s.petitions.comparison = Some((id, source, facets))),
            Ok(Reply::Delivered(listing)) => self.runner.update(|s| {
                s.petitions.listing = Some(listing);
                s.petitions.notice = Some("Applied to the draft. Save separately.".into());
            }),
            Ok(Reply::Grant(grant)) => match client::package(client::GRANT_PACKET, &grant) {
                Ok(packet) => self.runner.update(|s| {
                    s.petitions.last_grant = Some(grant);
                    s.petitions.packet = cambium::TextInput::new(packet);
                    s.petitions.notice = Some("Grant ready to pass to the named petitioner".into());
                }),
                Err(reason) => self.runner.update(|s| s.petitions.notice = Some(reason)),
            },
            Ok(Reply::Notice(notice)) => self
                .runner
                .update(|s| s.petitions.notice = Some(notice.into())),
            Ok(Reply::Packet(packet)) => self
                .runner
                .update(|s| s.petitions.packet = cambium::TextInput::new(packet)),
            Err(error) => self.runner.update(|s| s.petitions.unavailable(error)),
        }
    }
}

fn find(
    listing: &pandect::document::review::paired::Listing,
    id: eidetic::Hash,
) -> Result<&Review, String> {
    listing
        .reviews
        .iter()
        .find(|review| review.proposal().digest().ok() == Some(id))
        .ok_or_else(|| "proposal is unavailable".into())
}

fn parse_principal(value: &str) -> Result<[u8; 32], String> {
    let hash = eidetic::Hash::parse(&format!("blake3:{}", value.trim()))
        .map_err(|_| "enter a 32-byte public key in hexadecimal".to_string())?;
    Ok(*hash.as_bytes())
}
