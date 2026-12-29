use identity::{DeviceKeypair, IdentityProvider};
use castellan_client::custody::{SharedKeyAct, SharedKeyState};

pub trait PlaceIdentity: IdentityProvider {
    fn carrier(&self, label: &str) -> Result<DeviceKeypair, String>;

    fn machine_keys(&self) -> Box<dyn identity::DeviceKeyProvider + '_>;

    fn documents(&self, label: &str) -> Result<(String, String), String>;

    /// Has custody make a key every machine of the persona shares, where this machine
    /// holds none yet (machine joining D20). A holder of the main key works it out.
    fn make_shared_key(&self, _salt: &[u8]) -> Result<(), String> {
        Ok(())
    }

    fn site_key(&self, salt: &[u8], act: SharedKeyAct) -> Result<SharedKeyState, String> {
        if !matches!(act, SharedKeyAct::Make | SharedKeyAct::Look) {
            return Err("this provider cannot choose between site keys".into());
        }
        let key = self.derived_public_key(salt).map_err(|error| error.to_string())?;
        Ok(SharedKeyState { public_key: Some(key.to_bytes()), ..Default::default() })
    }
}

pub fn transport_label(moot: [u8; 32]) -> String {
    gemot::moot::directory::writer_label(moot)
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

    fn machine_keys(&self) -> Box<dyn identity::DeviceKeyProvider + '_> {
        (**self).machine_keys()
    }

    fn make_shared_key(&self, salt: &[u8]) -> Result<(), String> {
        (**self).make_shared_key(salt)
    }

    fn site_key(&self, salt: &[u8], act: SharedKeyAct) -> Result<SharedKeyState, String> {
        (**self).site_key(salt, act)
    }
}

impl PlaceIdentity for crate::identity::RootIdentity {
    fn site_key(&self, salt: &[u8], act: SharedKeyAct) -> Result<SharedKeyState, String> {
        self.shared_key(salt, act).map_err(|error| error.to_string())
    }

    fn machine_keys(&self) -> Box<dyn identity::DeviceKeyProvider + '_> {
        match self {
            Self::Custody(custody) => Box::new(custody.device_keys(custody.device_label())),
            #[cfg(test)]
            Self::Local(provider) => provider.machine_keys(),
        }
    }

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
                if !label.starts_with("place-") {
                    return graphshell_host::invitation::InvitationParty::documents(custody, label);
                }
                let persona = identity::PersonaId::for_master(&custody.persona_public_key().to_bytes());
                let entry = castellan_client::custody::DeviceEntry {
                    label: label.into(), author: true, carrier: true, agree: false, services: Vec::new(),
                };
                let docs = custody.publish_device_entries(
                    *persona.as_uuid(), custody.device_label(), vec![entry],
                ).map_err(|e| e.to_string())?;
                graphshell_host::invitation::this_device(docs.persona, docs.devices, docs.tag)
            },
            #[cfg(test)]
            Self::Local(provider) => provider.documents(label),
        }
    }

    fn make_shared_key(&self, salt: &[u8]) -> Result<(), String> {
        self.shared_key(salt, castellan_client::custody::SharedKeyAct::Make)
            .map(drop)
            .map_err(|error| format!("make a key the persona's machines share: {error}"))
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
    fn machine_keys(&self) -> Box<dyn identity::DeviceKeyProvider + '_> {
        Box::new(test_device(self).0)
    }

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
        let author = self.machine_keys().author_public_key(persona, label.as_bytes())
            .map_err(|e| e.to_string())?.to_bytes();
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
            .and_then(|device| device.with_key(Role::Author, label, author))
            .map_err(|error| error.to_string())?
            .sign(CREATED, |hash| Ok::<_, Infallible>(signer.sign(hash).to_bytes()))
            .map_err(|error| format!("{error:?}"))?;
        let text = |object| serde_json::Value::Object(object).to_string();
        Ok((text(persona), text(device)))
    }
}

pub trait SeatSigner: PlaceIdentity {
    fn writer(&self, moot: [u8; 32]) -> Result<stickleback::Writer, String>;
}

impl<T: PlaceIdentity + ?Sized + 'static> SeatSigner for std::sync::Arc<T> {
    fn writer(&self, moot: [u8; 32]) -> Result<stickleback::Writer, String> {
        let label = transport_label(moot);
        let named = self.persona_public_key().to_bytes();
        let persona = identity::PersonaId::for_master(&named);
        let author = self.machine_keys().author_public_key(persona, label.as_bytes())
            .map_err(|e| e.to_string())?.to_bytes();
        let identity = self.clone();
        Ok(stickleback::Writer::elsewhere(author, named, move |bytes| {
            identity.machine_keys().author_sign(persona, label.as_bytes(), bytes)
                .map(|signature| signature.to_bytes()).map_err(|e| e.to_string())
        }))
    }
}

#[cfg(test)]
impl SeatSigner for identity::InMemoryProvider {
    fn writer(&self, moot: [u8; 32]) -> Result<stickleback::Writer, String> {
        std::sync::Arc::new(Self::from_seed(self.master_keypair().to_seed())).writer(moot)
    }
}

#[cfg(test)]
impl SeatSigner for crate::identity::RootIdentity {
    fn writer(&self, moot: [u8; 32]) -> Result<stickleback::Writer, String> {
        match self {
            Self::Local(provider) => provider.writer(moot),
            Self::Custody(_) => Err("a custody signer requires a retained handle".into()),
        }
    }
}

/// Only a listed machine can introduce itself here. Presentation proves who
/// signed; it never grants that person a role in the place.
pub(crate) fn present(
    moot: &gemot::moot::MootFile,
    identity: &std::sync::Arc<dyn PlaceIdentity>,
) -> Result<stickleback::Writer, String> {
    let label = transport_label(moot.moot_id().0);
    let named = identity.persona_public_key().to_bytes();
    let (list, device) = identity.documents(&label)?;
    let writer = identity.writer(moot.moot_id().0)?;
    let author = writer.public_key();
    let machines = moot.machine_directory();
    pollster::block_on(machines.present(&writer, list, device)).map_err(|e| e.to_string())?;
    pollster::block_on(machines.snapshot()).map_err(|e| e.to_string())?
        .author(named, author).map_err(|e| e.to_string())?;
    Ok(writer)
}
