//! The address never goes in a command or a public listing. Bind a choice to
//! both the keys held by custody and the signed advertisements the owner saw.
use super::*;
use crate::place::catalogue::{ListingChoice, ListingReview};
use crate::place::lanes::PlaceIdentity;
use castellan_client::custody::{SharedKeyAct, SharedKeyState};
use std::collections::BTreeMap;

type Digest = [u8; 32];

pub(super) fn salt(moot: Digest, address: Digest) -> Vec<u8> {
    let mut salt = b"turnstone.place.protected-catalogue-id.v1/".to_vec();
    salt.extend(moot);
    salt.extend(address);
    salt
}

pub(super) fn id(public: Digest) -> Digest {
    *blake3::hash(&public).as_bytes()
}

struct Candidates {
    keys: BTreeMap<Digest, Digest>,
    active: BTreeMap<Digest, DiscoveredSite>,
    revision: Digest,
}

impl Candidates {
    // Only an exact, interrupted choice can be retried with a missing rival.
    // A site hint may arrive before its key. That is not a reason to choose
    // the key on this computer. A marker never signs or acts on its own.
    fn intent(&self, open: &OpenPlace, keep: Digest) -> (PathBuf, Digest) {
        let mut hash = blake3::Hasher::new();
        hash.update(b"turnstone.site-intent.v1/")
            .update(&open.binding.moot.0)
            .update(&open.subject)
            .update(&keep);
        for site in self.active.values() {
            hash.update(&site.digest);
        }
        let path = open
            .directory
            .join(format!("site-choice-{}", blake3::hash(&keep)));
        (path, *hash.finalize().as_bytes())
    }

    fn complete(&self, open: &OpenPlace) -> Result<(), String> {
        if self.active.keys().all(|key| self.keys.contains_key(key)) {
            return Ok(());
        }
        if self.keys.len() == 1 {
            let (path, expected) = self.intent(open, *self.keys.keys().next().unwrap());
            if std::fs::read(path).is_ok_and(|bytes| bytes == expected) {
                return Ok(());
            }
        }
        Err("waiting for the other machine's site key".into())
    }
}

fn candidates(
    moot: Digest,
    owner: Digest,
    address: Digest,
    state: SharedKeyState,
    sites: Vec<DiscoveredSite>,
) -> Candidates {
    let keys: BTreeMap<_, _> = state
        .public_key
        .into_iter()
        .chain(state.rivals)
        .map(|public| (id(public), public))
        .collect();
    let active: BTreeMap<_, _> = sites
        .into_iter()
        .filter(|site| {
            site.provider == owner
                && site.visibility == CatalogueVisibility::Members
                && *blake3::hash(site.address.as_bytes()).as_bytes() == address
        })
        .map(|site| (site.collection, site))
        .collect();
    let mut revision = blake3::Hasher::new();
    revision.update(b"turnstone.site-choice.v1/");
    revision.update(&moot).update(&owner).update(&address);
    for listing in keys.keys() {
        revision.update(&[0]).update(listing);
    }
    for site in active.values() {
        revision.update(&[1]).update(&site.digest);
    }
    Candidates {
        keys,
        active,
        revision: *revision.finalize().as_bytes(),
    }
}

fn inspect(
    open: &OpenPlace,
    identity: &dyn PlaceIdentity,
    address: Digest,
    sites: Vec<DiscoveredSite>,
) -> Result<Candidates, String> {
    if open.subject != identity.persona_public_key().to_bytes() {
        return Err("the place identity changed".into());
    }
    let moot = open.binding.moot.0;
    let state = identity.site_key(&salt(moot, address), SharedKeyAct::Look)?;
    Ok(candidates(moot, open.subject, address, state, sites))
}

pub(crate) fn review(
    open: &OpenPlace,
    identity: &dyn PlaceIdentity,
    command: &PlaceCommand,
    settings: &PlaceWorkerSettings,
) -> Result<Option<OfflinePlaceSnapshot>, String> {
    let now = settings.authority_clock.now_ms();
    let (address, sites) = match command {
        PlaceCommand::AdvertiseSite(draft) if draft.visibility == CatalogueVisibility::Members => {
            (draft.address.clone(), refresh(open, now)?)
        },
        PlaceCommand::ReviewListings { digest } => {
            let sites = refresh(open, now)?;
            let site = sites
                .iter()
                .find(|site| {
                    site.digest == *digest
                        && site.visibility == CatalogueVisibility::Members
                        && site.provider == open.subject
                })
                .ok_or("this members-only listing is no longer yours or has changed")?;
            (site.address.clone(), sites)
        },
        _ => return Ok(None),
    };
    let address_hash = *blake3::hash(address.as_bytes()).as_bytes();
    let current = inspect(open, identity, address_hash, sites)?;
    current.complete(open)?;
    if current.keys.len() < 2 && current.active.len() < 2 {
        if matches!(command, PlaceCommand::ReviewListings { .. }) {
            return Err("the duplicate listing is no longer current".into());
        }
        return Ok(None);
    }
    let options = current
        .keys
        .keys()
        .map(|&keep| {
            let label = current
                .active
                .get(&keep)
                .map(|site| (site.title.clone(), site.sequence));
            (
                ListingChoice {
                    address_hash,
                    revision: current.revision,
                    keep,
                },
                label,
            )
        })
        .collect();
    let mut snapshot = place_snapshot(open, open.binding.moot.0, settings)?;
    snapshot.listing_review = Some(ListingReview { address, options });
    Ok(Some(snapshot))
}

pub(crate) fn choose(
    open: &OpenPlace,
    identity: &dyn PlaceIdentity,
    choice: &ListingChoice,
    now: u64,
) -> Result<(), String> {
    let current = inspect(open, identity, choice.address_hash, refresh(open, now)?)?;
    current.complete(open)?;
    if choice.revision != current.revision || (current.keys.len() < 2 && current.active.len() < 2) {
        return Err("the listings changed; review them again".into());
    }
    let public_key = *current
        .keys
        .get(&choice.keep)
        .ok_or("that listing key is not held")?;
    let mut directory = load(open, CatalogueVisibility::Members)?;
    let mut withdrawals = Vec::new();
    for old in directory.outgoing(open.subject, now) {
        let listing = old.advertisement.collection.collection.collection_id.0;
        if listing != choice.keep && current.active.contains_key(&listing) {
            let hint = publishing::prepare_withdrawal(open, &mut directory, old, now)?;
            withdrawals.push(wire_bytes(open, &hint)?);
        }
    }
    if current.keys.len() > 1 {
        let (path, marker) = current.intent(open, choice.keep);
        muniment::atomic_file::write_bytes_atomic(&path, &marker).map_err(|e| e.to_string())?;
        let salt = salt(open.binding.moot.0, choice.address_hash);
        let chosen = identity.site_key(&salt, SharedKeyAct::Choose { public_key })?;
        if chosen.public_key != Some(public_key) || !chosen.rivals.is_empty() {
            return Err("the site keys changed; review them again".into());
        }
    }
    // Save all signed withdrawals together before broadcasting any. The
    // withdrawn collection and its contributions stay in the place history.
    // Refresh republishes the journal after a lost connection or restart.
    if !withdrawals.is_empty() {
        save(open, CatalogueVisibility::Members, &directory)?;
        if let Some(lanes) = &open.lanes {
            for bytes in withdrawals {
                lanes.publish_catalogue(bytes)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "listing_tests.rs"]
mod tests;
