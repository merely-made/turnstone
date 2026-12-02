// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::validation::{Intent, keyed_button, note};
use super::{SwatchPane, SwatchView, Uuid};
use crate::kept_signature::{Choice, Failure, Reply, Report, Target};
use crate::saved_sources::KeptSource;

const PAGE_SIZE: usize = 32;

#[derive(Clone)]
pub(super) struct Script {
    pub order: u64,
    pub label: String,
}

#[derive(Default)]
pub(super) struct State {
    pub scripts: Vec<Script>,
    selected: Option<u64>,
    pending: Option<Uuid>,
    result: Option<Result<Report, String>>,
    extra_scripts: usize,
}

impl SwatchPane {
    pub(crate) fn offers_signature(&self, target: &Target) -> bool {
        self.runner
            .state()
            .neighborhood
            .as_ref()
            .is_some_and(|selection| {
                selection.validation.kept.as_ref() == Some(&target.source)
                    && selection
                        .validation
                        .signature
                        .scripts
                        .iter()
                        .any(|script| script.order == target.order)
            })
    }

    pub(crate) fn begin_signature(&mut self, target: &Target, request: Uuid) -> bool {
        if !self.offers_signature(target) {
            return false;
        }
        self.runner.update(|state| {
            if let Some(selection) = &mut state.neighborhood {
                let signature = &mut selection.validation.signature;
                signature.selected = Some(target.order);
                signature.pending = Some(request);
                signature.result = None;
            }
        });
        true
    }

    pub(crate) fn awaits_signature(&self, reply: &Reply) -> bool {
        self.offers_signature(&reply.target)
            && self
                .runner
                .state()
                .neighborhood
                .as_ref()
                .is_some_and(|selection| {
                    let signature = &selection.validation.signature;
                    signature.selected == Some(reply.target.order)
                        && signature.pending == Some(reply.request)
                })
    }

    pub(crate) fn finish_signature(&mut self, reply: Reply) {
        if !self.awaits_signature(&reply) {
            return;
        }
        self.runner.update(|state| {
            if let Some(selection) = &mut state.neighborhood {
                selection.validation.signature.pending = None;
                selection.validation.signature.result =
                    Some(reply.result.map_err(|failure| match failure {
                        Failure::Refused(error) => error,
                        Failure::ControllerNeeded(_) => {
                            "Choose the expected signing controller.".into()
                        },
                    }));
            }
        });
    }

    pub(crate) fn signature_report(&self, target: &Target) -> Option<&Report> {
        if !self.offers_signature(target) {
            return None;
        }
        let signature = &self
            .runner
            .state()
            .neighborhood
            .as_ref()?
            .validation
            .signature;
        (signature.selected == Some(target.order))
            .then_some(signature.result.as_ref()?.as_ref().ok()?)
    }
}

pub(super) fn controls(state: &State, source: &KeptSource) -> Vec<SwatchView> {
    let mut rows = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    for script in &state.scripts {
        *counts.entry(script.label.as_str()).or_insert(0usize) += 1;
    }
    let shown = PAGE_SIZE + state.extra_scripts;
    for script in state.scripts.iter().take(shown) {
        let target = Target {
            source: source.clone(),
            order: script.order,
        };
        let intent = |choice| Intent::CheckSignature(target.clone(), choice);
        let duplicate = counts[script.label.as_str()] > 1;
        let label = if duplicate {
            format!("{} · DOM position {}", script.label, script.order + 1)
        } else {
            script.label.clone()
        };
        let key = if duplicate {
            format!("{}-{}", script.label, script.order)
        } else {
            script.label.clone()
        };
        rows.push(keyed_button(
            format!("Check signature · {label}…"),
            Some(format!("check-signature-{key}")),
            intent(Choice::UseExpected),
        ));
        if state.selected != Some(script.order) {
            continue;
        }
        if state.pending.is_some() {
            rows.push(note("Checking signature…"));
            continue;
        }
        rows.push(keyed_button(
            "Choose another controller…",
            Some("signature-choose-controller".into()),
            intent(Choice::ChooseController),
        ));
        rows.push(keyed_button(
            "Check with local contexts…",
            Some("signature-choose-contexts".into()),
            intent(Choice::ChooseContexts),
        ));
        match &state.result {
            Some(Ok(report)) => {
                rows.push(status("Signature verified"));
                rows.push(detail(format!(
                    "Signing controller · {}",
                    report.controller
                )));
                rows.push(detail(format!("Verification method · {}", report.method)));
                if let Some(issuer) = &report.issuer {
                    rows.push(detail(format!("Issuer claim · {issuer}")));
                }
                if report.origin.is_some() {
                    if report.remembered {
                        rows.push(note("Controller remembered for this source origin."));
                    } else {
                        rows.push(keyed_button(
                            "Remember controller for this source origin",
                            Some("signature-remember-controller".into()),
                            intent(Choice::Remember),
                        ));
                    }
                }
            },
            Some(Err(error)) => rows.push(status(format!("Signature check failed · {error}"))),
            None => {},
        }
    }
    if shown < state.scripts.len() {
        rows.push(Box::new(cambium::on_click(
            cambium::el::<_, super::SwatchState, ()>("button", "Show more JSON-LD scripts")
                .attr("type", "button")
                .attr("class", "shell-control"),
            |state: &mut super::SwatchState, _: cambium::PointerClick| {
                if let Some(selection) = &mut state.neighborhood {
                    selection.validation.signature.extra_scripts += PAGE_SIZE;
                }
            },
        )));
    }
    rows
}

fn detail(text: String) -> SwatchView {
    Box::new(cambium::el::<_, super::SwatchState, ()>("div", text).attr(
        "style",
        "padding: 3px 12px; font-size: 12px; overflow-wrap: anywhere;",
    ))
}

fn status(text: impl Into<String>) -> SwatchView {
    let text = text.into();
    Box::new(
        cambium::el::<_, super::SwatchState, ()>("div", text.clone())
            .attr("data-key", "signature-result")
            .attr("role", "status")
            .attr("aria-label", text)
            .attr("style", "padding: 3px 12px; font-size: 12px;"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panes::{GraphId, PaneId, SessionId};

    #[test]
    fn late_reply_cannot_attach_to_another_script_or_capture() {
        let source = KeptSource {
            key: crate::saved_sources::Key {
                session: SessionId::new(),
                graph: GraphId::from_uuid(Uuid::new_v4()),
                node: Uuid::new_v4(),
                annotation_manifest: "fixture".into(),
            },
            request: Uuid::new_v4(),
            capture_hash: "capture-one".into(),
        };
        let mut pane = SwatchPane::new(super::super::RESOURCE_NEIGHBORHOOD);
        pane.runner.update(|state| {
            let view = &mut state.neighborhood.as_mut().unwrap().validation;
            view.kept = Some(source.clone());
            view.signature.scripts = vec![
                Script {
                    order: 3,
                    label: "first".into(),
                },
                Script {
                    order: 8,
                    label: "second".into(),
                },
            ];
        });
        let first = Target {
            source: source.clone(),
            order: 3,
        };
        let second = Target {
            source: source.clone(),
            order: 8,
        };
        let old = Uuid::new_v4();
        let current = Uuid::new_v4();
        assert!(pane.begin_signature(&first, old));
        assert!(pane.begin_signature(&second, current));
        let reply = |target, request| Reply {
            generation: Uuid::new_v4(),
            pane: PaneId(1),
            target,
            request,
            result: Err(Failure::Refused("control".into())),
        };
        assert!(!pane.awaits_signature(&reply(first, old)));
        assert!(pane.awaits_signature(&reply(second.clone(), current)));
        let mut wrong = second.clone();
        wrong.source.capture_hash = "capture-two".into();
        assert!(!pane.awaits_signature(&reply(wrong, current)));
        pane.finish_signature(reply(second, current));
        assert!(
            pane.runner
                .state()
                .neighborhood
                .as_ref()
                .unwrap()
                .validation
                .signature
                .pending
                .is_none()
        );
    }
}
