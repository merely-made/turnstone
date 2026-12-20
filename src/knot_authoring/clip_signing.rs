use std::sync::{Arc, Mutex};

use gemot_site::clip::clip_address;
use gemot_site::editions::{self, EditionLimits, EditionOperation, EditionWriter};
use identity::KeyTier;

use super::clip_edition;

pub trait ClipKeySource: Send + Sync {
    fn clip_public(&self, tier: KeyTier) -> Result<[u8; 32], String>;

    fn clip_sign(&self, tier: KeyTier, bytes: &[u8]) -> Result<[u8; 64], String>;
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
        (self.keys.clip_sign(self.tier, bytes)).map_err(stickleback::SigningRefusal::Refused)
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
        let publisher = self.keys.clip_public(self.tier)?;
        let key = ClipKey {
            keys: Arc::clone(&self.keys),
            tier: self.tier,
            public: publisher,
        };
        let (operation, payload) = clip_edition(
            source_url,
            title,
            selector,
            knot_body,
            &mut EditionWriter::elsewhere(Box::new(key)),
            created_ms,
        )?;
        let chain = editions::verify_edition_chain(
            &publisher,
            std::slice::from_ref(&operation),
            EditionLimits::default(),
        )
        .map_err(|e| e.to_string())?;
        let address = clip_address(publisher, chain.head().id).to_string();
        Ok(SignedClip {
            tier: self.tier,
            publisher,
            address,
            operation,
            payload,
        })
    }

    pub(super) fn record(&self, signed: Result<SignedClip, String>) {
        match signed {
            Ok(clip) => {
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
