// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! What a place acts with: the persona's provider, and this device's
//! carriers under per-place labels (dramatis persona document D96). A
//! carrier is bound by the certificate or ticket that names it, as before;
//! the persona's documents do not list it.

use identity::{DeviceKeypair, IdentityProvider};

/// The persona's provider, and this device's carrier keys.
pub trait PlaceIdentity: IdentityProvider {
    /// This device's carrier keypair under `label`.
    fn carrier(&self, label: &str) -> Result<DeviceKeypair, String>;

    /// The persona's signed document and this device's, the device listing
    /// its carrier under `label`; custody publishes that entry if missing.
    fn documents(&self, label: &str) -> Result<(String, String), String>;
}

/// The device carrier label of one place's transport. Each place has its
/// own, so two places this device joins are not linkable by its key.
pub fn transport_label(moot: [u8; 32]) -> String {
    format!("place-{}", hex(&moot))
}

/// The device carrier label a Reticulum contact's Noise key is listed
/// under: one per device, across its places (persona document D101).
pub const RETICULUM_NOISE_LABEL: &str = "reticulum";

/// The device carrier label of one place graph's Reticulum destination.
pub fn reticulum_label(container: [u8; 32]) -> String {
    format!("reticulum-{}", hex(&container))
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl<T: PlaceIdentity + ?Sized> PlaceIdentity for std::sync::Arc<T> {
    fn carrier(&self, label: &str) -> Result<DeviceKeypair, String> {
        (**self).carrier(label)
    }

    fn documents(&self, label: &str) -> Result<(String, String), String> {
        (**self).documents(label)
    }
}

impl PlaceIdentity for crate::identity::RootIdentity {
    fn carrier(&self, label: &str) -> Result<DeviceKeypair, String> {
        match self {
            Self::Custody(custody) => {
                use identity::DeviceKeyProvider;
                let persona = identity::PersonaId::for_master(&custody.master_public_key().to_bytes());
                (custody.device_keys(custody.device_label()).device_carrier(persona, label.as_bytes()))
                    .map_err(|error| format!("this device's carrier: {error}"))
            },
            #[cfg(test)]
            Self::Local(provider) => provider.carrier(label),
        }
    }

    fn documents(&self, label: &str) -> Result<(String, String), String> {
        match self {
            Self::Custody(custody) => {
                graphshell_host::invitation::InvitationParty::documents(custody, label)
            },
            #[cfg(test)]
            Self::Local(provider) => provider.documents(label),
        }
    }
}

#[cfg(test)]
fn test_device(provider: &identity::InMemoryProvider) -> (identity::InMemoryDeviceKeys, identity::PersonaId) {
    let master = provider.master_keypair();
    let persona = identity::PersonaId::for_master(&master.public_key().to_bytes());
    // A test device seed of its own, so its keys are not the master's.
    let seed = blake3::hash(&[b"turnstone test device".as_slice(), &master.to_seed()].concat());
    (identity::InMemoryDeviceKeys::from_seed(*seed.as_bytes()), persona)
}

#[cfg(test)]
impl PlaceIdentity for identity::InMemoryProvider {
    fn carrier(&self, label: &str) -> Result<DeviceKeypair, String> {
        use identity::DeviceKeyProvider;
        let (keys, persona) = test_device(self);
        (keys.device_carrier(persona, label.as_bytes())).map_err(|error| error.to_string())
    }

    /// Documents signed here, as custody would sign them.
    fn documents(&self, label: &str) -> Result<(String, String), String> {
        use identity::IdentityProvider;
        use insigne::document::{Role, device::DeviceDocument, persona::PersonaDocument};
        use std::convert::Infallible;
        const CREATED: &str = "2026-12-09T00:00:00Z";
        let (keys, persona) = test_device(self);
        let tag = identity::device_tag(keys.device(), persona);
        let carrier = self.carrier(label)?.public_key().to_bytes();
        let signer = keys.device().keypair();
        let master = self.master_keypair();
        let listing = PersonaDocument::new(self.master_public_key().to_bytes())
            .with_device(&tag, signer.public_key().to_bytes())
            .map_err(|error| error.to_string())?;
        let persona = listing
            .sign(CREATED, |hash| Ok::<_, Infallible>(master.sign(hash).to_bytes()))
            .map_err(|error| format!("{error:?}"))?;
        let device = DeviceDocument::new(&listing, &tag)
            .and_then(|device| device.with_key(Role::Carrier, label, carrier))
            .map_err(|error| error.to_string())?
            .sign(CREATED, |hash| Ok::<_, Infallible>(signer.sign(hash).to_bytes()))
            .map_err(|error| format!("{error:?}"))?;
        let text = |object| serde_json::Value::Object(object).to_string();
        Ok((text(persona), text(device)))
    }
}
