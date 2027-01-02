//! Product Map commands operate on the same held slots as the reader. The
//! browser cannot open a URL or execute document code to fill a missing slot.
use super::*;
#[cfg(feature = "remote")]
pub(in crate::web_tree) mod coop;
pub(super) mod media;
mod saves;
mod video;
pub(super) mod sets;
mod insert;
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
        let reading_selection = state.reading_selection(PANE);
        let handled = match e.phase {
            PointerPhase::Down if e.button == PointerButton::Primary => state.press(PANE, x, y),
            PointerPhase::Move => state.moved(PANE, x, y),
            PointerPhase::Up => state.release(PANE, x, y),
            PointerPhase::Cancel => state.cancel(PANE),
            _ => false,
        };
        handled || reading_selection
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
        Key::Named(NamedKey::PageDown) => "PageDown",
        Key::Named(NamedKey::PageUp) => "PageUp",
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
pub(super) fn controls(page: &TreePage) -> Option<Child> {
    if page.resident_mere_shown() || page.shared.remote_is_shown() {
        return None;
    }
    use turnstone::document_parts::associations;
    let commands = page.shared.parts.borrow().commands(PANE);
    let owner = page.product.as_ref().and_then(|p| p.retained_scope());
    let references = owner.is_some()
        && !page.shared.parts.borrow().reading_selection(PANE)
        && associations::has_references(page.shared.canvas.borrow().graph());
    if commands.is_empty() && !references {
        return None;
    }
    let mut children: Vec<Child> = vec![Box::new(el("h3", "Document parts"))];
    let status = page.shared.parts.borrow_mut().get(PANE).status.clone();
    if !status.is_empty() {
        children.push(Box::new(
            el("p", status)
                .attr("role", "status")
                .attr("style", "font-size:13px;overflow-wrap:anywhere;word-break:break-word"),
        ));
    }
    if references {
        children.push(Box::new(cambium::button(
            "Next private reference",
            move |page: &mut TreePage, _| {
                if page.resident_mere_shown() || page.shared.remote_is_shown()
                    || page.product.as_ref().and_then(|p| p.retained_scope()) != owner
                {
                    return;
                }
                let mut views = page.shared.parts.borrow_mut();
                let view = views.get(PANE);
                let graph = page.shared.canvas.borrow();
                match associations::browse_reference(graph.graph(), view.reference_cursor) {
                    Ok((id, label)) => {
                        view.reference_cursor = Some(id);
                        view.status = label;
                    },
                    Err(reason) => view.status = reason,
                }
                page.shared.dirty.set(true);
            },
        )));
    }
    for (path, label) in commands {
        children.push(Box::new(cambium::button(
            label,
            move |page: &mut TreePage, _| {
                if page.resident_mere_shown() || page.shared.remote_is_shown() {
                    return;
                }
                if page.shared.parts.borrow_mut().perform(PANE, &path) {
                    dispatch(page);
                }
            },
        )));
    }
    Some(Box::new(
        el("section", children).attr("aria-label", "Document parts"),
    ))
}

pub(super) fn dispatch(page: &mut TreePage) {
    let jobs = {
        let canvas = page.shared.canvas.borrow();
        page.shared
            .parts
            .borrow_mut()
            .drain_current(|_| Some(canvas.graph()))
    };
    for (_, job) in jobs {
        let watch = saves::start(page, &job);
        match run(page, job) {
            Err(e) => page.shared.parts.borrow_mut().get(PANE).status = e,
            Ok(()) => {
                if let Some((scope, notice)) = watch {
                    saves::track(page, scope, notice, None);
                }
            },
        }
    }
    page.shared.dirty.set(true)
}
pub(super) fn material(shared: &Shared, t: &Target) -> Result<(Uuid, Vec<u8>), String> {
    let member = shared
        .parts
        .borrow_mut()
        .get(PANE)
        .source(t)
        .ok_or("No such document")?;
    reading::require_private_source(shared, member)?;
    let doc = reading::matching_parts(shared, member, t)?;
    let body = turnstone::document_parts::selected_text(&doc, t)?;
    Ok((member, body.into_bytes()))
}
fn capture(shared: &Shared, target: Target) -> Result<Pick, String> {
    use turnstone::document_parts::{Selector, media};
    let member = shared
        .parts
        .borrow_mut()
        .get(PANE)
        .source(&target)
        .ok_or("No source")?;
    reading::require_private_source(shared, member)?;
    let doc = reading::matching_parts(shared, member, &target)?;
    if !doc.contains(&target) {
        return Err("Edition or selection changed".into());
    }
    let limit = reading::clip_limits()?.max_bytes;
    if doc
        .parts
        .iter()
        .any(|p| p.kind == "raster" && p.id == target.part)
    {
        let crop = media::Crop::private(target, None);
        let bytes = self::media::held(shared, member, &crop.target)?;
        let (target, pixels) = media::crop_image(&crop, &doc, &bytes, limit)?;
        return Ok((member, target, pixels, "image/png"));
    }
    if let [Selector::Time { track, .. }] = target.selectors.as_slice() {
        let id = track
            .strip_prefix("track:")
            .and_then(|n| n.parse().ok())
            .ok_or("Select an audio track")?;
        let data = self::media::held(shared, member, &target)?;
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
        Job::Expand(member, observed) => {
            if !observed && sets::choose(page, member, false)? {
                return Ok(());
            }
            let doc = if observed {
                reading::observed_parts(shared, member)?
            } else {
                reading::held_parts(shared, member)?
            };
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
            view.show_associations(member, &records);
        },
        Job::Insert(target)=> insert::choose(page,target)?,
        Job::EditNote(id,target)=>insert::edit(page,id,target)?,
        Job::Read(id, target) => {
            if reading::queue_reveal(shared, id, target)? {
                super::location::read_document(page, id);
            }
        },
        Job::FromRead(id) => reading::from_read(shared, id)?,
        Job::OpenLink(target) => {
            let member = shared
                .parts
                .borrow_mut()
                .get(PANE)
                .source(&target)
                .ok_or("No such source")?;
            let doc = reading::matching_parts(shared, member, &target)?;
            let address = turnstone::document_parts::link_address(&doc, &target)?;
            page.product
                .as_mut()
                .ok_or("No collection")?
                .open_part_in_browser(address);
        },
        Job::Return(id) => if !insert::source(page,id)?{sets::source(page, id, false)?},
        Job::ClipsHere(id) => sets::source(page, id, true)?,
        Job::Members(id, _) => {
            if !sets::choose(page, id, true)? {
                return Err("Select a retained clip".into());
            }
        },
        Job::Ungroup(id) => sets::ungroup(page, id)?,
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
        Job::Crop(crop) => media::start(page, crop)?,
        Job::Clip(targets, credit) => {
            video::clip(page, targets, credit)?;
        },
        Job::Tag(..) | Job::Note(..) | Job::Link(..) | Job::Undo(_) => {
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            let check = |t: &Target| -> Result<Uuid, String> {
                let id = view.source(t).ok_or("Expand the source first")?;
                reading::matching_parts(shared, id, t)?;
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
            let links = turnstone::document_parts::associations::references_for(
                shared.canvas.borrow().graph(),
                id,
            )?;
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            if links.is_empty() {
                return Err("No references here".into());
            }
            let i = view
                .references
                .get(&id)
                .map_or(0, |(i, _, _)| (i + 1) % links.len());
            let (bound, label) = &links[i];
            view.status = format!(
                "{}/{} · Reference only · {} · {} / {} · Visit",
                i + 1,
                links.len(),
                label,
                bound.exact.edition.resource,
                bound.exact.part
            );
            view.references.insert(id, (i, bound.clone(), None));
        },
        Job::Visit(id) => {
            use chirograph::document::{Index, Resolution};
            let mut all = shared.parts.borrow_mut();
            let view = all.get(PANE);
            let (_, bound, approved) = view
                .references
                .get_mut(&id)
                .ok_or("Browse a reference first")?;
            let source = shared
                .canvas
                .borrow()
                .graph()
                .get_node_by_url(&bound.exact.edition.resource)
                .map(|(_, n)| n.id)
                .ok_or("Reference only · source unavailable")?;
            let doc = if bound.exact.edition.representation == "observed"
                && !bound.exact.edition.resource.starts_with("clip:")
            {
                reading::observed_parts(shared, source)?
            } else {
                reading::held_parts(shared, source)?
            };
            let index = Index::new(&doc)?;
            let (target, notice) = match bound.resolve(Ok(Some(&index))) {
                Resolution::Exact(t) => (t, "Resolved"),
                Resolution::Candidate(t) if approved.as_ref() == Some(&t) => {
                    (t, "Reviewed match · original unchanged")
                },
                Resolution::Candidate(t) => {
                    let label = &index.part(&t.part).ok_or("Missing candidate")?.label;
                    view.status = format!(
                        "Possible match · {label} · Visit again to inspect without changing the reference"
                    );
                    *approved = Some(t);
                    return Ok(());
                },
                Resolution::Ambiguous => {
                    return Err("Several matches · inspect the source before linking again".into());
                },
                _ => return Err("Reference only · original edition unavailable".into()),
            };
            *approved = None;
            view.install(source, doc)?;
            view.reveal(source, &target)?;
            view.status = notice.into();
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
