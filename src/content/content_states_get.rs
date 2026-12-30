use super::*;

impl ContentStates {
    pub(crate) fn states(&self) -> impl Iterator<Item = (Uuid, &NodeContent)> {
        self.states.iter().map(|(node, content)| (*node, content))
    }

    pub fn get(&self, node: Uuid) -> Option<&NodeContent> {
        self.states.get(&node)
    }

    pub fn facts(&self, node: Uuid) -> Option<&ContentFacts> {
        self.facts.get(&node)
    }

    pub(crate) fn surface_traversal_pending(&self, node: Uuid) -> bool {
        self.surface_traversals.contains_key(&node)
    }

    pub(crate) fn begin_surface_traversal(
        &mut self,
        node: Uuid,
        from: String,
        target: String,
        back: bool,
    ) {
        self.surface_traversals.insert(
            node,
            SurfaceTraversal {
                distance: 1,
                from,
                target,
                back,
                request: None,
            },
        );
    }

    pub(crate) fn take_surface_traversal(&mut self, node: Uuid) -> Option<SurfaceTraversal> {
        self.surface_traversals.remove(&node)
    }

    pub(crate) fn bind_surface_traversal_request(
        &mut self,
        node: Uuid,
        request: inker::webcue::RequestKey,
    ) {
        if let Some(traversal) = self.surface_traversals.get_mut(&node) {
            traversal.request = Some(request);
        }
    }

    pub(crate) fn refuse_surface_traversal_request(
        &mut self,
        node: Uuid,
        request: inker::webcue::RequestKey,
    ) -> bool {
        if self
            .surface_traversals
            .get(&node)
            .is_some_and(|traversal| traversal.request == Some(request))
        {
            self.note_surface_stopped(node);
            true
        } else {
            false
        }
    }

    pub fn offers(&self, node: Uuid, feature: inker::webcue::Feature) -> bool {
        if let Some(report) = self.cue_report(node) {
            return report.feature(feature).permits();
        }
        let Some(facts) = self.facts(node) else {
            return false;
        };
        use inker::webcue::Feature;
        match feature {
            Feature::Find => facts.capabilities.find_in_page.is_available(),
            Feature::Zoom => facts.capabilities.page_zoom.is_available(),
            Feature::Capture => facts.capabilities.page_capture.is_available(),
            Feature::Navigation | Feature::Reload | Feature::Stop | Feature::History => {
                facts.capabilities.navigation.is_available()
            },
            _ => false,
        }
    }

    pub fn cue_report(&self, node: Uuid) -> Option<&inker::webcue::CapabilityReport> {
        self.cue_reports.get(&node)
    }

    pub fn note_cue_report(&mut self, node: Uuid, report: inker::webcue::CapabilityReport) {
        if matches!(self.states.get(&node), Some(NodeContent::Live)) {
            self.cue_reports.insert(node, report);
        }
    }

    pub fn page_zoom(&self, node: Uuid) -> Option<PageZoomFacts> {
        self.page_zoom.get(&node).copied()
    }

    pub fn note_page_zoom(&mut self, node: Uuid, zoom: PageZoomFacts) {
        self.page_zoom.insert(node, zoom);
    }

    pub fn flip_spawns(&self, node: Uuid) -> bool {
        !matches!(
            self.states.get(&node),
            Some(
                NodeContent::Live
                    | NodeContent::Requested
                    | NodeContent::AwaitingInput
                    | NodeContent::AwaitingCustody
                    | NodeContent::AwaitingIdentity
                    | NodeContent::AwaitingTrust
                    | NodeContent::NoView
            )
        )
    }

    pub fn note_requested(&mut self, node: Uuid) {
        self.states.insert(node, NodeContent::Requested);
        self.facts.remove(&node);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        self.page_zoom.remove(&node);
    }

    pub fn begin_fetch(
        &mut self,
        node: Uuid,
        request: fetch::FetchRequestId,
    ) -> Option<fetch::FetchRequestId> {
        self.source_admissions.remove(&node);
        self.peer_assets.remove(&node);
        self.loads.entry(node).or_default().begin(request)
    }

    pub fn active_fetch(&self, node: Uuid) -> Option<fetch::FetchRequestId> {
        self.loads
            .get(&node)
            .and_then(page_load::PageLoad::active_request)
    }

    pub fn is_active_fetch(&self, node: Uuid, request: fetch::FetchRequestId) -> bool {
        self.active_fetch(node) == Some(request)
    }

    pub fn finish_fetch(&mut self, node: Uuid, request: fetch::FetchRequestId) -> bool {
        self.loads
            .get_mut(&node)
            .is_some_and(|load| load.finish(request))
    }

    pub fn settle_fetch(&mut self, node: Uuid, request: fetch::FetchRequestId) -> bool {
        self.loads
            .get_mut(&node)
            .is_some_and(|load| load.settle(request))
    }

    pub fn stop_fetch(&mut self, node: Uuid, request: fetch::FetchRequestId) -> bool {
        self.loads
            .get_mut(&node)
            .is_some_and(|load| load.stop(request))
    }

    pub fn note_surface_started(&mut self, node: Uuid) {
        self.loads.entry(node).or_default().surface_started();
    }

    pub fn note_surface_progress(&mut self, node: Uuid, value: f32) {
        self.loads.entry(node).or_default().surface_progress(value);
    }

    pub fn note_surface_settled(&mut self, node: Uuid) {
        self.surface_traversals.remove(&node);
        self.loads.entry(node).or_default().surface_settled();
    }

    pub fn note_surface_stopped(&mut self, node: Uuid) {
        self.surface_traversals.remove(&node);
        self.loads.entry(node).or_default().surface_stopped();
    }

    pub fn note_live(&mut self, node: Uuid, facts: Option<ContentFacts>) {
        self.states.insert(node, NodeContent::Live);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        match facts {
            Some(facts) => {
                self.facts.insert(node, facts);
            },
            None => {
                self.facts.remove(&node);
            },
        }
    }

    pub fn note_awaiting_input(&mut self, node: Uuid) {
        self.states.insert(node, NodeContent::AwaitingInput);
        self.facts.remove(&node);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        self.page_zoom.remove(&node);
    }

    pub fn note_awaiting_custody(&mut self, node: Uuid) {
        self.note_requested(node);
        self.states.insert(node, NodeContent::AwaitingCustody);
    }

    pub fn note_awaiting_identity(&mut self, node: Uuid) {
        self.states.insert(node, NodeContent::AwaitingIdentity);
        self.facts.remove(&node);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        self.page_zoom.remove(&node);
    }

    pub fn note_awaiting_trust(&mut self, node: Uuid) {
        self.states.insert(node, NodeContent::AwaitingTrust);
        self.facts.remove(&node);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        self.page_zoom.remove(&node);
    }

    pub fn note_fetched(
        &mut self,
        node: Uuid,
        url: String,
        document: FetchedDocument,
        received_bytes: usize,
    ) {
        self.note_response(node, url, document, received_bytes, None, None);
    }

    pub(crate) fn note_response(
        &mut self,
        node: Uuid,
        url: String,
        document: FetchedDocument,
        received_bytes: usize,
        status: Option<u16>,
        reading: Option<turnstone_ontology::Reading>,
    ) {
        self.source_admissions.insert(
            node,
            AdmittedResponse {
                token: Uuid::new_v4(),
                status,
                identity: crate::source_capture::SourceIdentity::of(&document),
                reading: reading.map(std::sync::OnceLock::from).unwrap_or_default(),
            },
        );
        self.loads
            .entry(node)
            .or_default()
            .note_fetched(url, document, received_bytes);
    }

    pub fn note_streamed(
        &mut self,
        node: Uuid,
        url: String,
        response_url: String,
        content_type: Option<String>,
        chunk: &[u8],
    ) -> usize {
        self.source_admissions.remove(&node);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        self.loads.entry(node).or_default().note_streamed(
            url,
            response_url,
            content_type,
            chunk,
            now_ms,
        )
    }

    pub fn fetch_phase(&self, node: Uuid) -> Option<&PageFetchPhase> {
        self.loads.get(&node).and_then(page_load::PageLoad::phase)
    }

    pub fn fetch_in_progress(&self, node: Uuid) -> bool {
        self.loads
            .get(&node)
            .is_some_and(page_load::PageLoad::in_progress)
    }

    pub fn fetched(&self, node: Uuid, url: &str) -> Option<&FetchedDocument> {
        self.loads.get(&node).and_then(|load| load.fetched(url))
    }

    pub(crate) fn fetched_for_spawn(&self, node: Uuid, url: &str) -> Option<&FetchedDocument> {
        self.fetched(node, url).filter(|_| {
            !crate::browse::is_http_address(url) || self.source_admissions.contains_key(&node)
        })
    }

    pub(crate) fn source_capture_members(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.source_admissions.keys().copied()
    }

    pub(crate) fn error_status(&self, node: Uuid) -> Option<u16> {
        self.source_admissions.get(&node)?.status
    }

    pub fn source_capture_candidate(&self, node: Uuid, url: &str) -> Option<&FetchedDocument> {
        self.fetched(node, url)
            .filter(|_| self.error_status(node).is_none())
            .filter(|document| {
                document.content_type.as_deref().is_some_and(|type_| {
                    type_
                        .split(';')
                        .next()
                        .is_some_and(|media| media.trim().eq_ignore_ascii_case("text/html"))
                })
            })
            .filter(|document| document.effective_url.is_some() && document.acquired_at_ms != 0)
    }

    pub(crate) fn clear_source_documents(&mut self) {
        self.peer_assets.clear();
        self.source_copies.clear();
        for load in self.loads.values_mut() {
            load.clear();
        }
        self.source_admissions.clear();
    }

    pub(crate) fn source_capture_admission(
        &self,
        node: Uuid,
        url: &str,
    ) -> Option<(Uuid, &crate::source_capture::SourceIdentity)> {
        if self.fetch_in_progress(node)
            || !matches!(self.fetch_phase(node), Some(PageFetchPhase::Settled { .. }))
        {
            return None;
        }
        self.source_capture_candidate(node, url)?;
        self.source_admissions
            .get(&node)
            .map(|response| (response.token, &response.identity))
    }

    pub(crate) fn linked_reading<'a>(
        &'a self,
        node: Uuid,
        url: &'a str,
    ) -> Option<(Uuid, &'a str, &'a turnstone_ontology::Reading)> {
        if !matches!(self.fetch_phase(node), Some(PageFetchPhase::Settled { .. }))
            || self.fetch_in_progress(node)
            || self.error_status(node).is_some()
        {
            return None;
        }
        let document = self.fetched(node, url)?;
        let response = self.source_admissions.get(&node)?;
        let source = document.effective_url.as_deref().unwrap_or(url);
        let reading = response.reading.get_or_init(|| {
            turnstone_ontology::inline_reading(
                document.content_type.as_deref(),
                &document.bytes,
                Some(source),
            )
        });
        Some((response.token, source, reading))
    }

    pub fn forget_fetched(&mut self, node: Uuid) {
        self.source_admissions.remove(&node);
        if let Some(load) = self.loads.get_mut(&node) {
            load.forget_fetched();
        }
    }

    pub fn forget_node(&mut self, node: Uuid) {
        self.source_admissions.remove(&node);
        self.note_closed(node);
        self.source_copies.remove(&node);
        self.loads.remove(&node);
        self.peer_assets.remove(&node);
    }

    pub fn note_no_view(&mut self, node: Uuid) {
        self.note_requested(node);
        self.states.insert(node, NodeContent::NoView);
    }

    pub fn note_failed(&mut self, node: Uuid, error: String) {
        self.states.insert(node, NodeContent::Failed(error));
        self.facts.remove(&node);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        self.page_zoom.remove(&node);
        if let Some(load) = self.loads.get_mut(&node) {
            load.fail();
        }
    }

    pub fn note_refused(&mut self, node: Uuid, refusal: Refusal) {
        self.note_failed(node, String::new());
        self.states.insert(node, NodeContent::Refused(refusal));
    }

    pub fn note_unreached(&mut self, node: Uuid, page: Unreached) {
        self.note_failed(node, String::new());
        self.states.insert(node, NodeContent::Unreached(page));
    }

    pub fn note_closed(&mut self, node: Uuid) {
        self.states.remove(&node);
        self.facts.remove(&node);
        self.cue_reports.remove(&node);
        self.surface_traversals.remove(&node);
        self.page_zoom.remove(&node);
    }

    pub fn live_nodes(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.states
            .iter()
            .filter(|(id, s)| matches!(s, NodeContent::Live) && !self.live_views.contains_key(*id))
            .map(|(id, _)| *id)
    }

    pub fn any_requested(&self) -> bool {
        self.states
            .values()
            .any(|s| matches!(s, NodeContent::Requested))
    }
}
