// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Replay a browser capture delivery (`{policy, visits}`, the Companion
//! extension's wire shape) through [`BrowserHistoryCapture`] into a fresh
//! in-memory host, then print the captured graph as a host dataset.
//!
//! `browsing-host-dataset DELIVERY.json RESOURCE [PROVIDER] > dataset.json`

use graphshell::capture::{BrowserHistoryCapture, BrowserVisit, HistoryCapturePolicy};
use graphshell::capture_dataset::{CaptureDisclosure, capture_host_dataset};
use graphshell_host::handlers::HandlerRegistry;
use graphshell_host::mere_host::{MereHost, SelectedPersonaRef};
use incipit_session::access::AccessContext;
use muniment::MemoryBackend;
use serde::Deserialize;

const PERSONA: &str = "personae://persona/capture";
const DEVICE: &str = "personae://device/browser";

#[derive(Deserialize)]
struct Delivery {
    policy: HistoryCapturePolicy,
    visits: Vec<BrowserVisit>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(path), Some(resource)) = (args.next(), args.next()) else {
        return Err("usage: browsing-host-dataset DELIVERY.json RESOURCE [PROVIDER]".into());
    };
    let provider = args
        .next()
        .unwrap_or_else(|| "Turnstone browser capture".into());
    let delivery: Delivery = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let saved_at_secs = delivery
        .visits
        .iter()
        .map(|visit| visit.at_ms / 1000)
        .max()
        .unwrap_or(0);
    let envelope = pollster::block_on(async {
        let backend = MemoryBackend::new();
        let mut store = backend.clone();
        let mut host = MereHost::empty(
            backend,
            SelectedPersonaRef {
                persona: PERSONA.into(),
                profile: "profile:browsing-host-dataset".into(),
            },
            HandlerRegistry::new(Vec::new()),
            AccessContext {
                persona: PERSONA.into(),
                device: DEVICE.into(),
                at_ms: saved_at_secs * 1000,
            },
        );
        let mut capture = BrowserHistoryCapture::load(&mut store, delivery.policy).await?;
        let outcomes = capture
            .ingest_batch(
                &mut host,
                &mut store,
                delivery.visits,
                PERSONA,
                DEVICE,
                saved_at_secs,
            )
            .await?;
        eprintln!("{} visits replayed", outcomes.len());
        capture_host_dataset(&host, &CaptureDisclosure { resource, provider })
    })?;
    println!("{}", serde_json::to_string_pretty(&envelope)?);
    Ok(())
}
