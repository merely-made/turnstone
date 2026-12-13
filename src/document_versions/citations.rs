// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Freeze only already-recorded resolutions. No lookup or effects on replay.
use super::*;
use pandect::document::{Capture, Evidence, Kind, Part, Profile};
use std::io::Read;

pub(super) fn attach(
    root: &Path,
    address: &str,
    c: &mut Capture,
    profile: &Profile,
) -> Result<(), String> {
    let selected =
        profile.include.contains(&Kind::Resolution) || profile.selected.contains(&Kind::Resolution);
    if !selected || profile.exclude.contains(&Kind::Resolution) {
        return Ok(());
    }
    let source = &c.working.parts[&c.working.entry].bytes;
    let Ok(text) = std::str::from_utf8(source) else {
        return Ok(());
    };
    let index = knot::KnotClipCitationIndex::new(root);
    let citations = index.citations(address, text)?;
    let digest = c.working.digest()?;
    let mut records = BTreeMap::new();
    let mut remaining = eidetic::bundle::BundleLimits::default().max_bytes;
    for (i, resolution) in citations.into_iter().enumerate() {
        let mut inputs = BTreeMap::new();
        for (n, artifact) in resolution.citation.evidence.iter().enumerate() {
            let hash = blake3::Hash::from_bytes(*artifact.portable_content().transport.as_bytes());
            remaining = remaining
                .checked_sub(artifact.byte_size)
                .ok_or("citation inputs exceed bundle limit")?;
            let path = root.join("blake3").join(hash.to_hex().to_string());
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .map_err(err)?
                .take(artifact.byte_size + 1)
                .read_to_end(&mut bytes)
                .map_err(err)?;
            artifact.verify_bytes(&bytes)?;
            inputs.insert(
                n.to_string(),
                Part {
                    schema: schema(&artifact.media_type),
                    bytes,
                },
            );
        }
        let recorded = serde_json::to_vec(&(&resolution.record, &resolution.range)).map_err(err)?;
        let result = Evidence {
            kind: Kind::Resolution,
            source: digest,
            revision: c.context.scope().revision.clone(),
            extractor: "knot.clip-citation".into(),
            version: "1".into(),
            settings: vec![],
            inputs,
            output: Part {
                schema: schema("knot.clip-resolution/v1"),
                bytes: recorded,
            },
        };
        records.insert(format!("citation/{i}"), (Kind::Resolution, Some(result)));
    }
    c.evidence
        .extend(profile.select(records, &BTreeSet::new())?);
    Ok(())
}
