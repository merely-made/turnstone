use graphshell::signed_clip::ContentKey;
use graphshell::smolweb::Reply;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

const CONTENT_KEY_BYTES: usize = 32;
const MAX_NAMES_BYTES: usize = 64 * 1024;

fn js_error(error: wasm_bindgen::JsValue) -> String {
    error.dyn_ref::<js_sys::Error>().map_or_else(
        || "the connection failed".into(),
        |error| error.message().into(),
    )
}

pub(super) async fn fetch_clip(
    url: String,
    limit: usize,
    wait_ms: i32,
    signal: web_sys::AbortSignal,
) -> Result<Vec<u8>, String> {
    let read = wasm_bindgen_futures::future_to_promise(async move {
        match fetch(&url, None, limit, &signal).await {
            Ok(Reply::Bytes { status: 200, bytes }) => {
                Ok(js_sys::Uint8Array::from(bytes.as_slice()).into())
            },
            Ok(Reply::Bytes { status: 404, .. }) => Err("it does not have this file".into()),
            Ok(Reply::Bytes { status, .. }) => Err(format!("it answered {status}").into()),
            Ok(Reply::Unreachable(problem)) | Err(problem) => Err(problem.into()),
        }
    });
    let wait = js_sys::Promise::new(&mut |_, reject| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_1(
                &reject,
                wait_ms,
                &"it took too long".into(),
            );
        }
    });
    JsFuture::from(js_sys::Promise::race(&js_sys::Array::of2(&read, &wait)))
        .await
        .map(|bytes| js_sys::Uint8Array::new(&bytes).to_vec())
        .map_err(|error| error.as_string().unwrap_or_else(|| js_error(error)))
}

pub(super) async fn fetch(
    url: &str,
    body: Option<&[u8]>,
    max_bytes: usize,
    signal: &web_sys::AbortSignal,
) -> Result<Reply, String> {
    let options = web_sys::RequestInit::new();
    options.set_method(if body.is_some() { "POST" } else { "GET" });
    options.set_mode(web_sys::RequestMode::Cors);
    options.set_credentials(web_sys::RequestCredentials::Omit);
    options.set_cache(web_sys::RequestCache::NoStore);
    options.set_redirect(web_sys::RequestRedirect::Error);
    options.set_referrer_policy(web_sys::ReferrerPolicy::NoReferrer);
    options.set_signal(Some(signal));
    if let Some(body) = body {
        options.set_body(&js_sys::Uint8Array::from(body));
    }
    let window = web_sys::window().ok_or("no browser window")?;
    let response = JsFuture::from(window.fetch_with_str_and_init(url, &options))
        .await
        .map_err(js_error)?
        .dyn_into::<web_sys::Response>()
        .map_err(js_error)?;
    let status = response.status();
    if status != 200 {
        return Ok(Reply::Bytes {
            status,
            bytes: Vec::new(),
        });
    }
    let reader = response
        .body()
        .ok_or("the answer is empty")?
        .get_reader()
        .dyn_into::<web_sys::ReadableStreamDefaultReader>()
        .map_err(|_| "the answer cannot be read")?;
    let mut bytes = Vec::new();
    loop {
        let part = JsFuture::from(reader.read()).await.map_err(js_error)?;
        let field = |name: &str| js_sys::Reflect::get(&part, &name.into()).map_err(js_error);
        if field("done")?.is_truthy() {
            break;
        }
        let chunk = js_sys::Uint8Array::new(&field("value")?);
        if bytes.len() + chunk.length() as usize > max_bytes {
            return Err("the answer is over the size limit".into());
        }
        bytes.extend(chunk.to_vec());
    }
    Ok(Reply::Bytes { status, bytes })
}

async fn ask_device(verb: &str, given: [&wasm_bindgen::JsValue; 3]) -> Result<Vec<u8>, String> {
    let field = |of: &wasm_bindgen::JsValue, name: &str| {
        js_sys::Reflect::get(of, &name.into()).map_err(js_error)
    };
    let device = field(&js_sys::global(), "graphshellDevice")?;
    if device.is_undefined() {
        return Err("only the browser extension can reach this computer".into());
    }
    let [subject, max_bytes, signal] = given;
    let answer = field(&device, verb)?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "this computer cannot be asked")?
        .call3(&device, subject, max_bytes, signal)
        .map_err(js_error)?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "this computer cannot be asked")?;
    let bytes = JsFuture::from(answer).await.map_err(js_error)?;
    Ok(js_sys::Uint8Array::new(&bytes).to_vec())
}

pub(super) async fn read_through_device(
    request: &[u8],
    max_bytes: usize,
    signal: &web_sys::AbortSignal,
) -> Result<Reply, String> {
    let request = String::from_utf8(request.to_vec()).map_err(|error| error.to_string())?;
    let max_bytes = (max_bytes as f64).into();
    let bytes = ask_device("read", [&request.into(), &max_bytes, signal]).await?;
    Ok(Reply::Bytes { status: 200, bytes })
}

/// Reads with a permission a friend gave this browser.
pub(super) async fn read_through_friend(
    permission: &str,
    request: &[u8],
    max_bytes: usize,
    signal: &web_sys::AbortSignal,
) -> Result<Reply, String> {
    let question = js_sys::Object::new();
    let set = |name: &str, value: &wasm_bindgen::JsValue| {
        js_sys::Reflect::set(&question, &name.into(), value).map_err(js_error)
    };
    set("permission", &permission.into())?;
    set("request", &js_sys::Uint8Array::from(request))?;
    let max_bytes = (max_bytes as f64).into();
    let bytes = ask_device("friend", [&question, &max_bytes, signal]).await?;
    Ok(Reply::Bytes { status: 200, bytes })
}

pub(super) async fn sign_through_device(
    clip: &str,
    max_bytes: usize,
    signal: &web_sys::AbortSignal,
) -> Result<Vec<u8>, String> {
    ask_device("sign", [&clip.into(), &(max_bytes as f64).into(), signal]).await
}

pub(super) fn has_device() -> bool {
    js_sys::Reflect::has(&js_sys::global(), &"graphshellDevice".into()).unwrap_or(false)
}

/// Leaves one clip with the person's other computers.
pub(super) async fn keep_through_device(clip: &str) -> Result<Vec<u8>, String> {
    let abort = web_sys::AbortController::new().map_err(|_| "this browser cannot stop this")?;
    let max_bytes = (MAX_NAMES_BYTES as f64).into();
    ask_device("keep", [&clip.into(), &max_bytes, &abort.signal()]).await
}

/// Reads one clip from this computer or the person's others.
pub(super) async fn held_through_device(
    address: &str,
    max_bytes: usize,
    signal: &web_sys::AbortSignal,
) -> Result<Vec<u8>, String> {
    ask_device(
        "held",
        [&address.into(), &(max_bytes as f64).into(), signal],
    )
    .await
}

pub(super) async fn unlock_through_device(
    lock: Vec<u8>,
    signal: web_sys::AbortSignal,
) -> Result<ContentKey, String> {
    let lock = js_sys::Uint8Array::from(lock.as_slice());
    let max_bytes = (CONTENT_KEY_BYTES as f64).into();
    let key = ask_device("unlock", [&lock, &max_bytes, &signal]).await?;
    let key: [u8; CONTENT_KEY_BYTES] = key
        .try_into()
        .map_err(|_| "this computer sent a damaged key")?;
    Ok(ContentKey::from_bytes(key))
}
