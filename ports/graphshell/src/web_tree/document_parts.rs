//! Product Map commands operate on the same held slots as the reader. The
//! browser cannot open a URL or execute document code to fill a missing slot.
use super::*;
#[cfg(feature = "remote")]
pub(in crate::web_tree) mod coop;
pub(super) mod sets;
use cambium::{PointerButton, PointerEvent, PointerPhase};
use turnstone::{
    document_parts::{Job, Target},
    panes::PaneId,
};
use uuid::Uuid;

pub(super) type Pick = (Uuid, Target, Vec<u8>, &'static str);
pub(super) const PANE: PaneId = PaneId(1);

pub(super) fn pointer(page: &mut TreePage, e: &PointerEvent) -> bool {
    if page.resident_mere_shown() {
        return false;
    }
    let (x, y) = e.local;
    let handled = {
        let mut state = page.shared.parts.borrow_mut();
        match e.phase {
            PointerPhase::Down if e.button == PointerButton::Primary => state.press(PANE, x, y),
            PointerPhase::Move => state.moved(PANE, x, y),
            PointerPhase::Up => state.release(PANE, x, y),
            PointerPhase::Cancel => state.cancel(PANE),
            _ => false,
        }
    };
    if handled {
        if e.phase == PointerPhase::Down {
            e.capture_pointer()
        }
        e.prop.prevent_default();
        dispatch(page)
    }
    handled
}

pub(super) fn key(page: &mut TreePage, k: &Key) -> bool {
    if page.resident_mere_shown() {
        return false;
    }
    let key = match k {
        Key::Named(NamedKey::ArrowDown) => "Down",
        Key::Named(NamedKey::ArrowUp) => "Up",
        Key::Named(NamedKey::Enter) => "Enter",
        Key::Named(NamedKey::Escape) => "Escape",
        Key::Named(NamedKey::Backspace) => "Backspace",
        Key::Named(NamedKey::Space) => " ",
        Key::Character(text) => text.as_str(),
        _ => return false,
    };
    let focus = page.shared.canvas.borrow().focused_member();
    let handled = page.shared.parts.borrow_mut().get(PANE).key(focus, key);
    if handled {
        dispatch(page)
    }
    handled
}
fn dispatch(page: &mut TreePage) {
    let jobs = page.shared.parts.borrow_mut().drain();
    for (_, job) in jobs {
        if let Err(e) = run(page, job) {
            page.shared.parts.borrow_mut().get(PANE).status = e;
        }
    }
    page.shared.dirty.set(true)
}
fn material(shared: &Shared, t: &Target) -> Result<(Uuid, Vec<u8>), String> {
    let member = shared
        .parts
        .borrow_mut()
        .get(PANE)
        .source(t)
        .ok_or("No such document")?;
    reading::require_private_source(shared, member)?;
    let doc = reading::held_parts(shared, member)?;
    if !doc.contains(t) {
        return Err("Source changed · refresh the reading".into());
    }
    let body = turnstone::document_parts::selected_text(&doc, t)?;
    Ok((member, body.into_bytes()))
}
fn capture(
    shared: &Shared,
    mut target: Target,
    crop: Option<Option<[u32; 4]>>,
) -> Result<Pick, String> {
    use turnstone::document_parts::{Selector, media};
    let member = shared
        .parts
        .borrow_mut()
        .get(PANE)
        .source(&target)
        .ok_or("No source")?;
    reading::require_private_source(shared, member)?;
    let doc = reading::held_parts(shared, member)?;
    if !doc.contains(&target) {
        return Err("Edition or selection changed".into());
    }
    let limit = reading::clip_limits()?.max_bytes;
    if doc
        .parts
        .iter()
        .any(|p| p.kind == "raster" && p.id == target.part)
    {
        let (pixels, region) =
            media::raster(&reading::held_bytes(shared, member)?, crop.flatten(), limit)?;
        target.selectors = vec![region];
        if !doc.contains(&target) {
            return Err("Image region changed".into());
        }
        return Ok((member, target, pixels, "image/png"));
    }
    if crop.is_some() {
        return Err("Select an observed bitmap for cropping".into());
    }
    if let [Selector::Time { track, .. }] = target.selectors.as_slice() {
        let id = track
            .strip_prefix("track:")
            .and_then(|n| n.parse().ok())
            .ok_or("Select an audio track")?;
        let data = reading::held_bytes(shared, member)?;
        let ext = target
            .edition
            .resource
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .rsplit('.')
            .next()
            .unwrap_or_default();
        let bytes = if data.starts_with(b"RIFF") {
            media::wav(&target, &data, limit)?
        } else {
            media::audio(&target, data, ext, id, limit)?
        };
        return Ok((member, target, bytes, "audio/wav"));
    }
    let (_, bytes) = material(shared, &target)?;
    Ok((member, target, bytes, "text/plain;charset=utf-8"))
}

fn run(page: &mut TreePage, job: Job) -> Result<(), String> {
    let shared = &page.shared;
    match job {
        Job::Expand(member, false) => {
            if sets::choose(page, member, false)? {
                return Ok(());
            }
            let doc = reading::held_parts(shared, member)?;
            let records = turnstone::document_parts::associations::list(
                shared.canvas.borrow().graph(),
                member,
            )?;
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            view.install(member, doc)?;
            if let Some(product) = page.product.as_ref() {
                product.restore_parts(member, view)?;
            }
            view.crossing.insert(
                member,
                records
                    .iter()
                    .filter_map(|a| Some((a.subject.clone(), a.object.clone()?)))
                    .collect(),
            );
        },
        Job::Read(id, _) => {
            super::location::read_document(page, id);
        },
        Job::OpenLink(target) => {
            let member = shared
                .parts
                .borrow_mut()
                .get(PANE)
                .source(&target)
                .ok_or("No such source")?;
            let doc = reading::held_parts(shared, member)?;
            if !doc.contains(&target) {
                return Err("Source changed · refresh the reading".into());
            }
            let address = turnstone::document_parts::link_address(&doc, &target)?;
            page.product
                .as_mut()
                .ok_or("No collection")?
                .open_part_in_browser(address);
        },
        Job::Return(id) => sets::source(page, id)?,
        Job::Members(id, _) => {
            if !sets::choose(page, id, true)? {
                return Err("Select a retained clip".into());
            }
        },
        Job::Group(mut ids) => {
            ids.extend(shared.canvas.borrow().selected_members());
            let n = page
                .product
                .as_mut()
                .ok_or("No collection")?
                .group_clips(ids)?;
            shared.parts.borrow_mut().get(PANE).status =
                format!("Saving a set of {n} existing members");
        },
        Job::Copy(targets) => {
            let mut items = vec![];
            for t in targets {
                let (_, bytes) = material(shared, &t)?;
                items.push(String::from_utf8(bytes).map_err(|_| "No text available")?);
            }
            let text = items.join("\n");
            let nav = crate::window()?.navigator();
            let _ = nav.clipboard().write_text(&text);
        },
        Job::Crop(target, rect) => {
            let item = capture(shared, target, Some(rect))?;
            page.product
                .as_mut()
                .ok_or("No local graph")?
                .keep_parts(vec![item])?;
            shared.parts.borrow_mut().get(PANE).status = "Saving original pixels privately".into();
        },
        Job::Clip(targets, credit) => {
            let mut items = vec![];
            for t in targets {
                items.push(capture(shared, t, None)?);
            }
            #[cfg(feature = "remote")]
            let contribution = credit
                .as_ref()
                .map(|c| coop::selection(&items, c))
                .transpose()?;
            let _saved = page
                .product
                .as_mut()
                .ok_or("No local graph")?
                .keep_parts(items)?;
            #[cfg(feature = "remote")]
            if let Some(draft) = contribution {
                shared.contributions.borrow_mut().stage(draft, _saved);
                page.sections.remote.expanded = true;
            }
            shared.parts.borrow_mut().get(PANE).status = if credit.is_some() {
                "Saving privately · review a contribution in Co-op"
            } else {
                "Saving selection in this graph"
            }
            .into();
        },
        Job::Tag(..) | Job::Note(..) | Job::Link(..) | Job::Undo(_) => {
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            let check = |t: &Target| -> Result<Uuid, String> {
                let id = view.source(t).ok_or("Expand the source first")?;
                if !reading::held_parts(shared, id)?.contains(t) {
                    return Err("Document changed".into());
                }
                Ok(id)
            };
            let id = match &job {
                Job::Tag(t, _) | Job::Note(t, _) => check(t)?,
                Job::Link(t, d) => {
                    check(d)?;
                    check(t)?
                },
                Job::Undo(id) => *id,
                _ => unreachable!(),
            };
            page.product
                .as_mut()
                .ok_or("Open the local graph")?
                .record_parts(id, view, job)?;
        },
        Job::Browse(id) => {
            let records =
                turnstone::document_parts::associations::list(shared.canvas.borrow().graph(), id)?;
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            let mut links = Vec::new();
            for a in records {
                if let Some(b) = a.origin {
                    links.push((b, format!("{} {}", a.kind, a.value)))
                }
                if let Some(b) = a.destination {
                    links.push((b, "→ linked target".to_string()))
                }
            }
            if links.is_empty() {
                return Err("No references here".into());
            }
            let i = view
                .references
                .get(&id)
                .map_or(0, |(i, _)| (i + 1) % links.len());
            let (bound, label) = &links[i];
            view.status = format!(
                "{}/{} · Reference only · {} · {} / {} · Visit",
                i + 1,
                links.len(),
                label,
                bound.exact.edition.resource,
                bound.exact.part
            );
            view.references.insert(id, (i, bound.clone()));
        },
        Job::Visit(id) => {
            use chirograph::document::{Index, Resolution};
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            let (_, bound) = view.references.get(&id).ok_or("Browse a reference first")?;
            let source = shared
                .canvas
                .borrow()
                .graph()
                .get_node_by_url(&bound.exact.edition.resource)
                .map(|(_, n)| n.id)
                .ok_or("Reference only · source unavailable")?;
            let doc = reading::held_parts(shared, source)?;
            let index = Index::new(&doc).map_err(|e| format!("{e:?}"))?;
            let target = match bound.resolve(Ok(Some(&index))) {
                Resolution::Exact(t) => t,
                Resolution::Candidate(_) | Resolution::Ambiguous => {
                    return Err("Review the changed source before choosing this target".into());
                },
                _ => return Err("Reference only · original edition unavailable".into()),
            };
            view.install(source, doc)?;
            view.reveal(source, &target)?;
        },
        Job::Remember(id) => {
            if let Some(product) = page.product.as_mut() {
                product.remember_parts(id, shared.parts.borrow_mut().get(PANE))?;
            }
        },
        _ => return Err("This reader has not offered that action in this view".into()),
    }
    Ok(())
}
