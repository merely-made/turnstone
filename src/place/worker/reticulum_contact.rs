use graphshell_host::invitation::Contact;

use crate::place::SharedContainerId;

pub const EXCHANGE_AGAIN: &str =
    "this Reticulum contact predates device documents (version 1) and is refused; exchange contacts again";

const CONTACT_VERSION: u16 = 2;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "ContactRecord", into = "ContactRecord")]
pub struct ReticulumGraphContact {
    pub carrier: [u8; 32],
    noise: Contact,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactRecord {
    #[serde(default)]
    version: u16,
    carrier: [u8; 32],
    #[serde(default)]
    persona: String,
    #[serde(default)]
    device: String,
    #[serde(default, skip_serializing)]
    noise: Option<serde::de::IgnoredAny>,
}

impl TryFrom<ContactRecord> for ReticulumGraphContact {
    type Error = String;

    fn try_from(record: ContactRecord) -> Result<Self, String> {
        if record.version != CONTACT_VERSION {
            return Err(EXCHANGE_AGAIN.into());
        }
        let label = crate::place::lanes::RETICULUM_NOISE_LABEL;
        Ok(Self {
            carrier: record.carrier,
            noise: Contact::from_documents(label, record.persona, record.device)?,
        })
    }
}

impl From<ReticulumGraphContact> for ContactRecord {
    fn from(contact: ReticulumGraphContact) -> Self {
        let (persona, device) = contact.noise.documents();
        Self {
            version: CONTACT_VERSION,
            carrier: contact.carrier,
            persona: persona.to_owned(),
            device: device.to_owned(),
            noise: None,
        }
    }
}

impl ReticulumGraphContact {
    pub fn for_graph(
        identity: &dyn crate::place::lanes::PlaceIdentity,
        container: SharedContainerId,
    ) -> Result<Self, String> {
        let carrier = identity.carrier(&crate::place::lanes::reticulum_label(container.0))?;
        let label = crate::place::lanes::RETICULUM_NOISE_LABEL;
        let (persona, device) = identity.documents(label)?;
        Ok(Self {
            carrier: carrier.public_key().to_bytes(),
            noise: Contact::from_documents(label, persona, device)?,
        })
    }

    pub fn root(&self) -> [u8; 32] {
        self.noise.root()
    }

    pub(super) fn noise_peer(&self) -> [u8; 32] {
        self.noise.peer()
    }
}
