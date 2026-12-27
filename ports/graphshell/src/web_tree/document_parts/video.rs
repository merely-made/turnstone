//! Keep an ordered mixed pull private until all video decoders finish and
//! the original source, session and presenting owner are still current.
use super::*;
use kernel::graph::SurfaceNodeLifetime;
use turnstone::document_parts::Selector;
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

#[wasm_bindgen(module = "/video_cut.js")]
extern "C" {
    #[wasm_bindgen(catch,js_name = cutVideo)]
    async fn cut(
        bytes: js_sys::Uint8Array,
        id: u32,
        from: f64,
        end: f64,
        rate: f64,
        limit: f64,
        subclip: bool,
    ) -> Result<JsValue, JsValue>;
}

type Answer = Rc<RefCell<Option<Result<Vec<Pick>, String>>>>;
pub(super) struct Pending {
    owner: (Uuid, String),
    sources: Vec<SurfaceNodeLifetime>,
    ready: Answer,
    credit: Option<String>,
}
struct Video {
    position: usize,
    member: Uuid,
    target: Target,
    bytes: Vec<u8>,
}
impl Video {
    async fn run(self, limit: u64) -> Result<Pick, String> {
        let [
            Selector::Time {
                track,
                start,
                end,
                rate,
            },
        ] = self.target.selectors.as_slice()
        else {
            return Err("Choose one interval on a video track".into());
        };
        if *end > (1u64 << 53) - 1 || *rate > (1u64 << 53) - 1 {
            return Err("Video time base exceeds browser precision".into());
        }
        let id = track
            .strip_prefix("track:")
            .and_then(|s| s.parse().ok())
            .ok_or("Unknown video track")?;
        let result = cut(
            js_sys::Uint8Array::from(self.bytes.as_slice()),
            id,
            *start as f64,
            *end as f64,
            *rate as f64,
            limit as f64,
            self.target.edition.profile == "retained-clip/1",
        )
        .await
        .map_err(|error| {
            js_sys::Reflect::get(&error, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
                .unwrap_or_else(|| "WebCodecs unavailable for this track".to_string())
        })?;
        let bytes = js_sys::Uint8Array::new(&result).to_vec();
        if bytes.len() as u64 > limit || !bytes.starts_with(b"\x1a\x45\xdf\xa3") {
            return Err("Invalid video result".into());
        }
        Ok((self.member, self.target, bytes, "video/webm"))
    }
}

pub(super) fn clip(
    page: &mut TreePage,
    targets: Vec<Target>,
    credit: Option<String>,
) -> Result<(), String> {
    let shared = &page.shared;
    let mut items = vec![];
    let mut videos = vec![];
    let mut sources = vec![];
    for (position, t) in targets.into_iter().enumerate() {
        let member = shared
            .parts
            .borrow_mut()
            .get(PANE)
            .source(&t)
            .ok_or("Missing source")?;
        sources.push(
            shared
                .canvas
                .borrow()
                .graph()
                .surface_node_lifetime(member)
                .ok_or("Source changed")?,
        );
        let video = matches!(t.selectors.as_slice(), [Selector::Time { .. }])
            && shared
                .parts
                .borrow_mut()
                .get(PANE)
                .maps
                .get(&member)
                .and_then(|m| m.part(&t))
                .is_some_and(|p| p.actions.contains("video"));
        if video {
            reading::require_private_source(shared, member)?;
            reading::matching_parts(shared, member, &t)?;
            let bytes = media::held(shared, member, &t)?;
            videos.push(Video {
                position,
                member,
                target: t,
                bytes,
            });
        } else {
            items.push(capture(shared, t).map_err(|e| format!("Selection {}: {e}", position + 1))?);
        }
    }
    if videos.is_empty() {
        return media::save(page, items, credit, &[]);
    }
    if shared.reading.borrow().clip_sets.video.is_some() {
        return Err("A video selection is still being prepared".into());
    }
    let owner = page
        .product
        .as_ref()
        .and_then(|p| p.retained_scope())
        .ok_or("Wait for storage")?;
    let limit = reading::clip_limits()?.max_bytes;
    let ready = Rc::new(RefCell::new(None));
    shared.reading.borrow_mut().clip_sets.video = Some(Pending {
        owner,
        sources,
        ready: ready.clone(),
        credit,
    });
    shared.parts.borrow_mut().get(PANE).status =
        "Cutting selected video · other tracks excluded".into();
    wasm_bindgen_futures::spawn_local(async move {
        for video in videos {
            let i = video.position;
            match video.run(limit).await {
                Ok(pick) => items.insert(i, pick),
                Err(e) => {
                    *ready.borrow_mut() = Some(Err(format!("Selection {}: {e}", i + 1)));
                    return;
                },
            }
        }
        *ready.borrow_mut() = Some(Ok(items));
    });
    Ok(())
}

pub(super) fn poll(ctx: &mut AppCtx<'_, TreePage, Logic, Child>) {
    let shared = ctx.runner.state().shared.clone();
    let Some(p) = shared.reading.borrow_mut().clip_sets.video.take() else {
        return;
    };
    let answer = p.ready.borrow_mut().take();
    let Some(result) = answer else {
        shared.reading.borrow_mut().clip_sets.video = Some(p);
        ctx.wake.wake();
        return;
    };
    ctx.runner.update(move |page| {
        let result = result.and_then(|items| {
            if page.product.as_ref().and_then(|x| x.retained_scope()) != Some(p.owner)
                || shared.remote_is_shown()
                || items.len() != p.sources.len()
            {
                return Err("Video cut retired · owner or Map changed".into());
            }
            for ((member, t, _, _), lifetime) in items.iter().zip(p.sources) {
                if shared
                    .canvas
                    .borrow()
                    .graph()
                    .surface_node_lifetime(*member)
                    != Some(lifetime)
                {
                    return Err("Video cut retired · document changed".into());
                }
                reading::require_private_source(&shared, *member)?;
                let original = turnstone::document_parts::media::return_target(t.clone());
                reading::matching_parts(&shared, *member, &original)?;
            }
            media::save(page, items, p.credit, &[])
        });
        if let Err(e) = result {
            shared.parts.borrow_mut().get(PANE).status = e;
            shared.dirty.set(true);
        }
    });
}
