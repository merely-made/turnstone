//! An independent, one-use loopback capability. It can only propose a
//! quotation; the receiving editor confirms the destination and body.
//! A reused loopback port sees only ciphertext. The key stays off the wire.
use super::Citation;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as BASE};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use uuid::Uuid;

pub const MAX_WIRE: usize = 1024 * 1024;
pub const LIFETIME: u64 = 120;
pub struct Ticket {
    port: u16,
    secret: [u8; 32],
    ends: u64,
}
fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    for chunk in bytes.chunks_exact_mut(16) {
        chunk.copy_from_slice(Uuid::new_v4().as_bytes());
    }
    bytes
}
impl Ticket {
    pub fn new(port: u16, now: u64) -> Self {
        Self {
            port,
            secret: random(),
            ends: now + LIFETIME,
        }
    }
    pub fn code(&self) -> String {
        format!(
            "knot-insert-v1:{}:{}:{}",
            self.port,
            self.ends,
            BASE.encode(self.secret)
        )
    }
    pub fn parse(code: &str, now: u64) -> Result<Self, String> {
        let error = "Paste a fresh local invitation from the open Knot note";
        let mut fields = code.trim().split(':');
        let (Some("knot-insert-v1"), Some(port), Some(end), Some(secret), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err(error.into());
        };
        let port = port.parse::<u16>().map_err(|_| error)?;
        let ends = end.parse::<u64>().map_err(|_| error)?;
        if port < 1024 || ends <= now || ends - now > LIFETIME {
            return Err(error.into());
        }
        let secret = BASE
            .decode(secret)
            .map_err(|_| error)?
            .try_into()
            .map_err(|_| error)?;
        Ok(Self { port, secret, ends })
    }
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/insert/v1", self.port)
    }
    pub fn seal(&self, quote: &Citation) -> Result<String, String> {
        quote.knot_uri()?;
        let wire = serde_json::to_vec(quote).map_err(|e| e.to_string())?;
        let mut nonce = XNonce::default();
        nonce.copy_from_slice(&random()[..24]);
        let sealed = XChaCha20Poly1305::new(&self.secret.into())
            .encrypt(&nonce, wire.as_slice())
            .map_err(|_| "Cannot prepare the quotation")?;
        let mut packet = nonce.to_vec();
        packet.extend_from_slice(&sealed);
        let body = BASE.encode(packet);
        if body.len() > MAX_WIRE {
            return Err("Selection too large for local pairing".into());
        }
        Ok(body)
    }
    pub fn open(&self, body: &[u8], now: u64) -> Result<Citation, String> {
        let error = "Invalid or expired insertion request";
        if now >= self.ends || body.len() > MAX_WIRE {
            return Err(error.into());
        }
        let packet = BASE.decode(body).map_err(|_| error)?;
        let (prefix, sealed) = packet.split_at_checked(24).ok_or(error)?;
        let mut nonce = XNonce::default();
        nonce.copy_from_slice(prefix);
        let plain = XChaCha20Poly1305::new(&self.secret.into())
            .decrypt(&nonce, sealed)
            .map_err(|_| error)?;
        let quote: Citation = serde_json::from_slice(&plain).map_err(|_| error)?;
        quote.knot_uri()?;
        Ok(quote)
    }
}
#[test]
fn editor_ticket_binds_only_a_fresh_exact_citation() {
    let first = Ticket::new(31240, 10);
    let copy = Ticket::parse(&first.code(), 11).unwrap();
    let quote = Citation {
        target: super::Target::part(
            &chirograph::document::Edition::new("a", "file:///private", "3", "csv"),
            "item",
        ),
        text: "Δ data".into(),
    };
    let body = copy.seal(&quote).unwrap();
    assert_eq!(first.open(body.as_bytes(), 12).unwrap(), quote);
    assert!(Ticket::new(31240, 10).open(body.as_bytes(), 12).is_err());
    assert!(first.open(body.as_bytes(), 130).is_err());
    assert!(Ticket::parse(&first.code(), 130).is_err());
    assert!(Ticket::parse("http://host/insert", 12).is_err());
    assert!(!copy.url().contains(&BASE.encode(first.secret)));
}
