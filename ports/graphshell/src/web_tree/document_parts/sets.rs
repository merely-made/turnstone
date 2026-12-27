//! Materialize only the requested clip. A set and its active member refer to
//! the existing nodes; temporary views do not duplicate their private bytes.
use super::*;
use chirograph::document::{Edition, Part, Reading};
use gather::portable_clip::{LocalClip, read_local_clip, requires_export_grant};
use kernel::graph::SurfaceNodeLifetime;
use mere_document_lanes::retained_clip::{ClipRequest, request};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
pub(in crate::web_tree) struct Index {
    pub entries: Vec<Entry>,
    pub sets: Vec<Set>,
}
#[derive(Serialize, Deserialize)]
pub(in crate::web_tree) struct Entry {
    pub clip: Uuid,
    pub source: Uuid,
    pub count: usize,
}
#[derive(Serialize, Deserialize)]
pub(in crate::web_tree) struct Set {
    pub id: Uuid,
    pub members: Vec<Member>,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::web_tree) struct Member {
    pub clip: Uuid,
    pub position: usize,
}

struct Cursor {
    root: Uuid,
    group: Option<Uuid>,
    member: Member,
}

struct Loaded {
    lifetime: SurfaceNodeLifetime,
    address: String,
    doc: Reading,
    origins: Vec<Option<Target>>,
    invited: bool,
}

struct Pending {
    cursor: Cursor,
    label: String,
    lifetime: SurfaceNodeLifetime,
    address: String,
    owner: (Uuid, String),
    result: Rc<RefCell<Option<Result<LocalClip, String>>>>,
}

#[derive(Default)]
pub(in crate::web_tree) struct State {
    clips: std::collections::BTreeMap<Uuid, Loaded>,
    cursor: Option<Cursor>,
    pending: Option<Pending>,
}

impl State {
    pub(in crate::web_tree) fn held(&self, shared: &Shared, id: Uuid) -> Option<Reading> {
        let loaded = self.clips.get(&id)?;
        let canvas = shared.canvas.borrow();
        let graph = canvas.graph();
        let (_, node) = graph.get_node_by_id(id)?;
        (node.url() == loaded.address && graph.surface_node_lifetime(id) == Some(loaded.lifetime))
            .then(|| loaded.doc.clone())
    }

    pub(in crate::web_tree) fn restricted(&self, id: Uuid) -> bool {
        self.clips.get(&id).is_some_and(|doc| doc.invited)
    }
}

fn decode(
    package: LocalClip,
    address: String,
    lifetime: SurfaceNodeLifetime,
) -> Result<Loaded, String> {
    if requires_export_grant(&package.clip) {
        let doc = turnstone::document_parts::retention::reopen_deposit(&package)?.reading;
        return Ok(Loaded {
            doc,
            address,
            lifetime,
            origins: vec![],
            invited: true,
        });
    }
    let mut doc = Reading::new(Edition::new(
        "turnstone",
        &address,
        &package.clip.capture_id,
        "retained-clip/1",
    ));
    let mut origins = Vec::new();
    for (position, part) in package.clip.parts.iter().enumerate() {
        let mut item = Part::new(
            format!("member-{position}"),
            &part.media_type,
            format!("{} {}", part.role, position + 1),
        );
        if part.media_type.split(';').next() == Some("text/plain") {
            let bytes = &package
                .payloads
                .iter()
                .find(|payload| payload.id == part.manifest)
                .ok_or("Missing clip material")?
                .bytes;
            let text = std::str::from_utf8(bytes).map_err(|_| "Invalid clip text")?;
            item.label = text.chars().take(96).collect();
            item.text = Some(text.into());
            item = item.role("passage");
        } else if part.media_type.starts_with("image/") {
            item = item.role("figure");
        }
        doc.push(None, item);
        let target = package
            .clip
            .anchors
            .iter()
            .find(|a| {
                a.units == "document-target/v1" && a.evidence["member"].as_str() == Some(&part.name)
            })
            .and_then(|a| serde_json::from_value::<Target>(a.selector.clone()).ok())
            .filter(|t| {
                t.edition.resource == package.clip.source.entity
                    && package.clip.source.revision.as_ref() == Some(&t.edition.revision)
            });
        origins.push(target);
    }
    doc.validate()?;
    Ok(Loaded {
        doc,
        address,
        lifetime,
        origins,
        invited: false,
    })
}

pub(super) fn choose(page: &TreePage, id: Uuid, next: bool) -> Result<bool, String> {
    let shared = &page.shared;
    if shared.remote_is_shown() {
        return Err("Return to your own Map first".into());
    }
    let (cursor, label) = if next {
        let index = page.product.as_ref().ok_or("No collection")?.clip_sets()?;
        let reading = shared.reading.borrow();
        let previous = reading
            .clip_sets
            .cursor
            .as_ref()
            .filter(|c| c.member.clip == id);
        let root = previous.map_or(id, |c| c.root);
        let groups: Vec<_> = index
            .sets
            .iter()
            .filter(|s| s.members.iter().any(|m| m.clip == root))
            .collect();
        let count = groups.len();
        let ordered: Vec<_> = groups
            .iter()
            .enumerate()
            .flat_map(|(i, s)| {
                s.members.iter().enumerate().map(move |(j, m)| {
                    (
                        Some(s.id),
                        *m,
                        format!(
                            "Set {}/{} · member {}/{}",
                            i + 1,
                            count,
                            j + 1,
                            s.members.len()
                        ),
                    )
                })
            })
            .collect();
        if ordered.is_empty() {
            let count = reading
                .clip_sets
                .clips
                .get(&id)
                .map_or(0, |item| item.doc.parts.len());
            if count < 2 {
                return Err("This clip is not in a set".into());
            }
            let position = previous.map_or(1, |p| (p.member.position + 1) % count);
            (
                Cursor {
                    root: id,
                    group: None,
                    member: Member { clip: id, position },
                },
                format!("Clip member {}/{}", position + 1, count),
            )
        } else {
            let at = previous
                .and_then(|prev| {
                    ordered.iter().position(|(g, m, _)| {
                        (prev.group.is_none() || *g == prev.group) && *m == prev.member
                    })
                })
                .map_or(0, |n| (n + 1) % ordered.len());
            let (group, member, label) = ordered[at].clone();
            (
                Cursor {
                    root,
                    group,
                    member,
                },
                label,
            )
        }
    } else {
        (
            Cursor {
                root: id,
                group: None,
                member: Member {
                    clip: id,
                    position: 0,
                },
            },
            String::new(),
        )
    };
    let id = cursor.member.clip;
    let canvas = shared.canvas.borrow();
    let graph = canvas.graph();
    let (_, node) = graph
        .get_node_by_id(id)
        .ok_or("Set member no longer on this Map")?;
    let Some(ClipRequest::Read(clip)) = request(node.url())? else {
        return Ok(false);
    };
    let product = page.product.as_ref().ok_or("No collection")?;
    let owner = product.retained_scope().ok_or("Wait for storage")?;
    let mut store = product.retained_store().ok_or("No private clip store")?;
    let limits = reading::clip_limits()?;
    let answer = Rc::new(RefCell::new(None));
    shared.reading.borrow_mut().clip_sets.pending = Some(Pending {
        cursor,
        label,
        address: node.url().to_owned(),
        lifetime: graph
            .surface_node_lifetime(id)
            .ok_or("Stale clip membership")?,
        owner,
        result: answer.clone(),
    });
    let weak = Rc::downgrade(shared);
    wasm_bindgen_futures::spawn_local(async move {
        let result = read_local_clip(&mut store, None, clip, limits)
            .await
            .map_err(|e| e.to_string());
        *answer.borrow_mut() = Some(result);
        if let Some(shared) = weak.upgrade() {
            shared.dirty.set(true);
        }
    });
    Ok(true)
}

pub(in crate::web_tree) fn poll(page: &TreePage) {
    let shared = &page.shared;
    let Some(product) = &page.product else { return };
    let Some(owner) = product.retained_scope() else {
        return;
    };
    let pending = {
        let mut r = shared.reading.borrow_mut();
        if !r
            .clip_sets
            .pending
            .as_ref()
            .is_some_and(|p| p.result.borrow().is_some())
        {
            return;
        }
        r.clip_sets.pending.take().unwrap()
    };
    let member = pending.cursor.member;
    let id = member.clip;
    if pending.owner != owner || shared.remote_is_shown() {
        return;
    }
    {
        let canvas = shared.canvas.borrow();
        let graph = canvas.graph();
        if graph.surface_node_lifetime(id) != Some(pending.lifetime)
            || !graph
                .get_node_by_id(id)
                .is_some_and(|(_, n)| n.url() == pending.address)
        {
            return;
        }
    }
    let mut views = shared.parts.borrow_mut();
    let view = views.get(PANE);
    let apply = || -> Result<(), String> {
        let package = pending
            .result
            .borrow_mut()
            .take()
            .ok_or("No clip result")??;
        let loaded = decode(package, pending.address, pending.lifetime)?;
        let part = loaded
            .doc
            .parts
            .get(member.position)
            .ok_or("Member unavailable")?;
        let target = Target::part(&loaded.doc.edition, &part.id);
        view.install(id, loaded.doc.clone())?;
        product.restore_parts(id, view)?;
        if !pending.label.is_empty() {
            view.reveal(id, &target)?;
            view.status = pending.label;
            shared.canvas.borrow_mut().select_member(id);
        }
        let mut reading = shared.reading.borrow_mut();
        reading.clip_sets.cursor = Some(pending.cursor);
        reading.clip_sets.clips.insert(id, loaded);
        Ok(())
    };
    if let Err(e) = apply() {
        view.status = e;
    }
    shared.dirty.set(true);
}

pub(super) fn source(page: &TreePage, id: Uuid) -> Result<(), String> {
    let shared = &page.shared;
    let index = page.product.as_ref().ok_or("No collection")?.clip_sets()?;
    let Some(entry) = index.entries.iter().find(|x| x.clip == id) else {
        let candidates: Vec<_> = index
            .entries
            .iter()
            .filter(|x| x.source == id)
            .map(|x| x.clip)
            .collect();
        if candidates.is_empty() {
            return Err("No private source or clips from this document".into());
        }
        let previous = shared
            .reading
            .borrow()
            .clip_sets
            .cursor
            .as_ref()
            .map(|c| c.member.clip);
        let i = previous
            .and_then(|p| candidates.iter().position(|x| *x == p))
            .map_or(0, |n| (n + 1) % candidates.len());
        choose(page, candidates[i], false)?;
        shared.canvas.borrow_mut().select_member(candidates[i]);
        return Ok(());
    };
    let target = {
        let reading = shared.reading.borrow();
        let item = reading
            .clip_sets
            .clips
            .get(&id)
            .ok_or("Expand the private clip first")?;
        let mut views = shared.parts.borrow_mut();
        let selection = views
            .get(PANE)
            .maps
            .get(&id)
            .and_then(|map| map.selected.last());
        let position = selection
            .and_then(|target| {
                item.doc
                    .parts
                    .iter()
                    .position(|part| part.id == target.part)
            })
            .or_else(|| {
                reading
                    .clip_sets
                    .cursor
                    .as_ref()
                    .filter(|c| c.member.clip == id)
                    .map(|c| c.member.position)
            })
            .unwrap_or(0);
        item.origins
            .get(position)
            .cloned()
            .flatten()
            .ok_or("No original selector here")?
    };
    let doc = reading::held_parts(shared, entry.source)?;
    if !doc.contains(&target) {
        return Err("Original edition unavailable · kept clip unchanged".into());
    }
    let mut views = shared.parts.borrow_mut();
    let view = views.get(PANE);
    view.install(entry.source, doc)?;
    view.reveal(entry.source, &target)?;
    shared.canvas.borrow_mut().select_member(entry.source);
    view.status = "Original edition · fixed selection".into();
    Ok(())
}
