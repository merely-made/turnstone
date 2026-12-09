// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! What a person is shown about where a kept page came from: its title, the
//! host it was saved from, when, and one badge. The addresses, digests and
//! ids that identify it exactly ride along as evidence, which a view shows
//! only inside its `Evidence & Digests` disclosure.
//!
//! This is the data half, toolkit-free. [`view`] draws it on Cambium. Nothing
//! here changes what is stored, sent or copied: the citation is the stored
//! address, byte for byte.

use crate::saved_sources::{Content, Key, Target};

/// The disclosure's label, the same at every site.
pub(crate) const EVIDENCE_LABEL: &str = "Evidence & Digests";

/// What the capture record supports saying. A verified or audience badge
/// needs a source Turnstone does not hold yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Badge {
    Sealed,
    LegacyCapture,
}

impl Badge {
    pub(crate) fn of(key: &Key) -> Self {
        if key.is_sealed() {
            Self::Sealed
        } else {
            Self::LegacyCapture
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Sealed => "Sealed",
            Self::LegacyCapture => "Legacy capture",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProvenanceChip {
    /// Empty when there is only evidence to disclose.
    pub title: String,
    pub host: Option<String>,
    /// Local time, already formatted for reading.
    pub captured: Option<String>,
    pub badge: Option<Badge>,
    /// Copied verbatim by `Copy citation`.
    pub citation: Option<String>,
    /// Label and exact value, in display order.
    pub evidence: Vec<(String, String)>,
}

impl ProvenanceChip {
    /// A kept page's chip. `origin` is the address it was saved from and
    /// `content` the retained version, each where the caller holds it.
    pub(crate) fn saved(
        title: &str,
        target: &Target,
        origin: Option<&str>,
        content: Option<&Content>,
        zone: &jiff::tz::TimeZone,
    ) -> Self {
        let origin = content.map(|content| content.origin.as_str()).or(origin);
        let citation = crate::saved_sources::address(target).ok();
        let mut evidence = Vec::new();
        if let Some(address) = &citation {
            evidence.push(("Saved address".to_string(), address.clone()));
        }
        if let Some(origin) = origin {
            evidence.push(("Saved from".to_string(), origin.to_string()));
        }
        if let Some(content) = content {
            evidence.push((
                "Captured (UTC)".to_string(),
                crate::place::utc_ms(content.captured_at_ms),
            ));
        }
        evidence.push((
            "Saved version".to_string(),
            target.key.annotation_manifest.clone(),
        ));
        evidence.push(("Text version".to_string(), target.text_hash.clone()));
        if let Some(content) = content {
            evidence.push(("Raw capture".to_string(), content.raw_manifest.clone()));
        }
        evidence.push(("Session".to_string(), target.key.session.0.to_string()));
        evidence.push(("Graph".to_string(), target.key.graph.0.to_string()));
        evidence.push(("Source node".to_string(), target.key.node.to_string()));
        Self {
            title: title.trim().to_string(),
            host: origin.and_then(host_of),
            captured: content.map(|content| local_time(content.captured_at_ms, zone)),
            badge: Some(Badge::of(&target.key)),
            citation,
            evidence,
        }
    }

    /// `title · host · time`, leaving out what is not known.
    pub(crate) fn summary(&self) -> String {
        [
            Some(self.title.as_str()).filter(|title| !title.is_empty()),
            self.host.as_deref(),
            self.captured.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    }

    /// Everything shown while the disclosure is closed.
    pub(crate) fn collapsed_text(&self) -> String {
        match self.badge {
            Some(badge) if self.summary().is_empty() => badge.label().to_string(),
            Some(badge) => format!("{} · {}", self.summary(), badge.label()),
            None => self.summary(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.title.is_empty() && self.evidence.is_empty()
    }
}

/// The chip for the member an Inspector follows: a kept page's provenance
/// where its address names one, and nothing otherwise.
pub(crate) fn for_member(
    app: &crate::app::App,
    member: uuid::Uuid,
    zone: &jiff::tz::TimeZone,
) -> Option<ProvenanceChip> {
    let runtime = app
        .graph_runtimes
        .graph_containing_member(member)
        .and_then(|graph| app.graph_runtimes.get(graph))?;
    let graph = runtime.canvas.graph();
    let (_, node) = graph.get_node_by_id(member)?;
    let target = crate::saved_sources::parse_address(node.url()).ok()??;
    let reader = app
        .saved_readers
        .get(&member)
        .filter(|reader| reader.target == target);
    let content = reader.and_then(|reader| reader.content.as_ref());
    let source = graph
        .get_node_by_id(target.key.node)
        .map(|(_, source)| source);
    let title = content
        .map(|content| content.title.as_str())
        .filter(|title| !title.trim().is_empty())
        .or_else(|| source.map(|source| source.title.as_str()))
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(node.title.as_str());
    Some(ProvenanceChip::saved(
        title,
        &target,
        source.map(|source| source.url()),
        content,
        zone,
    ))
}

/// Whether a value is an exact identity (an id, a digest or an internal
/// saved-source address) and not something a person reads.
pub(crate) fn is_raw_evidence(value: &str) -> bool {
    let value = value.trim();
    if [
        "ni:///",
        "blake3:",
        "sha256:",
        "sealed-v1:",
        "mere://saved-source/",
    ]
    .iter()
    .any(|prefix| value.starts_with(prefix))
    {
        return true;
    }
    if value.len() == 36 && uuid::Uuid::parse_str(value).is_ok() {
        return true;
    }
    value.len() >= 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The rows of one Inspector section a person cannot read, labelled with the
/// section for the disclosure. `held` is what the chip already discloses.
pub(crate) fn section_evidence(
    section: &str,
    rows: &[(String, String)],
    held: &[(String, String)],
) -> Vec<(String, String)> {
    rows.iter()
        .filter(|(_, value)| is_raw_evidence(value))
        .filter(|(_, value)| !held.iter().any(|(_, known)| known == value))
        .map(|(key, value)| (format!("{section} · {key}"), value.clone()))
        .collect()
}

/// The reader's own time zone, read once.
pub(crate) fn system_zone() -> &'static jiff::tz::TimeZone {
    static ZONE: std::sync::LazyLock<jiff::tz::TimeZone> =
        std::sync::LazyLock::new(jiff::tz::TimeZone::system);
    &ZONE
}

/// The host a person recognises in an address, without a leading `www.`.
pub(crate) fn host_of(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    let host = url.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_string())
}

/// Milliseconds since the epoch as a plain local date and time.
pub(crate) fn local_time(at_ms: u64, zone: &jiff::tz::TimeZone) -> String {
    i64::try_from(at_ms)
        .ok()
        .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
        .map_or_else(
            || crate::place::utc_ms(at_ms),
            |at| {
                at.to_zoned_datetime(zone.clone())
                    .strftime("%-d %b %Y, %H:%M")
                    .to_string()
            },
        )
}

mod view;
pub(crate) use view::chip_view;

#[cfg(test)]
mod tests;
