use super::*;

impl PendingFetches {
    pub fn remembering_clips(clips: SeenClips) -> Self {
        Self {
            clips,
            ..Self::default()
        }
    }

    #[cfg(feature = "authoring")]
    pub fn read_shared_as(
        &mut self,
        reader: Option<std::sync::Arc<dyn crate::knot_authoring::ReaderKeys>>,
    ) {
        self.clips.read_as(reader);
    }

    #[cfg(feature = "authoring")]
    pub(crate) fn live_link(
        &self,
        address: &str,
    ) -> Option<&crate::graph_coop::live_link::LiveLink> {
        self.clips.live(address)
    }

    pub fn forget_requests(&mut self) {
        *self = Self::remembering_clips(std::mem::take(&mut self.clips));
    }

    pub(crate) fn peer_page_owner(
        &self,
        request: fetch::FetchRequestId,
        url: &str,
    ) -> Option<Uuid> {
        let pending = self.pages.get(&request)?;
        (pending.kind == PendingPageKind::Page && pending.fetch_url == url).then_some(pending.node)
    }

    pub fn note_page(
        &mut self,
        request: fetch::FetchRequestId,
        url: &str,
        node: Uuid,
        owner_url: &str,
        identity_used: bool,
    ) {
        self.pages.insert(
            request,
            PendingPage {
                node,
                fetch_url: url.to_string(),
                owner_url: owner_url.to_string(),
                identity_used,
                kind: PendingPageKind::Page,
            },
        );
    }

    pub fn note_feed(
        &mut self,
        request: fetch::FetchRequestId,
        url: &str,
        node: Uuid,
        identity_used: bool,
    ) {
        self.pages.insert(
            request,
            PendingPage {
                node,
                fetch_url: url.to_string(),
                owner_url: url.to_string(),
                identity_used,
                kind: PendingPageKind::Feed,
            },
        );
    }

    pub fn note_source(
        &mut self,
        request: fetch::FetchRequestId,
        url: &str,
        node: Uuid,
        identity_used: bool,
    ) {
        self.pages.insert(
            request,
            PendingPage {
                node,
                fetch_url: url.to_string(),
                owner_url: url.to_string(),
                identity_used,
                kind: PendingPageKind::Source,
            },
        );
    }

    pub fn note_favicon(&mut self, request: fetch::FetchRequestId, owner_url: &str, node: Uuid) {
        self.favicons.insert(
            request,
            PendingFavicon {
                node,
                owner_url: owner_url.to_string(),
            },
        );
    }

    pub fn page_in_flight(&self, url: &str, node: Uuid, owner_url: &str) -> bool {
        self.pages.values().any(|request| {
            request.kind != PendingPageKind::Source
                && request.fetch_url == url
                && request.node == node
                && request.owner_url == owner_url
        })
    }

    pub fn note_subresource(&mut self, url: &str, node: Uuid) -> bool {
        let requesters = self.subresources.entry(url.to_string()).or_default();
        let first = requesters.is_empty();
        if !requesters.contains(&node) {
            requesters.push(node);
        }
        first
    }

    pub fn take_subresources(&mut self, url: &str) -> Vec<Uuid> {
        self.subresources.remove(url).unwrap_or_default()
    }

    pub fn any_in_flight(&self) -> bool {
        !self.pages.is_empty()
            || !self.favicons.is_empty()
            || !self.subresources.is_empty()
            || !self.submissions.is_empty()
    }

    pub(super) fn take_page(&mut self, request: fetch::FetchRequestId) -> Option<PendingPage> {
        self.pages.remove(&request)
    }

    pub(super) fn page(&self, request: fetch::FetchRequestId) -> Option<&PendingPage> {
        self.pages.get(&request)
    }

    pub(super) fn take_shown_page(
        &mut self,
        request: fetch::FetchRequestId,
    ) -> Option<PendingPage> {
        self.page(request)
            .filter(|page| page.kind == PendingPageKind::Page)?;
        self.take_page(request)
    }

    pub(super) fn cancel_page(&mut self, request: fetch::FetchRequestId) {
        self.pages.remove(&request);
    }

    pub(super) fn take_favicon(
        &mut self,
        request: fetch::FetchRequestId,
    ) -> Option<PendingFavicon> {
        self.favicons.remove(&request)
    }
}
