use identity::{DeviceKeypair, IdentityProvider};

pub trait PlaceIdentity: IdentityProvider {
    fn carrier(&self, label: &str) -> Result<DeviceKeypair, String>;

    fn documents(&self, label: &str) -> Result<(String, String), String>;
}

pub fn transport_label(moot: [u8; 32]) -> String {
    format!("place-{}", hex(&moot))
}

pub const RETICULUM_NOISE_LABEL: &str = "reticulum";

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
                let persona = identity::PersonaId::for_master(&custody.persona_public_key().to_bytes());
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
