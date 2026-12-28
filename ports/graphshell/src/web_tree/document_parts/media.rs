//! Only the matching producer's visible document bounds are sampled. Hold
//! neither an app screenshot nor a re-render of a different source edition.
use super::*;
use cambium_genet_web_host::{PendingFrame, capture_into};
use kernel::graph::SurfaceNodeLifetime;
use turnstone::document_parts::{
    Reading,
    media::{Crop, Frame as Observation, crop_image, crop_viewport},
};

type Context<'a> = AppCtx<'a, TreePage, Logic, Child>;
type Answer = Rc<RefCell<Option<Result<PendingFrame, String>>>>;
type View = (u64, u64, u64, Option<[f64; 2]>);
type Rect = (f32, f32, f32, f32);
pub(super) struct Pending {
    owner: (Uuid, String),
    member: Uuid,
    lifetime: SurfaceNodeLifetime,
    started: f64,
    crop: Crop,
    request: Option<(View, Rect, Answer)>,
}

pub(super) fn save(
    page: &mut TreePage,
    items: Vec<Pick>,
    credit: Option<String>,
    links: &[(usize, usize)],
) -> Result<(), String> {
    #[cfg(feature = "remote")]
    let contribution = credit
        .as_ref()
        .map(|c| coop::selection(&items, c, links))
        .transpose()?;
    #[cfg(not(feature = "remote"))]
    {
        let _ = links;
        if credit.is_some() {
            return Err("Document Co-op unavailable in this build".into());
        }
    }
    let product = page.product.as_mut().ok_or("No local graph")?;
    let scope = product.retained_scope().ok_or("Wait for storage")?;
    #[cfg(feature = "remote")]
    let index = contribution.as_ref().map(|draft|
        turnstone::document_parts::associations::ContributorIndex::capture(
            draft, items.iter().map(|(_, t, _, _)| t.clone()),
        )
    ).transpose()?;
    #[cfg(not(feature = "remote"))]
    let index = None;
    let saved = product.keep_parts(items, index)?;
    #[cfg(feature = "remote")]
    if let Some(draft) = contribution {
        page.shared
            .contributions
            .borrow_mut()
            .stage(draft, saved.clone());
        page.sections.remote.expanded = true;
    }
    page.shared.parts.borrow_mut().get(PANE).status = if credit.is_some() {
        "Saving privately · review a contribution in Co-op"
    } else {
        "Saving selection in this graph"
    }
    .into();
    let notice = if credit.is_some() {
        "Kept privately · review the contribution in Co-op"
    } else {
        "Selection kept privately · use Source to return"
    };
    saves::track(page, scope, notice, Some(saved));
    page.shared.dirty.set(true);
    Ok(())
}

fn finish(
    page: &mut TreePage,
    member: Uuid,
    crop: Crop,
    doc: &Reading,
    (target, pixels): (Target, Vec<u8>),
) -> Result<(), String> {
    let mut items = vec![(member, target, pixels, "image/png")];
    for (target, text) in crop.companions(doc)? {
        items.push((
            member,
            target,
            text.into_bytes(),
            "text/plain;charset=utf-8",
        ));
    }
    let links = crop.links(doc);
    save(page, items, crop.credit, &links)
}
pub(in crate::web_tree) fn held(shared: &Shared, member: Uuid, t: &Target) -> Result<Vec<u8>, String> {
    if t.edition.profile == "retained-clip/1" {
        return shared
            .reading
            .borrow()
            .clip_sets
            .media(member, t)
            .ok_or("Retained media unavailable".into());
    }
    reading::held_bytes(shared, member)
}
pub(super) fn start(page: &mut TreePage, crop: Crop) -> Result<(), String> {
    let shared = &page.shared;
    let member = shared
        .parts
        .borrow_mut()
        .get(PANE)
        .source(&crop.target)
        .ok_or("Source no longer available")?;
    reading::require_private_source(shared, member)?;
    let doc = reading::matching_parts(shared, member, &crop.target)?;
    if doc
        .parts
        .iter()
        .any(|p| p.id == crop.target.part && p.kind == "raster")
    {
        let pixels = crop_image(
            &crop,
            &doc,
            &held(shared, member, &crop.target)?,
            reading::clip_limits()?.max_bytes,
        )?;
        return finish(page, member, crop, &doc, pixels);
    }
    if shared.reading.borrow().clip_sets.viewport.is_some() {
        return Err("A capture is already pending".into());
    }
    let lifetime = shared
        .canvas
        .borrow()
        .graph()
        .surface_node_lifetime(member)
        .ok_or("Stale document")?;
    let owner = page
        .product
        .as_ref()
        .and_then(|p| p.retained_scope())
        .ok_or("Wait for storage")?;
    let show = reading::visible_capture(page, member, &doc.edition.resource)?.is_none();
    shared.reading.borrow_mut().clip_sets.viewport = Some(Pending {
        owner,
        member,
        lifetime,
        started: js_sys::Date::now(),
        crop,
        request: None,
    });
    shared.parts.borrow_mut().get(PANE).status = "Capturing the held Read viewport…".into();
    if show {
        // Destination::Document selects an existing held member. It is not
        // the external address or protocol request route.
        location::read_document(page, member);
    }
    Ok(())
}

fn bounds((x, y, w, h): Rect, scale: f32, width: u32, height: u32) -> Result<[u32; 4], String> {
    let left = (x * scale).ceil();
    let top = (y * scale).ceil();
    let right = ((x + w) * scale).floor();
    let bottom = ((y + h) * scale).floor();
    if ![left, top, right, bottom, scale]
        .iter()
        .all(|n| n.is_finite())
        || scale <= 0.
        || left < 0.
        || top < 0.
        || right > width as f32
        || bottom > height as f32
        || right <= left
        || bottom <= top
    {
        return Err("The entire Read viewport must be visible for capture".into());
    }
    Ok([
        left as u32,
        top as u32,
        (right - left) as u32,
        (bottom - top) as u32,
    ])
}

// The final browser framebuffer includes floating controls. A clipped
// producer rectangle alone cannot remove a palette crossing that rectangle.
// Reject the observation both at request and at readback in that case.
fn unobscured(ctx: &Context<'_>, (x, y, w, h): Rect) -> Result<(), String> {
    use cambium_rootstock::HostTree as _;
    use layout_dom_api::{LocalName, Namespace};
    let tree = ctx.runner.dom();
    let dom = tree.borrow();
    let mut todo = vec![ctx.runner.mount()];
    let mut seen = std::collections::HashSet::new();
    let ns = Namespace::default();
    let class = LocalName::from("class");
    let style = LocalName::from("style");
    while let Some(node) = todo.pop() {
        if !seen.insert(node) || seen.len() > 65536 {
            return Err("Could not verify reader bounds".into());
        }
        let overlay = dom.attribute(node, &ns, &class).is_some_and(|classes| {
            classes.split_ascii_whitespace().any(|name| {
                matches!(
                    name,
                    "tools-overlay"
                        | "tree-product"
                        | "tree-projection"
                        | "tree-command-menu"
                        | "workspace-panes"
                        | "workspace-related"
                        | "workspace-locations"
                        | "forme-drop-cue"
                )
            })
        }) || dom
            .attribute(node, &ns, &style)
            .is_some_and(|s| s.contains("absolute") || s.contains("fixed"));
        if overlay
            && let Some((l, t, width, height)) = ctx.visible_rect(node)
            && width > 0.
            && height > 0.
            && l < x + w
            && t < y + h
            && x < l + width
            && y < t + height
        {
            return Err("Close floating panels over Read and retry Crop".into());
        }
        todo.extend(dom.flat_children(node));
    }
    Ok(())
}

type ResultFrame = Result<Option<(Reading, (Target, Vec<u8>))>, String>;
fn sample(ctx: &mut Context<'_>, p: &mut Pending) -> ResultFrame {
    let page = ctx.runner.state();
    let shared = &page.shared;
    if shared.remote_is_shown()
        || shared
            .canvas
            .borrow()
            .graph()
            .surface_node_lifetime(p.member)
            != Some(p.lifetime)
    {
        return Err("Document changed during capture".into());
    }
    let Some(owner) = page.product.as_ref().and_then(|v| v.retained_scope()) else {
        return Ok(None);
    };
    if p.owner != owner {
        return Err("Owner changed during capture".into());
    }
    let visible = reading::visible_capture(page, p.member, &p.crop.target.edition.resource)?;
    let Some((view, rect)) = visible.and_then(|v| ctx.producer_content_rect(v.0).map(|r| (v, r)))
    else {
        if p.request.is_some() {
            return Err("Read viewport closed during capture".into());
        }
        return Ok(None);
    };
    unobscured(ctx, rect)?;
    let Some((prior, area, answer)) = &p.request else {
        if ctx.capture.is_some() || ctx.capture_stamped.is_some() {
            return Ok(None);
        }
        let answer = Rc::new(RefCell::new(None));
        *ctx.capture = Some(capture_into(answer.clone()));
        p.request = Some((view, rect, answer));
        return Ok(None);
    };
    if *prior != view || *area != rect {
        return Err("Read viewport moved · choose Crop again".into());
    }
    if !answer
        .borrow()
        .as_ref()
        .is_some_and(|r| r.is_err() || r.as_ref().is_ok_and(PendingFrame::ready))
    {
        return Ok(None);
    }
    let (stamp, pixels) = answer
        .borrow_mut()
        .take()
        .ok_or("Capture retired")??
        .take_stamped()?;
    if stamp.width != pixels.width || stamp.height != pixels.height {
        return Err("Read frame changed during capture".into());
    }
    reading::require_private_source(shared, p.member)?;
    let doc = reading::matching_parts(shared, p.member, &p.crop.target)?;
    let window = bounds(rect, stamp.layout_scale, pixels.width, pixels.height)?;
    let frame = Observation {
        origin: view.3.unwrap_or_default(),
        scale: [f64::from(stamp.layout_scale); 2],
        space: if view.3.is_some() {
            "document-css-px"
        } else {
            "reader-viewport"
        },
        stamp: format!(
            "read:{}:{}:{}:{}:{}",
            stamp.host, stamp.sequence, view.0, view.1, view.2
        ),
    };
    let cropped = crop_viewport(
        &p.crop,
        &doc,
        frame,
        &pixels.rgba,
        (pixels.width, pixels.height),
        window,
        reading::clip_limits()?.max_bytes,
    )?;
    Ok(Some((doc, cropped)))
}
pub(in crate::web_tree) fn poll(ctx: &mut Context<'_>) {
    super::video::poll(ctx);
    let shared = ctx.runner.state().shared.clone();
    let Some(mut pending) = shared.reading.borrow_mut().clip_sets.viewport.take() else {
        return;
    };
    let result = if js_sys::Date::now() - pending.started > 5000. {
        Err("Show the held document in Read and retry Crop".into())
    } else {
        sample(ctx, &mut pending)
    };
    match result {
        Ok(None) => {
            shared.reading.borrow_mut().clip_sets.viewport = Some(pending);
            ctx.wake.wake();
        },
        Ok(Some((doc, pixels))) => ctx.runner.update(|page| {
            if let Err(e) = finish(page, pending.member, pending.crop, &doc, pixels) {
                page.shared.parts.borrow_mut().get(PANE).status = e;
                page.shared.dirty.set(true);
            }
        }),
        Err(e) => {
            shared.parts.borrow_mut().get(PANE).status = e;
            shared.dirty.set(true);
        },
    }
}
