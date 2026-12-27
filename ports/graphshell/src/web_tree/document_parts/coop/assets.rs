//! Review exact pixels or audio without appending an untrusted document,
//! using the selected resource only. Closing a reading retires the URL.
use super::*;
use wasm_bindgen::JsCast;

pub(super) struct Media {
    overlay: web_sys::Element,
    url: String,
    key: Option<ItemKey>,
}
impl Drop for Media {
    fn drop(&mut self) {
        self.overlay.remove();
        let _ = web_sys::Url::revoke_object_url(&self.url);
    }
}

fn show(key: Option<ItemKey>, mime: &str, data: &[u8]) -> Result<Media, String> {
    let tag = match mime {
        "image/png" | "image/jpeg" | "image/webp" => "img",
        "audio/wav" | "audio/mpeg" | "audio/mp4" | "audio/ogg" | "audio/webm" => "audio",
        "video/mp4" | "video/webm" => "video",
        _ => return Err("Unsupported media in this reading".into()),
    };
    let doc = crate::window()?
        .document()
        .ok_or("Browser document unavailable")?;
    let fail = |_: wasm_bindgen::JsValue| "Could not show selected media".to_string();
    let overlay = doc.create_element("dialog").map_err(fail)?;
    let preview = doc.create_element(tag).map_err(fail)?;
    let close = doc.create_element("button").map_err(fail)?;
    close.set_text_content(Some("Close preview"));
    let form = doc.create_element("form").map_err(fail)?;
    form.set_attribute("method", "dialog").map_err(fail)?;
    form.append_child(&close).map_err(fail)?;
    overlay.append_child(&form).map_err(fail)?;
    preview
        .set_attribute("style", "max-width:85vw;max-height:70vh")
        .map_err(fail)?;
    preview.set_attribute("controls", "").map_err(fail)?;
    preview
        .set_attribute("controlslist", "nodownload")
        .map_err(fail)?;
    preview
        .set_attribute("alt", "Approved pixels")
        .map_err(fail)?;
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(data));
    let info = web_sys::BlobPropertyBag::new();
    info.set_type(mime);
    let blob =
        web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &info).map_err(fail)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(fail)?;
    let media = Media { overlay, url, key };
    preview.set_attribute("src", &media.url).map_err(fail)?;
    media.overlay.append_child(&preview).map_err(fail)?;
    doc.body()
        .ok_or("No document body")?
        .append_child(&media.overlay)
        .map_err(fail)?;
    let open = js_sys::Reflect::get(&media.overlay, &"showModal".into())
        .map_err(fail)?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "Modal preview unavailable")?;
    open.call0(&media.overlay).map_err(fail)?;
    Ok(media)
}

pub(super) fn buttons(out: &mut Vec<Child>, part: &Part, key: Option<ItemKey>) {
    for asset in &part.assets {
        let name = asset.clone();
        let kind = part.kind.clone();
        out.push(action(format!("Preview {}", kind), move |panel, s| {
            let selection = if let Some(k) = key {
                room_check(s, k)?;
                &panel
                    .opened
                    .as_ref()
                    .filter(|(current, _)| *current == k)
                    .ok_or("Reading changed")?
                    .1
            } else {
                &panel.draft.as_ref().ok_or("Preview changed")?.approved
            };
            let bytes = selection.assets.get(&name).ok_or("Asset unavailable")?;
            panel.media = Some(show(key, &kind, bytes)?);
            Ok(())
        }));
    }
}
pub(super) fn retire(p: &mut Panel) {
    if p.media.as_ref().is_some_and(|m| {
        !m.overlay.has_attribute("open")
            || match m.key {
                Some(k) => p.opened.as_ref().is_none_or(|(current, _)| k != *current),
                None => p.draft.is_none(),
            }
    }) {
        p.media = None
    }
}
