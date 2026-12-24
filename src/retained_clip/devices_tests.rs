use super::*;
use crate::retained_clip::NativeClip;
use sporran::{KeyEpochId, WalletEpochSealer};

const POLICY: ClipLimits = ClipLimits {
    max_parts: 16,
    max_bytes: 1_000_000,
    max_record_bytes: 64_000,
};

fn device(epoch: &[u8]) -> (eidetic::MemoryBackend, WalletEpochSealer) {
    let sealer = WalletEpochSealer::from_epoch(pandect::PersonaId::new(), KeyEpochId::new(), epoch);
    (eidetic::MemoryBackend::new(), sealer)
}

fn clipped(store: &mut dyn eidetic::Store, sealer: &WalletEpochSealer) -> ManifestId {
    let source = "before; café; after";
    let start = source.find("café").unwrap();
    let selection = crate::producer_retention::KnotSelection {
        source_hash: Hash::of(source.as_bytes()).to_hex(),
        start,
        end: start + "café".len(),
    };
    let address = "mere://knot/document/source";
    let (export, backing) =
        crate::producer_retention::export_knot_selection(address, source, &selection, 100_000)
            .unwrap();
    let context = CaptureContext {
        source: ClipSourceV1 {
            owner: None,
            entity: address.into(),
            revision: None,
        },
        capture_id: "once".into(),
        provenance: ProvenanceRecord::self_imported("fixture"),
        trust: TrustEnvelope::self_asserted(),
        captured_at: Timestamp(7),
    };
    let native = NativeClip::Knot {
        export: &export,
        backing: &backing,
    };
    let retained =
        crate::retained_clip::retain_native_into(store, sealer, &native, &context, POLICY);
    pollster::block_on(retained).unwrap()
}

#[test]
fn a_clip_opens_on_another_device_under_the_same_id_with_its_source() {
    let (mut here, ours) = device(b"here");
    let (mut there, theirs) = device(b"there");
    let id = clipped(&mut here, &ours);
    let packed = pack(&mut here, &ours, id, POLICY).unwrap();
    assert!(read_store(&mut there, Some(&theirs), id, POLICY).is_err());
    let arrived = unpack(&packed, id, POLICY, 9, &theirs).unwrap();
    for _ in 0..2 {
        arrived.keep(&mut there, POLICY, &theirs).unwrap();
    }
    let read = read_store(&mut there, Some(&theirs), id, POLICY).unwrap();
    assert!(matches!(read.body, ClipBody::Text(text) if text == "café"));
    assert_eq!(pack(&mut there, &theirs, id, POLICY).unwrap(), packed);
    assert!(read_store(&mut there, Some(&ours), id, POLICY).is_err());
}

#[test]
fn a_clip_that_is_not_what_its_page_names_is_refused() {
    let (mut here, ours) = device(b"here");
    let id = clipped(&mut here, &ours);
    let packed = pack(&mut here, &ours, id, POLICY).unwrap();
    let refused = |packed: &[u8], id| unpack(packed, id, POLICY, 9, &ours).is_err();
    let other = ManifestId::from_hash(Hash::of(b"another clip"));
    assert!(refused(&packed, other));
    for cut in [0, 3, 40, packed.len() - 1] {
        assert!(refused(&packed[..cut], id), "{cut}");
    }
    let mut changed = packed.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert!(refused(&changed, id));
    assert!(refused(&[packed.as_slice(), b"more"].concat(), id));
    let small = ClipLimits {
        max_bytes: 4,
        ..POLICY
    };
    assert!(pack(&mut here, &ours, id, small).is_err());
}
