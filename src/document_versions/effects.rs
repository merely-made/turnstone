// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Freeze only the results that the originating producer already observed.
//! A failed selected interpretation must never become a silent omission.
use super::*;
use knot_document::{KnotCheckpointEffectPartV1, KnotCheckpointEffectsV1};
use pandect::document::{Capture, Evidence, Kind, Part, Profile};

fn part(input: KnotCheckpointEffectPartV1) -> Part {
    Part {
        schema: schema(&input.schema),
        bytes: input.bytes,
    }
}

pub(super) fn attach(
    c: &mut Capture,
    profile: &Profile,
    effects: KnotCheckpointEffectsV1,
) -> Result<(), String> {
    let mut outputs = BTreeMap::new();
    for (name, kind, observed) in [
        ("knot.resolve", Kind::Inclusion, effects.resolved),
        ("knot.run", Kind::Computation, effects.computed),
    ] {
        let Some(result) = observed else { continue };
        let evidence = result
            .ok()
            .map(|record| {
                Ok::<_, String>(Evidence {
                    source: c.working.digest()?,
                    revision: c.context.scope().revision.clone(),
                    kind: kind.clone(),
                    extractor: record.extractor,
                    version: record.version,
                    settings: record.settings,
                    inputs: record
                        .inputs
                        .into_iter()
                        .map(|(key, value)| (key, part(value)))
                        .collect(),
                    output: part(record.output),
                })
            })
            .transpose()?;
        outputs.insert(name.into(), (kind, evidence));
    }
    c.evidence
        .extend(profile.select(outputs, &BTreeSet::new())?);
    c.validate()
}
