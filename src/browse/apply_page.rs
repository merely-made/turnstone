use super::*;

pub fn apply_page(
    canvas: &mut Canvas,
    node: Uuid,
    url: String,
    result: Result<FetchedPage, String>,
) -> Vec<Effect> {
    if !still_current(canvas, node, &url) {
        tracing::info!(%node, %url, "page result for a superseded node; dropped");
        return Vec::new();
    }
    let mut effects = Vec::new();
    match result {
        Ok(fetched) => {
            let media = fetched
                .content_type
                .as_deref()
                .and_then(|ct| ct.split(';').next())
                .map(|m| m.trim().to_ascii_lowercase());
            tracing::info!(%url, content_type = ?media, bytes = fetched.body.len(), "page fetched");
            canvas.set_node_mime_hint_for(node, media.clone());
            if let Some(title) = clip_title(&url, &fetched.body) {
                canvas.set_node_title_for(node, title);
            }
            if media.as_deref() == Some("text/html") {
                let doc = genet_static_dom::StaticDocument::parse(&fetched.body);
                if let Some(title) = gather::extract(&doc).title {
                    if canvas.set_node_title_for(node, title.clone()) {
                        tracing::info!(%url, %title, "node title enriched from the page");
                    }
                }
                if let Some(icon_url) = favicon_url_for(&url, &doc) {
                    effects.push(Effect::FetchFavicon {
                        node,
                        owner_url: url.clone(),
                        url: icon_url,
                    });
                }
            }
        },
        Err(err) => {
            tracing::warn!(%url, %err, "page fetch failed");
        },
    }
    effects.push(Effect::SaveSession);
    effects.push(Effect::Redraw);
    effects
}
