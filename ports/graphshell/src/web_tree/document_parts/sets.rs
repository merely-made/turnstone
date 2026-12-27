//! Materialize only the requested clip. A set and its active member refer to
//! the existing nodes; temporary views do not duplicate their private bytes.
use super::*;
use chirograph::document::Reading;
use gather::portable_clip::{LocalClip, read_local_clip};
use kernel::graph::SurfaceNodeLifetime;
use mere_document_lanes::retained_clip::{ClipRequest, request};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
pub(in crate::web_tree) struct Index {
    pub entries: Vec<Entry>,
    pub sets: Vec<Set>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<Attachment>,
}
#[derive(Serialize, Deserialize)]
pub(in crate::web_tree) struct Entry {
    pub clip: Uuid,
    pub source: Uuid,
    pub count: usize,
    #[serde(default)]
    pub resource: Option<[u8; 32]>,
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

pub(in crate::web_tree) fn resource_key(value: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(value.as_bytes()).into()
}

#[derive(Clone, Serialize, Deserialize)]
pub(in crate::web_tree) struct Attachment {
    pub request: Uuid,
    pub source: Uuid,
    pub resource: [u8; 32],
    pub owner: [u8; 32],
    pub clip: String,
    pub positions: Vec<usize>,
    pub expected: usize,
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
    media: std::collections::BTreeMap<String, Vec<u8>>,
}

struct Pending {
    cursor: Cursor,
    label: String,
    lifetime: SurfaceNodeLifetime,
    address: String,
    reveal: Option<Target>,
    owner: (Uuid, String),
    result: Rc<RefCell<Option<Result<LocalClip, String>>>>,
}

#[derive(Default)]
pub(in crate::web_tree) struct State {
    pub(super) save: Option<super::saves::Receipt>,
    pub(super) viewport: Option<super::media::Pending>,
    pub(super) video: Option<super::video::Pending>,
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

    pub(super) fn media(&self, id: Uuid, target: &Target) -> Option<Vec<u8>> {
        let clip = self.clips.get(&id)?;
        if clip.invited || !clip.doc.contains(target) {
            return None;
        }
        clip.media.get(&target.part).cloned()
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
    let data = turnstone::document_parts::retention::retained_reading(&package, &address)?;
    Ok(Loaded {
        lifetime,
        address,
        doc: data.doc,
        origins: data.origins,
        invited: data.invited,
        media: data.media,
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
        reveal: None,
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
    saves::poll(page, &owner);
    let pending = {
        let mut r = shared.reading.borrow_mut();
        if !r.clip_sets.clips.is_empty() {
            let views = shared.parts.borrow();
            r.clip_sets
                .clips
                .retain(|&node, held| views.retains_clip(node, &held.doc));
        }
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
        if let Some(original) = pending.reveal {
            if !loaded.doc.contains(&original) {
                return Err("Original retained clip changed".into());
            }
            view.reveal(id, &original)?;
            view.status = "Original retained member · fixed selection".into();
            shared.canvas.borrow_mut().select_member(id);
        } else if !pending.label.is_empty() {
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

pub(super) fn ungroup(page: &mut TreePage, id: Uuid) -> Result<(), String> {
    let group = page
        .shared
        .reading
        .borrow()
        .clip_sets
        .cursor
        .as_ref()
        .filter(|c| c.member.clip == id)
        .and_then(|c| c.group)
        .ok_or("Use Members to choose the set to ungroup")?;
    page.product
        .as_mut()
        .ok_or("No collection")?
        .ungroup_clips(group, id)?;
    page.shared.reading.borrow_mut().clip_sets.cursor = None;
    page.shared.parts.borrow_mut().get(PANE).status =
        "Removing set · retained clips and other sets unchanged".into();
    Ok(())
}
pub(super) fn source(page: &mut TreePage, id: Uuid, descendants: bool) -> Result<(), String> {
    if page
        .product
        .as_mut()
        .ok_or("No collection")?
        .retry_parts(id)?
    {
        page.shared.parts.borrow_mut().get(PANE).status =
            "Retrying attachment · existing capture".into();
        return Ok(());
    }
    let shared = &page.shared;
    let resource = {
        let canvas = shared.canvas.borrow();
        let (_, node) = canvas.graph().get_node_by_id(id).ok_or("Document closed")?;
        resource_key(node.url())
    };
    let index = page.product.as_ref().ok_or("No collection")?.clip_sets()?;
    let Some(entry) = index.entries.iter().find(|x| !descendants && x.clip == id) else {
        let candidates: Vec<_> = index
            .entries
            .iter()
            .filter(|x| x.resource.map_or(x.source == id, |key| resource == key))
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
        shared.parts.borrow_mut().get(PANE).status =
            format!("Clip {}/{} from here", i + 1, candidates.len());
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
    let target = turnstone::document_parts::media::return_target(target);
    reveal_original(page, Some(entry.source), target)
}

pub(super) fn reveal_original(page: &TreePage, member: Option<Uuid>, target: Target) -> Result<(), String> {
    let shared = &page.shared;
    let source = {
        let canvas = shared.canvas.borrow();
        let graph = canvas.graph();
        member.and_then(|source| graph.get_node_by_id(source))
            .filter(|(_, n)| n.url() == target.edition.resource)
            .or_else(|| graph.get_node_by_url(&target.edition.resource))
            .map(|(_, n)| n.id)
            .ok_or("Original source unavailable · retained clip unchanged")?
    };
    if matches!(
        request(&target.edition.resource)?,
        Some(ClipRequest::Read(_))
    ) {
        choose(page, source, false)?;
        shared
            .reading
            .borrow_mut()
            .clip_sets
            .pending
            .as_mut()
            .ok_or("Reader unavailable")?
            .reveal = Some(target);
        return Ok(());
    }
    let doc = reading::matching_parts(shared, source, &target)?;
    if !doc.contains(&target) {
        return Err("Original edition unavailable · kept clip unchanged".into());
    }
    let mut views = shared.parts.borrow_mut();
    let view = views.get(PANE);
    view.install(source, doc)?;
    view.reveal(source, &target)?;
    shared.canvas.borrow_mut().select_member(source);
    view.status = "Original edition · fixed selection".into();
    Ok(())
}
