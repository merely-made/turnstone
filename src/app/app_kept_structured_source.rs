// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::saved_sources::{KeptSource, Key};

impl App {
    pub(crate) fn schema_page_choices(&self, current: &KeptSource) -> Vec<(KeptSource, String)> {
        let mut choices: Vec<_> = self
            .source_captures
            .values()
            .filter(|attempt| attempt.request.session == current.key.session)
            .filter_map(|attempt| {
                let kept = self.kept_structured_target(attempt)?;
                (kept != *current).then(|| (kept, attempt.request.url.clone()))
            })
            .collect();
        choices.sort_by(|(left, url), (right, other)| {
            url.cmp(other)
                .then_with(|| left.request.cmp(&right.request))
        });
        choices
    }

    pub(crate) fn admit_pinned_kept_source(&self, target: &KeptSource) -> Option<&CaptureAttempt> {
        let attempt = self.source_captures.get(&target.request)?;
        (self.kept_structured_target(attempt).as_ref() == Some(target)).then_some(attempt)
    }

    pub(crate) fn kept_structured_source(&self, member: uuid::Uuid) -> Option<KeptSource> {
        let graph = self.graph_runtimes.graph_containing_member(member)?;
        let runtime = self.graph_runtimes.get(graph)?;
        let url = runtime.canvas.graph().get_node_by_id(member)?.1.url();
        let live = self.content.source_capture_admission(member, url);
        self.source_captures
            .values()
            .filter(|attempt| {
                attempt.request.graph == graph
                    && attempt.request.node == member
                    && attempt.request.url == url
                    && live.is_none_or(|(_, identity)| {
                        attempt.request.source.as_ref() == Some(identity)
                    })
            })
            .filter_map(|attempt| self.ranked_kept_source(attempt))
            .max_by_key(|(ordinal, _)| *ordinal)
            .map(|(_, target)| target)
    }

    pub(crate) fn offline_kept_sources(
        &self,
        graph: crate::panes::GraphId,
    ) -> Vec<(KeptSource, u64)> {
        if !self.research.is_available() || self.session_load_refused() {
            return Vec::new();
        }
        let Some(canvas) = self.graph_runtimes.canvas(graph) else {
            return Vec::new();
        };
        let mut newest = std::collections::BTreeMap::new();
        for attempt in self.source_captures.values() {
            let request = &attempt.request;
            if request.graph != graph || request.session != self.session_id {
                continue;
            }
            let Some((_, node)) = canvas.graph().get_node_by_id(request.node) else {
                continue;
            };
            if node.url() != request.url
                || self
                    .content
                    .source_capture_admission(request.node, node.url())
                    .is_some()
            {
                continue;
            }
            if let Some((rank, source)) = self.ranked_kept_source(attempt) {
                let slot = newest
                    .entry(request.node)
                    .or_insert_with(|| (rank, source.clone()));
                if rank > slot.0 {
                    *slot = (rank, source);
                }
            }
        }
        newest
            .into_values()
            .map(|((time, _), source)| (source, time))
            .collect()
    }

    fn ranked_kept_source(&self, attempt: &CaptureAttempt) -> Option<((u64, u64), KeptSource)> {
        let acquired_at = attempt.request.source.as_ref()?.acquired_at_ms;
        let source = self.kept_structured_target(attempt)?;
        Some(((acquired_at, attempt.ordinal), source))
    }

    fn kept_structured_target(&self, attempt: &CaptureAttempt) -> Option<KeptSource> {
        let request = &attempt.request;
        if attempt.phase != CapturePhase::Saved
            || !request.keep
            || !self.research.is_available()
            || self.session_load_refused()
            || self
                .saved_capture_owner(request, attempt.stored.as_ref())
                .is_err()
        {
            return None;
        }
        Some(KeptSource {
            key: Key {
                session: request.session,
                graph: request.graph,
                node: request.node,
                annotation_manifest: attempt.stored.as_ref()?.annotation_manifest.clone(),
            },
            request: request.id,
            capture_hash: request.source.as_ref()?.hash.clone(),
        })
    }

    pub(crate) fn admit_structured_validation(
        &self,
        target: &KeptSource,
    ) -> Option<&CaptureAttempt> {
        let attempt = self.source_captures.get(&target.request)?;
        (self.kept_structured_source(target.key.node).as_ref() == Some(target)).then_some(attempt)
    }

    pub(crate) fn admits_kept_identity(
        &self,
        pane: crate::panes::PaneId,
        source: &KeptSource,
    ) -> bool {
        if self.admit_structured_validation(source).is_none() {
            return false;
        }
        let graph = self
            .follower_context(pane)
            .and_then(|context| context.graph)
            .or_else(|| self.graph_for_pane(pane));
        let member = crate::inspector_view::inspector_member(self, pane);
        graph == Some(source.key.graph) && member == Some(source.key.node)
    }

    pub(crate) fn inspect_kept_identity(
        &mut self,
        pane: crate::panes::PaneId,
        source: KeptSource,
        keep_documents: bool,
    ) -> Vec<Effect> {
        if !self.admits_kept_identity(pane, &source) {
            return Vec::new();
        }
        let Some(attempt) = self.admit_structured_validation(&source) else {
            return Vec::new();
        };
        let Some(stored) = attempt.stored.clone() else {
            return Vec::new();
        };
        let capture = attempt.request.clone();
        let request = uuid::Uuid::new_v4();
        let report = crate::identity_inspection::Report {
            request,
            generation: self.source_capture_generation,
            pane,
            source: source.clone(),
            graph: format!(
                "urn:mere:kept-source:{}",
                eidetic::Hash::of(source.key.annotation_manifest.as_bytes()).to_hex()
            ),
            offline: false,
            summary: "Reading identity claims from this kept capture…".into(),
            pairs: Vec::new(),
        };
        let key = (pane, source.request);
        self.identity_inspections.insert(key, report);
        vec![
            Effect::InspectKeptIdentity(crate::identity_inspection::SourceRequest {
                request,
                generation: self.source_capture_generation,
                pane,
                source,
                capture,
                stored,
                directory: crate::trail_memory::memory_dir(&self.session_dir()),
                keep_documents,
            }),
            Effect::Redraw,
        ]
    }

    pub(crate) fn accept_kept_identity_inspection(
        &mut self,
        report: crate::identity_inspection::Report,
    ) -> Vec<Effect> {
        if report.generation != self.source_capture_generation
            || !self.admits_kept_identity(report.pane, &report.source)
        {
            return Vec::new();
        }
        let key = (report.pane, report.source.request);
        if !self
            .identity_inspections
            .get(&key)
            .is_some_and(|pending| pending.request == report.request)
        {
            return Vec::new();
        }
        self.identity_inspections.insert(key, report);
        vec![Effect::Redraw]
    }

    pub(crate) fn kept_identity_report(
        &self,
        pane: crate::panes::PaneId,
        source: &KeptSource,
    ) -> Option<&crate::identity_inspection::Report> {
        self.identity_inspections.get(&(pane, source.request))
    }

    pub(crate) fn admits_neighborhood_validation(
        &self,
        pane: crate::panes::PaneId,
        source: &KeptSource,
    ) -> bool {
        if !self.pane_content(pane).is_some_and(|content| {
            content.kind_id().as_str() == crate::panes::kind::RESOURCE_NEIGHBORHOOD
        }) || self.admit_structured_validation(source).is_none()
        {
            return false;
        }
        let context = self.follower_context(pane);
        let graph = context
            .and_then(|context| context.graph)
            .or_else(|| self.graph_for_pane(pane));
        let member = context
            .and_then(|context| context.member)
            .or_else(|| self.graph_runtimes.canvas(graph?)?.focused_member());
        graph == Some(source.key.graph) && member == Some(source.key.node)
    }

    pub(crate) fn validate_kept_source(
        &self,
        pane: crate::panes::PaneId,
        source: KeptSource,
        shapes: crate::swatch_pane::validation::Shapes,
    ) -> Vec<Effect> {
        if self.admits_neighborhood_validation(pane, &source) {
            vec![Effect::ValidateKeptSource {
                pane,
                source,
                shapes,
            }]
        } else {
            vec![]
        }
    }

    pub(crate) fn reveal_validation_evidence(
        &self,
        pane: crate::panes::PaneId,
        target: crate::swatch_pane::validation::EvidenceTarget,
    ) -> Vec<Effect> {
        if self.admits_neighborhood_validation(pane, &target.source) {
            vec![Effect::RevealValidationEvidence { pane, target }]
        } else {
            vec![]
        }
    }
}
