use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use eidetic::{
    Hash,
    pack::{from_canonical, to_canonical},
};
use identity::{Ed25519PublicKey, Ed25519Signature};
use super::OpenPlace;
use proofs::Digest;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use stickleback::{
    GroupCiphertext, GroupControlFrame, GroupDirectFrame, GroupPrekeyBundle, GroupRecipientId,
};

use crate::place::version::KeptVersionScope;

pub(super) trait VersionArtifact {
    const KIND: &'static str;
    fn scope(&self) -> KeptVersionScope;
    fn seat(&self) -> Option<&GroupPrekeyBundle> { None }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct AuthorityCut {
    pub constitution: Digest,
    pub membership: Hash,
}

impl AuthorityCut {
    pub(super) fn current(snapshot: &gemot::moot::MootSnapshot) -> Result<Self, String> {
        Ok(Self {
            constitution: snapshot.governance.revision.clone(),
            membership: Hash::of(&to_canonical(&snapshot.membership.auth_heads).map_err(err)?),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Offer {
    pub scope: KeptVersionScope,
    pub person: [u8; 32],
    pub authority: AuthorityCut,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct ReaderPrekey {
    pub scope: KeptVersionScope,
    pub publisher: [u8; 32],
    pub prekey: GroupPrekeyBundle,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Control {
    pub control: GroupControlFrame,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<GroupDirectFrame>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Delivery {
    pub scope: KeptVersionScope,
    pub person: [u8; 32],
    pub recipient: GroupRecipientId,
    pub authority: AuthorityCut,
    pub publisher: GroupPrekeyBundle,
    pub frames: Vec<Control>,
    pub ciphertext: GroupCiphertext,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Receipt {
    pub scope: KeptVersionScope,
    pub recipient: GroupRecipientId,
    pub copy_digest: Hash,
}

macro_rules! version_artifacts {
    ($($artifact:ident => $kind:literal $( : $seat:ident )?),+ $(,)?) => { $(
        impl VersionArtifact for $artifact {
            const KIND: &'static str = $kind;
            fn scope(&self) -> KeptVersionScope { self.scope }
            $(fn seat(&self) -> Option<&GroupPrekeyBundle> { Some(&self.$seat) })?
        }
    )+ };
}

version_artifacts! {
    Offer => "offer",
    ReaderPrekey => "reader-prekey": prekey,
    Delivery => "delivery": publisher,
    Receipt => "verified-replacement",
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct SignedArtifact<T> {
    body: T,
    persona: [u8; 32],
    author: [u8; 32],
    signature: Vec<u8>,
}

impl<T: VersionArtifact + Serialize> SignedArtifact<T> {
    pub fn sign(body: T, open: &OpenPlace) -> Result<Self, String> {
        let mut value = Self {
            body,
            persona: open.subject,
            author: open.writer.public_key(),
            signature: Vec::new(),
        };
        value.check_writer(open)?;
        value.signature = open.writer.sign(&value.signed_bytes()?).map_err(err)?.to_vec();
        Ok(value)
    }

    fn signed_bytes(&self) -> Result<Vec<u8>, String> {
        to_canonical(&("turnstone.kept-version.artifact/v2", T::KIND, self.persona, self.author, &self.body))
            .map_err(err)
    }

    fn check_writer(&self, open: &OpenPlace) -> Result<(), String> {
        let scope = self.body.scope();
        if scope.moot != open.binding.moot {
            return Err("Version artifact belongs to another place".into());
        }
        if let Some(bundle) = self.body.seat() {
            let seat = bundle.listed_seat().map_err(err)?.ok_or("Missing version writer")?;
            if seat.persona != self.persona || seat.author != self.author || bundle.group.0 != scope.group_id() {
                return Err("Version prekey and signed writer do not match".into());
            }
        }
        pollster::block_on(open.moot.machine_directory().snapshot()).map_err(err)?
            .author(self.persona, self.author).map_err(err)?;
        Ok(())
    }

    fn verified(self, open: &OpenPlace) -> Result<([u8; 32], T), String> {
        let key = Ed25519PublicKey::from_bytes(&self.author).map_err(err)?;
        let signature = self
            .signature
            .as_slice()
            .try_into()
            .map_err(|_| "Malformed version artifact signature")?;
        if !key.verify(
            &self.signed_bytes()?,
            &Ed25519Signature::from_bytes(signature),
        ) {
            return Err("Version artifact signature did not verify".into());
        }
        self.check_writer(open)?;
        Ok((self.persona, self.body))
    }
}

pub(super) fn read<T: VersionArtifact + Serialize + DeserializeOwned>(
    path: &Path,
    open: &OpenPlace,
) -> Result<([u8; 32], T), String> {
    let limit = artifact_limit();
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(err)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() as u64 > limit {
        return Err("Version artifact exceeds the bundle budget".into());
    }
    from_canonical::<SignedArtifact<T>>(&bytes)
        .map_err(err)?
        .verified(open)
}

pub(super) fn write<T: VersionArtifact + Serialize>(
    path: &Path,
    artifact: &SignedArtifact<T>,
) -> Result<(), String> {
    let bytes = to_canonical(artifact).map_err(err)?;
    if bytes.len() as u64 > artifact_limit() {
        return Err("Version artifact exceeds the bundle budget".into());
    }
    let directory = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(err)?;
    file.write_all(&bytes).map_err(err)?;
    file.as_file().sync_all().map_err(err)?;
    file.persist_noclobber(path).map_err(err)?;
    Ok(())
}

fn artifact_limit() -> u64 {
    eidetic::bundle::BundleLimits::default()
        .max_bytes
        .saturating_mul(4)
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}
