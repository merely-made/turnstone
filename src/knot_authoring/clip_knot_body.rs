// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The receiving Knot endpoint owns evidence. The authored source carries the
/// visible excerpt and an ordinary link to where it came from.
pub(super) fn clip_knot_body(fragment: &gather::clip::ClipFragment) -> String {
    let mut blocks = gather::clip::fragment_blocks(fragment);
    let label = if fragment.source_url.starts_with("mere://saved-source/") {
        format!(
            "Read saved passage: {}",
            fragment.title.as_deref().unwrap_or("Saved source")
        )
    } else {
        "Source".into()
    };
    blocks.push(inker::Block::Paragraph {
        spans: vec![inker::InlineSpan::Link {
            url: fragment.source_url.clone(),
            title: None,
            spans: vec![inker::InlineSpan::Text(label)],
            predicate: None,
        }],
    });
    inker::EngineDocument {
        address: fragment.source_url.clone(),
        title: None,
        content_type: "text/markdown".into(),
        lang: None,
        provenance: Default::default(),
        trust: inker::DocumentTrustState::Unknown,
        diagnostics: Vec::new(),
        navigation: Default::default(),
        blocks,
    }
    .to_markdown()
}
