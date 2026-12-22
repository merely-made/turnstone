use gemot_site::address::KnotAddress;
use gemot_site::clip::open_clip;
use gemot_site::editions;
use identity::{IdentityProvider, InMemoryProvider, KeyTier, UnassociatedKeypair};

use super::*;
use crate::identity::RootIdentity;

struct Custodied(UnassociatedKeypair);

#[derive(Default)]
struct FreshKeys(Mutex<Vec<UnassociatedKeypair>>);

impl ClipKeySource for FreshKeys {
    fn clip_public(&self, _: KeyTier) -> Result<[u8; 32], String> {
        let key = UnassociatedKeypair::generate();
        let public = key.public_key().to_bytes();
        self.0.lock().unwrap().push(key);
        Ok(public)
    }

    fn clip_sign(&self, _: KeyTier, public: &[u8; 32], bytes: &[u8]) -> Result<[u8; 64], String> {
        let keys = self.0.lock().unwrap();
        let key = keys.iter().find(|key| key.public_key().to_bytes() == *public);
        Ok(key.ok_or("unknown key")?.sign(bytes).to_bytes())
    }
}

impl ClipKeySource for Custodied {
    fn clip_public(&self, tier: KeyTier) -> Result<[u8; 32], String> {
        self.at(tier).map(|key| key.public_key().to_bytes())
    }

    fn clip_sign(&self, tier: KeyTier, _: &[u8; 32], bytes: &[u8]) -> Result<[u8; 64], String> {
        self.at(tier).map(|key| key.sign(bytes).to_bytes())
    }
}

impl Custodied {
    fn at(&self, tier: KeyTier) -> Result<&UnassociatedKeypair, String> {
        match tier {
            KeyTier::Unassociated => Ok(&self.0),
            KeyTier::Associated => Err("no persona here".into()),
            KeyTier::Device => Err("no device here".into()),
        }
    }
}

pub(super) fn two_signed_clips() -> Arc<ClipSigning> {
    let signing = ClipSigning::new(Arc::new(FreshKeys::default()));
    for (body, at) in [("Second.\n", 22), ("First.\n", 21)] {
        let signed = signing.sign("https://example.test/essay", Some("Essay"), None, body, at);
        signing.record(Ok(signed.unwrap()));
    }
    signing
}

fn clip(signing: &ClipSigning) -> Result<SignedClip, String> {
    signing.sign(
        "https://example.test/essay",
        Some("Essay"),
        None,
        "A clipped passage.\n",
        21,
    )
}

#[test]
fn the_default_tier_signs_with_an_unassociated_key_linked_to_no_persona() {
    let persona = InMemoryProvider::from_seed([8; 32]);
    let key = UnassociatedKeypair::generate();
    let public = key.public_key().to_bytes();
    let signing = ClipSigning::new(Arc::new(Custodied(key)));
    assert_eq!(signing.tier(), KeyTier::Unassociated);

    let signed = clip(&signing).unwrap();
    assert_eq!(
        (signed.tier, signed.publisher),
        (KeyTier::Unassociated, public)
    );
    let known = [
        persona.master_public_key().to_bytes(),
        persona
            .derived_keypair(b"anon")
            .unwrap()
            .public_key()
            .to_bytes(),
    ];
    assert!(!known.contains(&signed.publisher));

    let chain = editions::verify_edition_chain(
        &signed.publisher,
        std::slice::from_ref(&signed.operation),
        editions::EditionLimits::default(),
    )
    .unwrap();
    assert_eq!(chain.head().body.kind, editions::EditionKind::Clip);
    let address = KnotAddress::parse(&signed.address).unwrap();
    let frame = open_clip(
        &address,
        std::slice::from_ref(&signed.operation),
        &signed.payload,
    )
    .unwrap();
    assert_eq!(frame.payload.source_url, "https://example.test/essay");

    assert!(signing.issued().is_empty());
    signing.record(Ok(signed));
    assert_eq!(signing.issued().len(), 1);
}

#[test]
fn the_associated_tier_signs_with_the_persona_clip_key_and_never_by_default() {
    let persona = InMemoryProvider::from_seed([9; 32]);
    let expected = persona
        .derived_keypair(b"turnstone.clip-edition.v1")
        .unwrap()
        .public_key()
        .to_bytes();
    let root = Arc::new(RootIdentity::Local(persona));

    let associated = ClipSigning::with_tier(root.clone(), KeyTier::Associated);
    let signed = clip(&associated).unwrap();
    assert_eq!(
        (signed.tier, signed.publisher),
        (KeyTier::Associated, expected)
    );

    let by_default = ClipSigning::new(root);
    let error = clip(&by_default).unwrap_err();
    assert!(error.contains("unassociated"), "{error}");
    by_default.record(Err(error));
    assert!(by_default.issued().is_empty());
    assert!(by_default.last_error().is_some());
}

#[test]
fn each_unassociated_clip_has_its_own_key_and_survives_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let open = || {
        ClipSigning::kept_in(
            Arc::new(FreshKeys::default()),
            KeyTier::Unassociated,
            directory.path().to_path_buf(),
        )
    };
    let signing = open();
    for _ in 0..2 {
        signing.record(Ok(clip(&signing).unwrap()));
    }
    let mut before: Vec<_> = signing.issued().into_iter().map(|c| c.address).collect();
    before.sort();
    before.dedup();
    assert_eq!(before.len(), 2);
    let publishers: std::collections::BTreeSet<_> =
        signing.issued().iter().map(|c| c.publisher).collect();
    assert_eq!(publishers.len(), 2);

    let again = open();
    let mut after: Vec<_> = again.issued().into_iter().map(|c| c.address).collect();
    after.sort();
    assert_eq!(after, before);
    assert_eq!(again.last_error(), None);

    let kept = directory.path().join("unassociated");
    let payload = std::fs::read_dir(kept)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "payload"))
        .unwrap();
    std::fs::write(payload, b"changed").unwrap();
    let damaged = open();
    assert_eq!(damaged.issued().len(), 1);
    assert!(damaged.last_error().unwrap().contains("refused"));
}
