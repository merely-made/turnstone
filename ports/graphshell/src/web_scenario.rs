use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, ImageData};
use super::document;

pub(super) fn mark(
    document: &web_sys::Document,
    state: &str,
    result: Option<&str>,
) -> Result<(), String> {
    let body = document.body().ok_or("document has no body")?;
    body.set_attribute("data-scenario", state)
        .map_err(|_| "could not mark the scenario state")?;
    if let Some(result) = result {
        page_element(document, "scenario-result")?.set_text_content(Some(result));
    }
    Ok(())
}

pub(super) fn page_element(document: &web_sys::Document, id: &str) -> Result<Element, String> {
    document
        .get_element_by_id(id)
        .ok_or_else(|| format!("missing #{id}"))
}

pub(super) fn publish_capture(
    name: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), String> {
    let document = document()?;
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(|_| "could not create the capture canvas")?
        .dyn_into()
        .map_err(|_| "capture canvas is not a canvas")?;
    canvas.set_width(width);
    canvas.set_height(height);
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .ok_or("no 2d context for the capture")?
        .dyn_into()
        .map_err(|_| "capture context is not 2d")?;
    let image = ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), width, height)
        .map_err(|_| "could not build the capture image")?;
    context
        .put_image_data(&image, 0.0, 0.0)
        .map_err(|_| "could not paint the capture")?;
    let url = canvas
        .to_data_url()
        .map_err(|_| "could not encode the capture")?;
    let img = document
        .create_element("img")
        .map_err(|_| "could not create the capture image")?;
    img.set_attribute("data-capture", name)
        .and_then(|_| img.set_attribute("width", &width.to_string()))
        .and_then(|_| img.set_attribute("height", &height.to_string()))
        .and_then(|_| img.set_attribute("alt", &format!("capture {name}")))
        .and_then(|_| img.set_attribute("src", &url))
        .map_err(|_| "could not describe the capture image")?;
    page_element(&document, "scenario-captures")?
        .append_child(&img)
        .map_err(|_| "could not publish the capture")?;
    Ok(())
}
