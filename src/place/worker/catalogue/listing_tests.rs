use super::*;
use identity::InMemoryProvider;
use std::sync::Mutex;

struct Diverged {
    provider: InMemoryProvider,
    held: Mutex<SharedKeyState>,
}

impl IdentityProvider for Diverged {
    fn master_public_key(&self) -> identity::Ed25519PublicKey {
        self.provider.master_public_key()
    }
    fn derive_keypair(
        &self,
        salt: &[u8],
    ) -> Result<identity::Ed25519Keypair, identity::IdentityError> {
        self.provider.derive_keypair(salt)
    }
    fn attest_derived_key(
        &self,
        salt: &[u8],
    ) -> Result<insigne::DerivedKeyAttestation, identity::IdentityError> {
        self.provider.attest_derived_key(salt)
    }
}
impl PlaceIdentity for Diverged {
    fn machine_keys(&self) -> Box<dyn identity::DeviceKeyProvider + '_> {
        self.provider.machine_keys()
    }
    fn carrier(&self, label: &str) -> Result<identity::DeviceKeypair, String> {
        self.provider.carrier(label)
    }
    fn documents(&self, label: &str) -> Result<(String, String), String> {
        self.provider.documents(label)
    }
    fn site_key(&self, _: &[u8], act: SharedKeyAct) -> Result<SharedKeyState, String> {
        let mut state = self.held.lock().unwrap();
        match act {
            SharedKeyAct::Look | SharedKeyAct::Make => {},
            SharedKeyAct::Choose { public_key } => {
                assert!(state.public_key == Some(public_key) || state.rivals.contains(&public_key));
                state.public_key = Some(public_key);
                state.rivals.clear();
            },
            _ => panic!("unexpected site operation"),
        }
        Ok(state.clone())
    }
}

#[test]
fn duplicate_listings_wait_for_keys_retry_a_choice_and_keep_the_withdrawn_history() {
    let root = tempfile::tempdir().unwrap();
    let owner = Arc::new(Diverged {
        provider: InMemoryProvider::from_seed([27; 32]),
        held: Mutex::new(SharedKeyState {
            public_key: Some([10; 32]),
            ..Default::default()
        }),
    });
    let settings = PlaceWorkerSettings {
        authority_clock: AuthorityClock::Fixed(104),
        ..Default::default()
    };
    let binding = found_place(root.path(), &shared(&owner), "garden", &settings).unwrap();
    let reopen = || {
        open_cached_place(root.path(), &binding, &shared(&owner), &settings)
            .unwrap()
            .0
    };
    let open = reopen();
    let mut draft = CatalogueSiteDraft {
        visibility: CatalogueVisibility::Members,
        address: "gemini://garden.test/".into(),
        title: "Ferns".into(),
        abstract_text: "The conservatory".into(),
        scroll_subject: Some(5),
    };
    advertise(&open, &owner, &draft, 105).unwrap();
    owner.held.lock().unwrap().public_key = Some([11; 32]);
    draft.title = "Moss".into();
    advertise(&open, &owner, &draft, 106).unwrap();
    let settings = PlaceWorkerSettings {
        authority_clock: AuthorityClock::Fixed(110),
        ..Default::default()
    };
    let sites = refresh(&open, 110).unwrap();
    assert_eq!(sites.len(), 2);
    let cmd = PlaceCommand::ReviewListings {
        digest: sites[0].digest,
    };
    assert!(review(&open, &owner, &cmd, &settings).is_err());
    owner.held.lock().unwrap().rivals.push([10; 32]);
    let review_at = |place: &OpenPlace| {
        review(place, &owner, &cmd, &settings)
            .unwrap()
            .unwrap()
            .listing_review
            .unwrap()
    };
    let options = review_at(&open).options;
    assert_eq!(options.len(), 2);
    assert_eq!(
        refresh(&open, 110).unwrap(),
        sites,
        "asking must not choose"
    );
    let choice = &options
        .iter()
        .find(|(c, _)| c.keep == id([10; 32]))
        .unwrap()
        .0;
    owner.held.lock().unwrap().rivals.push([12; 32]);
    assert!(choose(&open, &owner, choice, 110).is_err(), "stale review");
    owner.held.lock().unwrap().rivals.pop();
    let cache = root.path().join("protected-catalogue-hints.cbor");
    let before_commit = std::fs::read(&cache).unwrap();
    choose(&open, &owner, choice, 110).unwrap();
    assert_eq!(owner.held.lock().unwrap().public_key, Some([10; 32]));
    assert_eq!(refresh(&open, 111).unwrap().len(), 1);
    // Simulate a crash after the key change and before the local journal commit.
    drop(open);
    std::fs::write(cache, before_commit).unwrap();
    let open = reopen();
    let retry = review_at(&open);
    assert_eq!(retry.options.len(), 1);
    choose(&open, &owner, &retry.options[0].0, 111).unwrap();
    assert!(choose(&open, &owner, choice, 112).is_err());
    drop(open);
    let open = reopen();
    let rows = refresh(&open, 113).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "Ferns");
    let withdrawn = outgoing(&open, open.subject, 113)
        .unwrap()
        .into_iter()
        .find(|hint| hint.advertisement.description.is_none())
        .unwrap();
    let version = withdrawn.advertisement.collection;
    assert_eq!(version.collection.collection_id.0, id([11; 32]));
    assert_eq!(withdrawn.advertisement.sequence, 2);
    let history = pollster::block_on(
        open.moot
            .authorized_collection(version.collection.collection_id, 113),
    )
    .unwrap()
    .unwrap();
    assert_eq!(history.version, version);
    assert!(!history.selected.is_empty());
}
