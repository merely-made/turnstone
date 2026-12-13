// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The kept-version exchange controls. Place, not the tile, owns the keys.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cambium::TextInput;

use super::*;
use crate::document_versions::Bridge;
use crate::place::{
    PlaceId,
    version::{KeptVersionAction, KeptVersionResult, KeptVersionScope, review_destination},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Toggle,
    Review,
    ReviewGrant,
    ConfirmGrant,
    Offer,
    PrepareReader,
    Share,
    Open,
    Acknowledge,
    ReviewWithdrawal,
    ReviewOfferedWithdrawal,
    ConfirmWithdrawal,
}

struct Preview {
    id: String,
    destination: String,
    summary: String,
    guard: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthorityEdit {
    Grant,
    Withdraw,
}

struct PendingAuthority {
    edit: AuthorityEdit,
    scope: KeptVersionScope,
    person: [u8; 32],
    lifetime_ms: Option<u64>,
    offer: Option<PathBuf>,
}

struct PendingOffer {
    place: PlaceId,
    person: [u8; 32],
    path: PathBuf,
}

struct Binding(u64);

impl Default for Binding {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

struct OpenedVersion {
    scope: KeptVersionScope,
    copy_digest: eidetic::Hash,
    capture: Box<pandect::document::Capture>,
    rdf: String,
    checked_at: Instant,
}

#[derive(Default)]
pub(crate) struct Panel {
    binding: Binding,
    open: bool,
    place: TextInput,
    person: TextInput,
    input: TextInput,
    output: TextInput,
    receipt: TextInput,
    lifetime: TextInput,
    preview: Option<Preview>,
    pending: Option<PendingAuthority>,
    pending_offer: Option<PendingOffer>,
    authority: Option<(PendingAuthority, proofs::Digest)>,
    opened: Option<OpenedVersion>,
    pub(crate) notice: Option<String>,
}

impl Panel {
    pub(crate) fn binding(&self) -> u64 {
        self.binding.0
    }

    pub(crate) fn recheck_due(&self) -> Option<(PlaceId, KeptVersionAction)> {
        let version = self.opened.as_ref()?;
        (version.checked_at.elapsed() >= Duration::from_secs(1)).then_some((
            version.scope.moot,
            KeptVersionAction::ValidateOpen {
                scope: version.scope,
                copy_digest: version.copy_digest,
            },
        ))
    }

    pub(crate) fn invalidate_opened(&mut self, reason: String) -> bool {
        if self.opened.take().is_some() {
            self.notice = Some(reason);
            return true;
        }
        false
    }

    pub(crate) fn complete(&mut self, result: Result<KeptVersionResult, String>) {
        let pending = self.pending.take();
        let pending_offer = self.pending_offer.take();
        if matches!(result, Ok(KeptVersionResult::Current)) {
            if let Some(version) = &mut self.opened {
                version.checked_at = Instant::now();
            }
            return;
        }
        self.notice = Some(match result {
            Ok(KeptVersionResult::Authority(revision)) => {
                if let Some(request) = pending
                    && self.open
                {
                    let message = match request.edit {
                        AuthorityEdit::Grant => {
                            "Confirm the read grant for this person and version."
                        },
                        AuthorityEdit::Withdraw => {
                            "Confirm withdrawal and rotation for this person and version."
                        },
                    };
                    self.authority = Some((request, revision));
                    message.into()
                } else {
                    return;
                }
            },
            Ok(KeptVersionResult::Written(status)) => status,
            Ok(KeptVersionResult::WithdrawalReview {
                scope,
                person,
                expected,
            }) => {
                let Some(offer) = pending_offer else { return };
                if !self.open || offer.place != scope.moot || offer.person != person {
                    return;
                }
                self.authority = Some((
                    PendingAuthority {
                        edit: AuthorityEdit::Withdraw,
                        scope,
                        person,
                        lifetime_ms: None,
                        offer: Some(offer.path),
                    },
                    expected,
                ));
                "Confirm the exact version withdrawal located by your signed offer.".into()
            },
            Ok(KeptVersionResult::Opened {
                scope,
                copy_digest,
                capture,
            }) => {
                if self.open {
                    let rdf = capture
                        .context
                        .export_rdf(mere::checkpoint::Syntax::TriG)
                        .unwrap_or_else(|error| format!("Could not display retained RDF: {error}"));
                    self.opened = Some(OpenedVersion {
                        scope,
                        copy_digest,
                        capture,
                        rdf,
                        checked_at: Instant::now(),
                    });
                }
                "Verified shared version opened read-only".into()
            },
            Ok(KeptVersionResult::Current) => unreachable!(),
            Err(error) => error,
        });
    }

    fn selected_copy(
        &self,
        place: PlaceId,
        person: [u8; 32],
        kept_id: Option<&str>,
        bridge: &Bridge,
    ) -> Result<(KeptVersionScope, Vec<u8>), String> {
        let preview = self
            .preview
            .as_ref()
            .ok_or("Review this version and recipient first")?;
        let destination = review_destination(place, person);
        if kept_id != Some(preview.id.as_str()) || preview.destination != destination {
            return Err("The selected version or person changed; review it again".into());
        }
        let (version, capture, archive) =
            bridge.group_copy(&preview.id, &destination, &preview.guard)?;
        Ok((
            KeptVersionScope {
                moot: place,
                version,
                capture,
            },
            archive,
        ))
    }
}

pub(crate) fn prepare(
    panel: &mut Panel,
    action: Action,
    kept_id: Option<&str>,
    bridge: &Bridge,
) -> Result<Option<(PlaceId, KeptVersionAction)>, String> {
    if matches!(action, Action::Toggle) {
        if panel.open {
            *panel = Panel::default();
        } else {
            panel.open = true;
        }
        return Ok(None);
    }
    let place = PlaceId::try_from(panel.place.text().trim().to_string())
        .map_err(|_| "Enter the active Place id")?;
    let input = PathBuf::from(panel.input.text().trim());
    let output = PathBuf::from(panel.output.text().trim());
    let command = match action {
        Action::Toggle => unreachable!(),
        Action::PrepareReader => KeptVersionAction::PrepareReader {
            offer: input,
            destination: output,
        },
        Action::Open => {
            panel.opened = None;
            KeptVersionAction::Open {
                delivery: input,
                verified_receipt: (!panel.receipt.text().trim().is_empty())
                    .then(|| PathBuf::from(panel.receipt.text().trim())),
            }
        },
        Action::Acknowledge => KeptVersionAction::Acknowledge { receipt: input },
        Action::ReviewOfferedWithdrawal => {
            let person = selected_person(panel)?;
            panel.authority = None;
            panel.pending_offer = Some(PendingOffer {
                place,
                person,
                path: input.clone(),
            });
            KeptVersionAction::ReviewOfferedWithdrawal {
                offer: input,
                person,
            }
        },
        Action::ConfirmWithdrawal
            if panel
                .authority
                .as_ref()
                .is_some_and(|(request, _)| request.offer.is_some()) =>
        {
            let (request, expected) = panel.authority.take().expect("reviewed offer");
            let person = selected_person(panel)?;
            if request.scope.moot != place
                || request.person != person
                || request.offer.as_ref() != Some(&input)
            {
                return Err("The reviewed Place, reader or offer changed".into());
            }
            KeptVersionAction::Revoke {
                scope: request.scope,
                person,
                expected,
                destination: output,
            }
        },
        other => {
            let person = selected_person(panel)?;
            if matches!(other, Action::Review) {
                panel.preview = None;
                panel.authority = None;
                let id = kept_id.ok_or("Open the kept version to share")?;
                let destination = review_destination(place, person);
                let (summary, guard) = bridge.preview_group(id, &destination)?;
                panel.preview = Some(Preview {
                    id: id.into(),
                    destination,
                    summary,
                    guard,
                });
                panel.notice = Some("Review the exact version and recipient below".into());
                return Ok(None);
            }
            let (scope, archive) = panel.selected_copy(place, person, kept_id, bridge)?;
            match other {
                Action::ReviewGrant | Action::ReviewWithdrawal => {
                    let edit = if matches!(other, Action::ReviewGrant) {
                        AuthorityEdit::Grant
                    } else {
                        AuthorityEdit::Withdraw
                    };
                    panel.authority = None;
                    let lifetime_ms = if edit == AuthorityEdit::Grant {
                        grant_lifetime(&panel.lifetime)?
                    } else {
                        None
                    };
                    panel.pending = Some(PendingAuthority {
                        edit,
                        scope,
                        person,
                        lifetime_ms,
                        offer: None,
                    });
                    KeptVersionAction::ReviewAuthority { moot: place }
                },
                Action::ConfirmGrant | Action::ConfirmWithdrawal => {
                    let (requested, expected) = panel
                        .authority
                        .take()
                        .ok_or("Review the current Moot authority first")?;
                    let edit = if matches!(other, Action::ConfirmGrant) {
                        AuthorityEdit::Grant
                    } else {
                        AuthorityEdit::Withdraw
                    };
                    if requested.edit != edit
                        || requested.scope != scope
                        || requested.person != person
                    {
                        return Err("The reviewed scope or reader changed".into());
                    }
                    match edit {
                        AuthorityEdit::Grant => {
                            if grant_lifetime(&panel.lifetime)? != requested.lifetime_ms {
                                return Err("The grant lifetime changed; review it again".into());
                            }
                            KeptVersionAction::Grant {
                                scope,
                                person,
                                expected,
                                lifetime_ms: requested.lifetime_ms,
                            }
                        },
                        AuthorityEdit::Withdraw => KeptVersionAction::Revoke {
                            scope,
                            person,
                            expected,
                            destination: output,
                        },
                    }
                },
                Action::Offer => KeptVersionAction::Offer {
                    scope,
                    person,
                    destination: output,
                },
                Action::Share => KeptVersionAction::Share {
                    scope,
                    person,
                    archive,
                    prekey: input,
                    destination: output,
                },
                _ => unreachable!(),
            }
        },
    };
    panel.notice = Some(
        match action {
            Action::ReviewGrant | Action::ReviewWithdrawal => "Checking current Moot authority…",
            Action::ReviewOfferedWithdrawal => {
                "Verifying your signed offer and current Moot authority…"
            },
            Action::ConfirmGrant => "Submitting the reviewed read grant…",
            Action::ConfirmWithdrawal => "Withdrawing the grant and rotating the version group…",
            Action::Offer => "Saving the addressed version offer…",
            Action::PrepareReader => "Preparing the version's reader prekey…",
            Action::Share => "Sealing the reviewed copy for this reader…",
            Action::Open => "Checking access and verifying the sealed copy…",
            Action::Acknowledge => "Verifying the surviving copy's receipt…",
            Action::Toggle | Action::Review => unreachable!(),
        }
        .into(),
    );
    Ok(Some((place, command)))
}

fn selected_person(panel: &Panel) -> Result<[u8; 32], String> {
    PlaceId::try_from(panel.person.text().trim().to_string())
        .map(|id| id.0)
        .map_err(|_| "Enter the reader's Personae root".into())
}

#[path = "group_versions/view.rs"]
mod view;
pub(super) use view::view;

fn grant_lifetime(input: &TextInput) -> Result<Option<u64>, String> {
    let value = input.text().trim();
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<u64>()
        .ok()
        .filter(|hours| *hours > 0)
        .and_then(|hours| hours.checked_mul(3_600_000))
        .map(Some)
        .ok_or_else(|| "Enter a positive grant duration in hours".into())
}
