use std::cell::RefCell;
use std::fmt::Display;

use friend_reads::{Asking, Permission};
use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey};
use wasm_bindgen::prelude::*;

thread_local! {
    static OPEN: RefCell<Option<(Vec<String>, Endpoint)>> = const { RefCell::new(None) };
}

fn js(problem: impl Display) -> JsError {
    JsError::new(&problem.to_string())
}

fn key(secret: &[u8]) -> Result<SecretKey, JsError> {
    let secret: [u8; 32] = secret
        .try_into()
        .map_err(|_| js("this browser's own key is damaged"))?;
    Ok(SecretKey::from_bytes(&secret))
}

fn now_ms() -> u64 {
    js_sys::Date::now() as u64
}

/// The file to give a friend.
#[wasm_bindgen]
pub fn reading_request(secret: &[u8], name: &str) -> Result<String, JsError> {
    let asking = Asking::new(name, *key(secret)?.public().as_bytes()).map_err(js)?;
    asking.to_file().map_err(js)
}

fn held(secret: &[u8], file: &[u8]) -> Result<(SecretKey, Permission), JsError> {
    let secret = key(secret)?;
    let permission = Permission::open(file).map_err(js)?;
    permission
        .held_by(secret.public().as_bytes(), now_ms())
        .map_err(js)?;
    Ok((secret, permission))
}

#[wasm_bindgen]
pub struct Held {
    id: String,
    persona: String,
    from: String,
    ends_at_ms: f64,
}

#[wasm_bindgen]
impl Held {
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.id.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn persona(&self) -> String {
        self.persona.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn from(&self) -> String {
        self.from.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn ends_at_ms(&self) -> f64 {
        self.ends_at_ms
    }
}

/// Incorporate a verified machine proof into the existing contact, never into
/// another friend with the same name. The browser's secret stays in the reader.
#[wasm_bindgen]
pub fn remember_friend(secret: &[u8], file: &[u8], previous: Option<String>) -> Result<String, JsError> {
    let (_, permission) = held(secret, file)?;
    let known = previous.as_deref().map(serde_json::from_str).transpose().map_err(js)?;
    let contact = permission.contact(known).map_err(js)?;
    serde_json::to_string(&contact).map_err(js)
}

/// The public proofs for a verified friend, without relay addresses.
#[wasm_bindgen]
pub fn friend_proof(secret: &[u8], file: &[u8]) -> Result<String, JsError> {
    let (_, permission) = held(secret, file)?;
    permission.contact_proof().map_err(js)
}

/// Checks a file from a friend before it is kept.
#[wasm_bindgen]
pub fn check_permission(secret: &[u8], file: &[u8]) -> Result<Held, JsError> {
    let (_, permission) = held(secret, file)?;
    let id = permission.id();
    Ok(Held {
        id: id.iter().map(|byte| format!("{byte:02x}")).collect(),
        persona: permission.persona().map_err(js)?.iter().map(|b| format!("{b:02x}")).collect(),
        from: permission.from.clone(),
        ends_at_ms: permission.ends_at_ms() as f64,
    })
}

async fn endpoint(secret: SecretKey, relays: &[String]) -> Result<Endpoint, JsError> {
    let open = OPEN.with_borrow(|open| {
        open.as_ref()
            .filter(|(through, _)| through == relays)
            .map(|(_, endpoint)| endpoint.clone())
    });
    if let Some(endpoint) = open {
        return Ok(endpoint);
    }
    let urls: Vec<RelayUrl> = (relays.iter())
        .map(|relay| relay.parse().map_err(js))
        .collect::<Result<_, _>>()?;
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Custom(urls.into_iter().collect()))
        .secret_key(secret)
        .bind()
        .await
        .map_err(js)?;
    OPEN.set(Some((relays.to_vec(), endpoint.clone())));
    Ok(endpoint)
}

/// Asks one friend for one page. The relay carries it and cannot read it.
#[wasm_bindgen]
pub async fn read_through_friend(
    secret: Vec<u8>,
    file: Vec<u8>,
    request: Vec<u8>,
    max_bytes: usize,
) -> Result<Vec<u8>, JsError> {
    let (secret, permission) = held(&secret, &file)?;
    let computer = EndpointId::from_bytes(&permission.computer).map_err(js)?;
    let mut address = EndpointAddr::new(computer);
    for relay in &permission.relays {
        address = address.with_relay_url(relay.parse().map_err(js)?);
    }
    let endpoint = endpoint(secret, &permission.relays).await?;
    let connection = endpoint
        .connect(address, &friend_reads::wire_alpn())
        .await
        .map_err(|_| js("your friend's computer could not be reached"))?;
    let (mut send, mut receive) = connection.open_bi().await.map_err(js)?;
    send.write_all(&friend_reads::ask(&permission.id(), &request))
        .await
        .map_err(js)?;
    send.finish().map_err(js)?;
    let answered = receive
        .read_to_end(max_bytes.saturating_add(1))
        .await
        .map_err(|_| js("your friend's computer stopped answering"))?;
    connection.close(0u32.into(), b"read");
    friend_reads::answered(&answered).map_err(js)
}
