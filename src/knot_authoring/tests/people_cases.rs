use std::sync::Arc;

use graphshell_host::{coop, invitation};
use identity::{DeviceKeyProvider, IdentityProvider};
use insigne::document::{Role, device::DeviceDocument, persona::PersonaDocument};
use zeroize::Zeroizing;

use super::clip_signing_cases::two_signed_clips;
use super::*;
use crate::browse::SeenClips;
use crate::graph_coop::live_link::{LiveLink, guest_on_card};

#[derive(Clone)]
struct Person {
    seed: u8,
    labels: &'static [&'static str],
    day: &'static str,
}

impl Person {
    fn new(seed: u8) -> Self {
        Self {
            seed,
            labels: &["share"],
            day: "2026-12-22T00:00:00Z",
        }
    }

    fn device(&self) -> identity::InMemoryDeviceKeys {
        identity::InMemoryDeviceKeys::from_seed([self.seed + 100; 32])
    }

    fn master(&self) -> (identity::InMemoryProvider, identity::PersonaId) {
        let provider = identity::InMemoryProvider::from_seed([self.seed; 32]);
        let persona = identity::PersonaId::for_master(&provider.master_public_key().to_bytes());
        (provider, persona)
    }
}

impl ReaderKeys for Person {
    fn card(&self) -> Result<KeyCard, String> {
        use std::convert::Infallible;
        let (provider, persona) = self.master();
        let keys = self.device();
        let tag = identity::device_tag(keys.device(), persona);
        let (master, signer) = (provider.master_keypair(), keys.device().keypair());
        let listing = PersonaDocument::new(provider.master_public_key().to_bytes())
            .with_device(&tag, signer.public_key().to_bytes())
            .unwrap();
        let mut device = DeviceDocument::new(&listing, &tag).unwrap();
        for label in self.labels {
            let key = keys.agreement_key(persona, label.as_bytes()).unwrap();
            device = device
                .with_key(Role::Agree, label, key.public_key())
                .unwrap();
        }
        let carrier = keys.device_carrier(persona, coop::LABEL.as_bytes());
        let carrier = carrier.unwrap().public_key().to_bytes();
        device = device
            .with_key(Role::Carrier, coop::LABEL, carrier)
            .unwrap();
        let listing = listing
            .sign(self.day, |hash| {
                Ok::<_, Infallible>(master.sign(hash).to_bytes())
            })
            .unwrap();
        let device = device
            .sign(self.day, |hash| {
                Ok::<_, Infallible>(signer.sign(hash).to_bytes())
            })
            .unwrap();
        let text = |object| serde_json::Value::Object(object).to_string();
        KeyCard::new(text(listing), vec![text(device)])
    }

    fn reader_secret(&self) -> Result<Zeroizing<[u8; 32]>, String> {
        let (_, persona) = self.master();
        let key = self.device().agreement_key(persona, b"share");
        key.map(|key| key.secret())
            .map_err(|error| error.to_string())
    }
}

fn opens(shared: &SharedClip, reader: Option<&Person>) -> Result<String, String> {
    let mut seen = SeenClips::default();
    seen.read_as(reader.map(|person| Arc::new(person.clone()) as Arc<dyn ReaderKeys>));
    let page = seen.open(&shared.link, &std::fs::read(&shared.file).unwrap())?;
    Ok(page.body)
}

#[test]
fn only_the_people_on_the_chosen_cards_and_the_author_open_what_is_shared() {
    let (ann, ben, eve) = (Person::new(1), Person::new(2), Person::new(3));
    let folder = tempfile::tempdir().unwrap();
    let (cards, online) = (folder.path().join("people"), folder.path().join("online"));
    let site = folder.path().join("Garden");
    std::fs::create_dir_all(&online).unwrap();
    std::fs::create_dir_all(&site).unwrap();
    std::fs::write(site.join("index.md"), "Meet at noon.").unwrap();
    let sent = folder.path().join("from ben.keycard");
    ben.card().unwrap().write(&sent).unwrap();
    let kept = add_card(&cards, "Ben", &sent).unwrap();
    assert_eq!(kept, cards.join("Ben.keycard"));

    let people = ForPeople::on_cards(&ann, &[kept]).unwrap();
    assert!(ForPeople::on_cards(&ann, &[]).is_err());
    let signing = two_signed_clips();
    let newest = signing.newest().unwrap();
    let clip = share_clip_for(&signing, &newest, &people, &online, 9).unwrap();
    let garden = share_folder(&signing, &site, &online, Some(&people), 9).unwrap();
    for (shared, words) in [(clip, "Second."), (garden, "Meet at noon.")] {
        for named in [&ann, &ben] {
            assert!(opens(&shared, Some(named)).unwrap().contains(words));
        }
        assert_eq!(
            opens(&shared, Some(&eve)).unwrap_err(),
            "This is only for the people it names"
        );
        assert!(opens(&shared, None).unwrap_err().contains("Unlock"));
        let bytes = std::fs::read(&shared.file).unwrap();
        let shown = (bytes.windows(words.len())).any(|part| part == words.as_bytes());
        assert!(!shown, "the file shows what it holds");
    }
}

#[test]
fn a_kept_card_takes_newer_documents_and_refuses_someone_else() {
    let folder = tempfile::tempdir().unwrap();
    let cards = folder.path().join("people");
    let sent = folder.path().join("card.keycard");
    let add = |person: &Person| {
        person.card().and_then(|card| card.write(&sent))?;
        add_card(&cards, "Ben", &sent)
    };
    let ben = Person::new(2);
    let kept = add(&ben).unwrap();
    let old = KeyCard::read(&kept).unwrap();
    let newer = Person {
        day: "2026-12-23T00:00:00Z",
        labels: &["other", "share"],
        ..ben.clone()
    };
    add(&newer).unwrap();
    let updated = KeyCard::read(&kept).unwrap();
    assert_ne!(updated, old);
    add(&ben).unwrap();
    assert_eq!(KeyCard::read(&kept).unwrap(), updated);
    let other = add(&Person::new(3)).unwrap_err();
    assert!(other.contains("someone else"));
    assert_eq!(KeyCard::read(&kept).unwrap(), updated);

    let unready = Person {
        labels: &["other"],
        ..ben
    };
    let refused = unready.card().unwrap_err();
    assert!(refused.contains("no key for shared links"));
    std::fs::write(&sent, "{}").unwrap();
    assert!(add_card(&cards, "Ben", &sent).is_err());
}

#[test]
fn a_live_link_gives_its_guest_the_invitation_and_nobody_else() {
    let (ann, ben, eve) = (Person::new(1), Person::new(2), Person::new(3));
    let folder = tempfile::tempdir().unwrap();
    let card = folder.path().join("ben.keycard");
    ben.card().unwrap().write(&card).unwrap();
    let (owner, _) = ann.master();
    let invite = |ends: u64| {
        let graph = uuid::Uuid::from_u128(7);
        let guest = guest_on_card(&card).unwrap();
        let now = coop::now_ms() - 60_000;
        let invited =
            coop::Invitation::issue(&owner, &coop::TERMS, graph, guest, false, now, now + ends);
        let contact = coop::Card {
            version: invitation::VERSION,
            session: graph,
            owner: coop::Contact::create(&owner, &coop::TERMS).unwrap(),
            ticket: "where-ann-is".into(),
        };
        let exported = |name: &str| folder.path().join(name);
        coop::network::write_json(&exported("invitation.json"), &invited.unwrap()).unwrap();
        coop::network::write_json(&exported("contact.json"), &contact).unwrap();
        let live = LiveLink::exported(folder.path()).unwrap();
        live.share(&two_signed_clips(), &ann, folder.path(), 9)
            .unwrap()
    };

    let shared = invite(3_600_000);
    let bytes = std::fs::read(&shared.file).unwrap();
    assert!(!bytes.windows(12).any(|part| part == b"where-ann-is"));
    let mut seen = SeenClips::default();
    seen.read_as(Some(Arc::new(ben.clone())));
    let page = seen.open(&shared.link, &bytes).unwrap().body;
    assert!(page.contains("It is not a copy") && page.contains("You may read it until"));
    assert!(!page.contains("where-ann-is"));
    let kept = folder.path().join("invited");
    let graph = seen.live(&shared.link).unwrap().keep(&kept).unwrap();
    assert!(LiveLink::exported(&kept.join(graph.to_string())).is_ok());
    seen.read_as(Some(Arc::new(eve.clone())));
    assert!(
        seen.live(&shared.link).is_none(),
        "another profile keeps nothing"
    );
    assert_eq!(
        opens(&shared, Some(&eve)).unwrap_err(),
        "This is only for the people it names"
    );

    let ended = invite(30_000);
    assert!(opens(&ended, Some(&ben)).unwrap().contains("has ended"));
}

#[test]
fn a_newer_key_card_stops_a_coop_visit_even_if_the_old_device_has_not_heard() {
    use crate::graph_coop::known_lists::heard_here;
    let root = tempfile::tempdir().unwrap();
    let people = root.path().join("people");
    std::fs::create_dir(&people).unwrap();
    let (ann, ben) = (Person::new(1), Person::new(2));
    let (owner, _) = ann.master();
    let (guest, _) = ben.master();
    let graph = uuid::Uuid::from_u128(57);
    let now = coop::now_ms();
    let grant = coop::Invitation::issue(
        &owner, &coop::TERMS, graph, coop::Contact::create(&guest, &coop::TERMS).unwrap(),
        false, now, now + 60_000,
    ).unwrap();
    let contact = coop::Card {
        version: invitation::VERSION,
        session: graph,
        owner: grant.owner.clone(),
        ticket: "where-ann-is".into(),
    };
    let check = || heard_here(root.path(), &grant, &contact, None);
    check().unwrap();
    let other = Person::new(3);
    other.card().unwrap().write(&people.join("Ann.keycard")).unwrap();
    check().unwrap();
    // Same person, a later signed list with only the other machine on it.
    let changed = Person { day: "2026-12-28T00:00:00Z", ..ann };
    changed.card().unwrap().write(&people.join("Ann.keycard")).unwrap();
    assert!(check().unwrap_err().contains("no longer on its owner's list"));
}
