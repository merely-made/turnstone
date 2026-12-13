// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Exercise the personal owner and its signed log with a real epoch sealer.
use super::*;
use crate::custody_binding::BindingAuthority;
use identity::IdentityProvider;
use std::sync::atomic::AtomicU64;

struct Epoch(sporran::WalletEpochSealer);
impl eidetic::PayloadSealer for Epoch {
    fn seal(&self, h: &Hash, b: &[u8]) -> eidetic::Result<(Vec<u8>, eidetic::SealedBlobRef)> {
        self.0.seal(h, b)
    }
    fn unseal(&self, h: &Hash, m: &eidetic::SealedBlobRef, b: &[u8]) -> eidetic::Result<Vec<u8>> {
        self.0.unseal(h, m, b)
    }
}
impl BindingAuthority for Epoch {
    fn custody_epoch(&self) -> Option<u64> {
        Some(1)
    }
    fn check_bound_status(&self) -> bool {
        true
    }
}
#[cfg(feature = "authoring")]
pub(crate) fn connected_bridge(dir: &Path) -> Bridge {
    connect(dir).0
}

fn connect(dir: &Path) -> (Bridge, Keys) {
    let root = Arc::new(RootIdentity::from_seed([14; 32]));
    let principal = root.master_public_key().to_bytes();
    let wallet = sporran::WalletEpochSealer::from_epoch(
        pandect::PersonaId(Uuid::from_u128(17)),
        sporran::KeyEpochId(Uuid::from_u128(18)),
        &[21; 32],
    );
    let bound = BoundSealer::bind(Arc::new(Epoch(wallet)), Arc::new(AtomicU64::new(1))).unwrap();
    let keys = Keys::new(dir, root, bound, principal).unwrap();
    let bridge = Bridge::default();
    bridge.0.lock().unwrap().keys = Some(keys.clone());
    bridge.project(Uuid::new_v4(), &kernel::graph::Graph::new());
    (bridge, keys)
}

#[test]
fn interpreted_inputs_are_required_only_when_selected() {
    use knot_document::{
        KnotCheckpointEffectPartV1 as Part, KnotCheckpointInterpretationV1 as Computed,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.djot");
    let source = b"ordinary native text";
    std::fs::write(&path, source).unwrap();
    let (bridge, keys) = connect(dir.path());
    let mut draft = Snapshot {
        address: url::Url::from_file_path(&path).unwrap().to_string(),
        format: knot_document::DocumentFormat::Djot,
        working: source.to_vec(),
        baseline: Base::SameAsWorking,
        effects: Default::default(),
    };
    draft.effects.computed = Some(Err("inputs lost".into()));
    assert!(
        bridge
            .prepare(&path, draft.clone(), Trigger::Manual)
            .is_err()
    );
    assert!(keys.journal().unwrap().lookup(&path).unwrap().is_none());
    let kind = pandect::document::Kind::Computation;
    bridge
        .0
        .lock()
        .unwrap()
        .keys
        .as_mut()
        .unwrap()
        .settings
        .evidence
        .exclude
        .insert(kind.clone());
    let (excluded, _) = bridge
        .prepare(&path, draft.clone(), Trigger::Manual)
        .unwrap();
    keys.complete(excluded).unwrap();
    assert!(
        keys.historical(excluded)
            .unwrap()
            .capture()
            .evidence
            .is_empty()
    );
    bridge
        .0
        .lock()
        .unwrap()
        .keys
        .as_mut()
        .unwrap()
        .settings
        .evidence
        .exclude
        .remove(&kind);
    let part = |s: &[u8]| Part {
        schema: "text/plain".into(),
        bytes: s.to_vec(),
    };
    draft.effects.computed = Some(Ok(Computed {
        extractor: "test".into(),
        version: "v1".into(),
        settings: vec![],
        inputs: BTreeMap::from([("input/0".into(), part(source))]),
        output: part(b"42"),
    }));
    let (ticket, _) = bridge.prepare(&path, draft, Trigger::Manual).unwrap();
    keys.complete(ticket).unwrap();
    let kept = keys.historical(ticket).unwrap();
    let result = &kept.capture().evidence["knot.run"];
    assert_eq!(result.inputs["input/0"].bytes, source);
    assert_eq!(result.output.bytes, b"42");
}

#[test]
fn restart_keeps_the_original_draft_and_folds_out_of_order_completions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local.md");
    std::fs::write(&path, b"base").unwrap();
    let draft = Snapshot {
        effects: Default::default(),
        address: url::Url::from_file_path(&path).unwrap().to_string(),
        format: knot_document::DocumentFormat::Markdown,
        working: b"# draft\r\n".to_vec(),
        baseline: Base::Distinct(b"base".to_vec()),
    };
    let (first, second) = {
        let (bridge, keys) = connect(dir.path());
        assert!(bridge.versions(&path).unwrap().is_empty());
        let (first, _) = bridge
            .prepare(&path, draft.clone(), Trigger::Manual)
            .unwrap();
        let (second, _) = bridge
            .prepare(&path, draft.clone(), Trigger::Manual)
            .unwrap();
        let b = keys.complete(second).unwrap();
        let a = keys.complete(first).unwrap();
        assert_eq!(b.binding.document, a.binding.document);
        let (_, parents) = keys.journal().unwrap().next(a.binding.document).unwrap();
        assert_eq!(
            parents,
            BTreeSet::from([a.event().unwrap().to_hex(), b.event().unwrap().to_hex()])
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"base");
        keys.bound.retire();
        assert!(!bridge.history_available());
        assert!(bridge.open_version(&first.to_string()).is_err());
        (first, second)
    };
    std::fs::remove_file(&path).unwrap();
    let (bridge, _) = connect(dir.path());
    assert_eq!(bridge.versions(&path).unwrap().len(), 2);
    let mut newer = draft.clone();
    newer.working.extend_from_slice(b"uncommitted");
    let report = bridge
        .compare_version(&first.to_string(), &path, newer)
        .unwrap();
    assert!(report.contains("Disk: missing"));
    assert!(report.contains("Draft: changed"));
    assert_eq!(bridge.versions(&path).unwrap().len(), 2);
    assert_eq!(
        bridge.open_version(&first.to_string()).unwrap().0,
        draft.working
    );
    bridge.release_version(&first.to_string()).unwrap();
    assert!(bridge.open_version(&first.to_string()).is_err());
    assert_eq!(
        bridge.open_version(&second.to_string()).unwrap().0,
        draft.working
    );
    assert!(!path.exists());
}
