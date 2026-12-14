// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Signed, addressed artifacts of one version group, independent of carriage.
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use eidetic::{
    Hash,
    pack::{from_canonical, to_canonical},
};
use identity::{Ed25519PublicKey, Ed25519Signature, IdentityProvider};
use insigne::attestation::DerivedKeyAttestation;
use proofs::Digest;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use stickleback::{
    GroupCiphertext, GroupControlFrame, GroupDirectFrame, GroupPrekeyBundle, GroupRecipientId,
    stable_writer_subject,
};

use crate::place::version::KeptVersionScope;

pub(super) trait VersionArtifact {
    const KIND: &'static str;
    fn scope(&self) -> KeptVersionScope;
}

/// Signed causal witnesses from the live Moot, not a license to skip its fold.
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
    ($($artifact:ident => $kind:literal),+ $(,)?) => { $(
        impl VersionArtifact for $artifact {
            const KIND: &'static str = $kind;
            fn scope(&self) -> KeptVersionScope { self.scope }
        }
    )+ };
}

version_artifacts! {
    Offer => "offer",
    ReaderPrekey => "reader-prekey",
    Delivery => "delivery",
    Receipt => "verified-replacement",
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct SignedArtifact<T> {
    body: T,
    attestation: DerivedKeyAttestation,
    signature: Vec<u8>,
}

impl<T: VersionArtifact + Serialize> SignedArtifact<T> {
    pub fn sign(body: T, identity: &dyn IdentityProvider) -> Result<Self, String> {
        let salt = signing_salt(body.scope());
        let bytes = signed_bytes(&body)?;
        let attestation = identity.attest_derived_key(&salt).map_err(err)?;
        let (key, signature) = identity.sign_derived(&salt, &bytes).map_err(err)?;
        if attestation.derived() != &key {
            return Err("Version artifact signer changed".into());
        }
        Ok(Self {
            body,
            attestation,
            signature: signature.to_vec(),
        })
    }

    pub fn verified(self) -> Result<([u8; 32], T), String> {
        let signer = *self.attestation.derived();
        let root = stable_writer_subject(
            signer,
            Some(&self.attestation),
            &signing_salt(self.body.scope()),
        )
        .map_err(err)?;
        let key = Ed25519PublicKey::from_bytes(&signer).map_err(err)?;
        let signature = self
            .signature
            .as_slice()
            .try_into()
            .map_err(|_| "Malformed version artifact signature")?;
        if !key.verify(
            &signed_bytes(&self.body)?,
            &Ed25519Signature::from_bytes(signature),
        ) {
            return Err("Version artifact signature did not verify".into());
        }
        Ok((root, self.body))
    }
}

fn signing_salt(scope: KeptVersionScope) -> Vec<u8> {
    [
        b"turnstone.kept-version.artifact/v1\0".as_slice(),
        &scope.group_id(),
    ]
    .concat()
}

fn signed_bytes<T: VersionArtifact + Serialize>(body: &T) -> Result<Vec<u8>, String> {
    to_canonical(&("turnstone.kept-version.artifact/v1", T::KIND, body)).map_err(err)
}

pub(super) fn read<T: VersionArtifact + Serialize + DeserializeOwned>(
    path: &Path,
) -> Result<([u8; 32], T), String> {
    // CBOR may encode byte vectors as integer arrays. The bound budgets that
    // overhead and the control frames without lowering the archive limit.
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
        .verified()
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
