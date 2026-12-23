use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gemot_site::clip::{clip_address, open_clip};
use gemot_site::editions::{
    self, EditionBody, EditionId, EditionLimits, EditionOperation, EditionWriter,
};
use identity::KeyTier;

use super::clip_edition;

pub trait ClipKeySource: Send + Sync {
    fn clip_public(&self, tier: KeyTier) -> Result<[u8; 32], String>;

    fn clip_sign(&self, tier: KeyTier, public: &[u8; 32], bytes: &[u8])
    -> Result<[u8; 64], String>;
}

struct ClipKey {
    keys: Arc<dyn ClipKeySource>,
    tier: KeyTier,
    public: [u8; 32],
}

impl stickleback::WriterKey for ClipKey {
    fn public_key(&self) -> [u8; 32] {
        self.public
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], stickleback::SigningRefusal> {
        (self.keys.clip_sign(self.tier, &self.public, bytes))
            .map_err(stickleback::SigningRefusal::Refused)
    }
}

#[derive(Clone, Debug)]
pub struct SignedClip {
    pub tier: KeyTier,
    pub publisher: [u8; 32],
    pub address: String,
    pub operation: EditionOperation,
    pub payload: Vec<u8>,
}

pub struct ClipSigning {
    keys: Arc<dyn ClipKeySource>,
    tier: KeyTier,
    issued: Mutex<Vec<SignedClip>>,
    last_error: Mutex<Option<String>>,
    kept: Option<PathBuf>,
}

impl ClipSigning {
    pub fn new(keys: Arc<dyn ClipKeySource>) -> Arc<Self> {
        Self::with_tier(keys, KeyTier::Unassociated)
    }

    pub fn with_tier(keys: Arc<dyn ClipKeySource>, tier: KeyTier) -> Arc<Self> {
        Arc::new(Self {
            keys,
            tier,
            issued: Mutex::new(Vec::new()),
            last_error: Mutex::new(None),
            kept: None,
        })
    }

    pub fn from_env_kept_in(keys: Arc<dyn ClipKeySource>, directory: PathBuf) -> Arc<Self> {
        let tier = Self::from_env(Arc::clone(&keys)).tier;
        Self::kept_in(keys, tier, directory)
    }

    pub fn kept_in(keys: Arc<dyn ClipKeySource>, tier: KeyTier, directory: PathBuf) -> Arc<Self> {
        let (issued, refused) = kept::load(&directory);
        Arc::new(Self {
            keys,
            tier,
            issued: Mutex::new(issued),
            last_error: Mutex::new(refused),
            kept: Some(directory),
        })
    }

    pub fn from_env(keys: Arc<dyn ClipKeySource>) -> Arc<Self> {
        let tier = match std::env::var("TURNSTONE_CLIP_KEY_TIER").as_deref() {
            Ok("associated") => KeyTier::Associated,
            _ => KeyTier::Unassociated,
        };
        Self::with_tier(keys, tier)
    }

    pub fn tier(&self) -> KeyTier {
        self.tier
    }

    pub fn issued(&self) -> Vec<SignedClip> {
        self.issued.lock().map(|v| v.clone()).unwrap_or_default()
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|e| e.clone())
    }

    pub fn sign(
        &self,
        source_url: &str,
        title: Option<&str>,
        selector: Option<&str>,
        knot_body: &str,
        created_ms: u64,
    ) -> Result<SignedClip, String> {
        let (body, payload) = clip_edition(source_url, title, selector, knot_body, created_ms)?;
        let (publisher, edition, operation) = self.sign_edition(&body)?;
        let address = clip_address(publisher, edition).to_string();
        Ok(SignedClip {
            tier: self.tier,
            publisher,
            address,
            operation,
            payload,
        })
    }

    /// Signs one edition with this tier's key and checks it reads back.
    pub(super) fn sign_edition(
        &self,
        body: &EditionBody,
    ) -> Result<([u8; 32], EditionId, EditionOperation), String> {
        let signed = self.sign_made(|_| Ok((body.clone(), ())))?;
        Ok((signed.0, signed.1, signed.2))
    }

    /// Signs what `make` builds once it knows the key that will sign it.
    pub(super) fn sign_made<T>(
        &self,
        make: impl FnOnce(&[u8; 32]) -> Result<(EditionBody, T), String>,
    ) -> Result<([u8; 32], EditionId, EditionOperation, T), String> {
        let publisher = self.keys.clip_public(self.tier)?;
        let (body, made) = make(&publisher)?;
        let key = ClipKey {
            keys: Arc::clone(&self.keys),
            tier: self.tier,
            public: publisher,
        };
        let operation = EditionWriter::elsewhere(Box::new(key))
            .append(&body)
            .map_err(|e| e.to_string())?;
        let chain = editions::verify_edition_chain(
            &publisher,
            std::slice::from_ref(&operation),
            EditionLimits::default(),
        )
        .map_err(|e| e.to_string())?;
        Ok((publisher, chain.head().id, operation, made))
    }

    pub(super) fn record(&self, signed: Result<SignedClip, String>) {
        match signed {
            Ok(clip) => {
                if let Some(Err(reason)) = self.kept.as_ref().map(|dir| kept::save(dir, &clip)) {
                    return self.record(Err(format!("the signed clip was not kept: {reason}")));
                }
                if let Ok(mut issued) = self.issued.lock() {
                    issued.push(clip);
                }
                if let Ok(mut error) = self.last_error.lock() {
                    *error = None;
                }
            },
            Err(reason) => {
                if let Ok(mut error) = self.last_error.lock() {
                    *error = Some(reason);
                }
            },
        }
    }
}

mod kept {
    use super::*;

    const EDITION: &str = "edition";
    const PAYLOAD: &str = "payload";
    const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

    fn tier_name(tier: KeyTier) -> &'static str {
        match tier {
            KeyTier::Associated => "associated",
            KeyTier::Unassociated => "unassociated",
            KeyTier::Device => "device",
        }
    }

    fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        let written = std::fs::write(&temporary, bytes)
            .and_then(|()| std::fs::rename(&temporary, path))
            .map_err(|e| e.to_string());
        if written.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        written
    }

    pub(super) fn save(directory: &Path, clip: &SignedClip) -> Result<(), String> {
        let directory = directory.join(tier_name(clip.tier));
        std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let edition = directory.join(clip.operation.hash.to_string());
        write(&edition.with_extension(PAYLOAD), &clip.payload)?;
        let evidence = editions::encode_evidence(std::slice::from_ref(&clip.operation));
        write(&edition.with_extension(EDITION), &evidence)
    }

    fn read(path: &Path) -> Result<Vec<u8>, String> {
        let length = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
        if length > MAX_FILE_BYTES {
            return Err("too large".into());
        }
        std::fs::read(path).map_err(|e| e.to_string())
    }

    fn open(tier: KeyTier, path: &Path) -> Result<SignedClip, String> {
        let limits = EditionLimits::default();
        let evidence = read(path)?;
        let payload = read(&path.with_extension(PAYLOAD))?;
        let operations = editions::decode_evidence(&evidence, limits).map_err(|e| e.to_string())?;
        let [operation] = <[_; 1]>::try_from(operations).map_err(|_| "not one edition")?;
        let publisher = *operation.header.verifying_key.as_bytes();
        let chain =
            editions::verify_edition_chain(&publisher, std::slice::from_ref(&operation), limits)
                .map_err(|e| e.to_string())?;
        let address = clip_address(publisher, chain.head().id);
        open_clip(&address, std::slice::from_ref(&operation), &payload)
            .map_err(|e| e.to_string())?;
        Ok(SignedClip {
            tier,
            publisher,
            address: address.to_string(),
            operation,
            payload,
        })
    }

    pub(super) fn load(directory: &Path) -> (Vec<SignedClip>, Option<String>) {
        let (mut clips, mut refused) = (Vec::new(), None);
        for tier in [KeyTier::Associated, KeyTier::Unassociated] {
            let Ok(entries) = std::fs::read_dir(directory.join(tier_name(tier))) else {
                continue;
            };
            let mut paths: Vec<_> = (entries.flatten())
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|e| e == EDITION))
                .collect();
            paths.sort();
            for path in paths {
                match open(tier, &path) {
                    Ok(clip) => clips.push(clip),
                    Err(reason) => {
                        refused = Some(format!("a kept clip was refused: {reason}"));
                    },
                }
            }
        }
        (clips, refused)
    }
}
