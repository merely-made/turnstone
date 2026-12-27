use super::{ContentLane, ContentStates, NodeContent, PageFetchPhase, Uuid, engine_label};

use crate::session::web_facets::web_origin;
use document_session_api::engine_ids::{
    ENGINE_GENET_LIVERY, ENGINE_GENET_READER, ENGINE_GENET_SCRIPTED, ENGINE_GENET_SCRIPTED_NOVA,
};

pub(crate) const PAGE_ORIGIN: &str = "Page origin";

impl ContentStates {
    pub(crate) fn connection_report(&self, node: Uuid, address: &str) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        let mut add = |key: &str, value: &str| rows.push((key.to_owned(), value.to_owned()));
        let requested = web_origin(address);
        if let Some(origin) = &requested {
            add(PAGE_ORIGIN, origin);
        } else if let Ok(url) = url::Url::parse(address) {
            add("Address scheme", url.scheme());
        }
        let state = self.get(node);
        let facts = self
            .facts(node)
            .filter(|_| matches!(state, Some(NodeContent::Live)));
        if let Some(facts) = facts {
            add("Active viewer", &engine_label(&facts.engine));
            add("Document parts", crate::document_parts::capabilities(&facts.engine)
                .unwrap_or("No registered structural adapter · whole resource only"));
            match facts.engine.as_str() {
                ENGINE_GENET_LIVERY | ENGINE_GENET_READER => add("Page scripts", "Disabled"),
                ENGINE_GENET_SCRIPTED | ENGINE_GENET_SCRIPTED_NOVA => {
                    add("Page scripts", "Supported by viewer")
                },
                _ => {},
            }
        }
        let phase = self.fetch_phase(node);
        let hosted = facts.is_some_and(|facts| facts.lane == ContentLane::Surface);
        let load = match state {
            Some(NodeContent::AwaitingTrust) => "Certificate changed · awaiting decision",
            Some(NodeContent::AwaitingIdentity) => "Awaiting client certificate",
            Some(NodeContent::AwaitingCustody) => "Awaiting profile unlock",
            Some(NodeContent::AwaitingInput) => "Awaiting input",
            Some(NodeContent::Failed(_)) => "Failed",
            Some(NodeContent::Refused(_)) => "Stopped by a filter list",
            Some(NodeContent::Unreached(page)) => &format!("Failed: {}", page.why),
            Some(NodeContent::NoView) => "No page view",
            _ => match phase {
                Some(PageFetchPhase::Requested | PageFetchPhase::Loading { .. }) => "Loading",
                Some(PageFetchPhase::Streaming { .. }) => "Receiving data",
                Some(PageFetchPhase::Stopped { .. }) => "Stopped",
                _ if hosted => "Managed by viewer",
                _ if matches!(state, Some(NodeContent::Live)) => "Open",
                _ if matches!(state, Some(NodeContent::Requested)) => "Opening",
                _ => "No active viewer",
            },
        };
        add("Page load", load);
        if hosted {
            add("Connection details", "Not reported by this viewer");
            return rows;
        }
        if !matches!(state, Some(NodeContent::Live | NodeContent::Requested))
            || !matches!(phase, Some(PageFetchPhase::Settled { .. }))
        {
            return rows;
        }
        let Some(doc) = self.fetched_for_spawn(node, address) else {
            return rows;
        };
        add("Document size", &format!("{} bytes", doc.bytes.len()));
        if self.peer_assets.contains_key(&node) {
            add("Source", "Peer edition");
        } else if let Some(response) = &doc.http_response {
            add("Source", "HTTP response held by Turnstone");
            if let Some(status) = self.error_status(node) {
                add("Response status", &format!("HTTP {status}, the server's error page"));
            }
            if let Some(origin) = web_origin(response.final_url()) {
                add("Response origin", &origin);
                if requested.as_ref().is_some_and(|start| *start != origin) {
                    add("Origin change", "Response came from a different origin");
                }
            }
            let mut policies = Vec::new();
            for (key, name) in [
                ("content-security-policy", "Content-Security-Policy"),
                ("referrer-policy", "Referrer-Policy"),
            ] {
                if response
                    .policy_headers()
                    .iter()
                    .any(|(header, _)| header.eq_ignore_ascii_case(key))
                {
                    policies.push(name);
                }
            }
            if !policies.is_empty() {
                add("Headers received", &policies.join(", "));
            }
            add("DNS and TLS details", "Not reported");
        } else {
            add("Source", "Document held by Turnstone");
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{ContentFacts, FetchedDocument};

    #[test]
    fn connection_report_never_inherits_a_different_response() {
        let mut content = ContentStates::default();
        let member = Uuid::new_v4();
        let url = "https://example.test/";
        content.note_requested(member);
        content.note_fetched(
            member,
            url.into(),
            FetchedDocument {
                bytes: vec![0; 8],
                body: String::new(),
                effective_url: None,
                content_type: None,
                acquired_at_ms: 1,
                http_response: Some(document_session_api::HttpDocumentResponse::new(
                    "https://other.test/",
                    [],
                )),
            },
            8,
        );
        let report =
            |content: &ContentStates, url| format!("{:?}", content.connection_report(member, url));
        assert!(report(&content, url).contains("other.test"));
        assert!(!report(&content, "https://example.test/b").contains("other.test"));
        content.note_live(
            member,
            Some(ContentFacts {
                engine: "weld.chromium".into(),
                lane: ContentLane::Surface,
                structure: None,
                lineage: None,
                capabilities: Default::default(),
            }),
        );
        let hosted = report(&content, url);
        assert!(hosted.contains("Chromium") && hosted.contains("Not reported"));
        assert!(!hosted.contains("other.test") && !hosted.contains("8 bytes"));
        content.note_closed(member);
        assert!(!report(&content, url).contains("other.test"));
        content.note_requested(member);
        content.begin_fetch(member, 99);
        assert!(!report(&content, url).contains("other.test"));
        content.note_failed(member, "secret error".into());
        assert!(!report(&content, url).contains("secret"));
    }

    #[test]
    fn connection_report_separates_a_certificate_decision_from_an_address_scheme() {
        let mut content = ContentStates::default();
        let member = Uuid::new_v4();
        content.note_awaiting_trust(member);
        let rows = content.connection_report(member, "gemini://capsule.test/?secret");
        let report = format!("{rows:?}");
        assert!(report.contains("Certificate changed"));
        assert!(!report.contains("secret") && !report.contains("Pinned"));
    }
}
