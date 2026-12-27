//! Pulls partitioned by source edition, admitted through the sealed clip
//! owner. No view IDs or coordinates are used as persistent document keys.
use super::{
    CaptureContext, ClipLimits, ClipSourceV1, NativeClip, ProvenanceRecord, Timestamp,
    TrustEnvelope,
    owner_worker::{Pending, Worker},
};
use crate::research_storage::StorageLimits;
use chirograph::document::{Edition, Selector, Target};
use eidetic::{
    Hash, ManifestId,
    clip_profile::{ClipAnchorV1, PortableClipV1},
};
use gather::portable_clip::PartInput;
use std::{collections::BTreeMap, path::PathBuf, sync::atomic::Ordering};
use uuid::Uuid;
mod index;
mod journal;
mod media;
mod video;
pub use index::{Entry, Index, Member, Set};
pub(crate) use index::{GuestClip, GuestScope};
mod disclosure;
pub use disclosure::disclose;
mod deposit;
pub use deposit::reopen_deposit;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    Element,
    Highlight,
    Crop,
}

#[derive(Clone, Debug)]
pub struct Capture {
    pub target: Target,
    pub kind: CaptureKind,
    pub content: Vec<u8>,
    pub media_type: String,
}
impl Capture {
    /// Intersect only geometry in the coordinate system of this observation.
    /// Each private link names the overlapping fragment, not its text or any
    /// other use of the part. The public capture remains just the bitmap.
    pub fn crop_reading(
        target: Target,
        pixels: gather::clip::CapturedPixels,
        reading: &chirograph::document::Reading,
        space: &str,
    ) -> Result<Self, String> {
        if target.edition != reading.edition || space.is_empty() {
            return Err("Crop geometry belongs to a different observation".into());
        }
        let mut overlaps = vec![];
        for part in &reading.parts {
            let mut bounds = vec![];
            for selector in &part.selectors {
                let Selector::Region {
                    space: units,
                    x,
                    y,
                    width,
                    height,
                } = selector
                else {
                    continue;
                };
                if units != space || !selector.valid() {
                    continue;
                }
                if pixels.intersects(&gather::clip::ClipRect {
                    x: *x as f32,
                    y: *y as f32,
                    width: *width as f32,
                    height: *height as f32,
                }) {
                    bounds.push(selector.clone());
                }
            }
            if !bounds.is_empty() {
                let mut link = Target::part(&reading.edition, &part.id);
                link.selectors = bounds;
                if link.part == target.part {
                    link.inclusion = target.inclusion.clone();
                }
                overlaps.push(link);
            }
        }
        Self::crop(target, pixels, overlaps)
    }

    /// Preserve the original crop transform and known partial intersections
    /// locally, separately from the image supplied for disclosure.
    pub fn crop(
        mut target: Target,
        pixels: gather::clip::CapturedPixels,
        overlaps: Vec<Target>,
    ) -> Result<Self, String> {
        if overlaps.iter().any(|t| t.edition != target.edition) {
            return Err("Crop correspondence changed edition".into());
        }
        let (x, y, w, h) = pixels.bounds;
        target.selectors.push(Selector::Region {
            space: "observed-pixels".into(),
            x: x.into(),
            y: y.into(),
            width: w.into(),
            height: h.into(),
        });
        target.selectors.push(Selector::Native {
            scheme: "turnstone.crop/v1".into(),
            value: serde_json::to_string(&(pixels.image_size, pixels.surface_size, overlaps))
                .map_err(|e| e.to_string())?,
        });
        Ok(Self {
            target,
            kind: CaptureKind::Crop,
            content: pixels.png_bytes,
            media_type: "image/png".into(),
        })
    }

    /// One capture for each continuous passage. Never join disjoint ranges
    /// to make a quotation that did not occur in the source.
    pub fn highlight(mut target: Target, source: &str) -> Result<Vec<Self>, String> {
        let selectors = std::mem::take(&mut target.selectors);
        if selectors.is_empty() {
            return Err("Highlight has no range".into());
        }
        selectors
            .into_iter()
            .map(|mut selector| {
                let text = selector
                    .excerpt(source)
                    .ok_or("Invalid highlight range or changed text")?;
                if let Selector::Text { quote, .. } = &mut selector {
                    *quote = text.to_string();
                }
                let mut selected = target.clone();
                selected.selectors.push(selector);
                Ok(Self {
                    target: selected,
                    kind: CaptureKind::Highlight,
                    content: text.as_bytes().to_vec(),
                    media_type: "text/plain;charset=utf-8".into(),
                })
            })
            .collect()
    }

    fn part(&self, name: String, policy: ClipLimits) -> Result<PartInput, String> {
        let edition = &self.target.edition;
        if [
            &edition.owner,
            &edition.resource,
            &edition.revision,
            &edition.profile,
            &edition.representation,
            &self.target.part,
        ]
        .iter()
        .any(|s| s.trim().is_empty())
            || self.target.inclusion.iter().any(String::is_empty)
            || self.target.selectors.iter().any(|s| !s.valid())
            || self.content.is_empty()
            || self.content.len() as u64 > policy.max_bytes
        {
            return Err("Missing or invalid captured selection".into());
        }
        let mut media_type = self.media_type.clone();
        let media = self
            .media_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let (role, bytes) = match self.kind {
            CaptureKind::Element if media::is_timed(&self.media_type) => {
                ("segment", self.segment_bytes()?)
            },
            CaptureKind::Element if media.starts_with("image/") => {
                media_type = "image/png".into();
                ("element", self.still_image(&media, policy)?)
            },
            CaptureKind::Element => ("element", self.content.clone()),
            CaptureKind::Highlight => {
                let [
                    Selector::Text {
                        quote,
                        start,
                        end,
                        unit,
                        ..
                    },
                ] = self.target.selectors.as_slice()
                else {
                    return Err("Capture each disjoint range separately".into());
                };
                let n = match unit.as_str() {
                    "utf8" => quote.len(),
                    "utf16" => quote.encode_utf16().count(),
                    "scalar" => quote.chars().count(),
                    _ => return Err("Unsupported highlight unit".into()),
                };
                if self.media_type.split(';').next() != Some("text/plain")
                    || quote.as_bytes() != self.content
                    || end - start != n as u64
                {
                    return Err("Highlight content does not match its selector".into());
                }
                ("highlight", self.content.clone())
            },
            CaptureKind::Crop => {
                if self.media_type != "image/png"
                    || !self
                        .target
                        .selectors
                        .iter()
                        .any(|s| matches!(s, Selector::Region { .. }))
                {
                    return Err("Crop requires observed pixels and return bounds".into());
                }
                ("crop", self.still_image(&media, policy)?)
            },
        };
        Ok(PartInput {
            name,
            role: role.into(),
            media_type,
            bytes,
            dependencies: vec![],
        })
    }

    // Still-image elements and crops contain the pixels, never an original
    // container with a thumbnail, EXIF, text chunks or trailing source bytes.
    fn still_image(&self, media: &str, policy: ClipLimits) -> Result<Vec<u8>, String> {
        let format = image::ImageFormat::from_mime_type(media).ok_or("Unknown raster format")?;
        let mut decoder =
            image::ImageReader::with_format(std::io::Cursor::new(&self.content), format);
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(policy.max_bytes);
        decoder.limits(limits);
        let pixels = decoder.decode().map_err(|e| e.to_string())?;
        let mut out = std::io::Cursor::new(Vec::new());
        pixels
            .write_to(&mut out, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retained {
    pub id: ManifestId,
    /// Original selection index and stable member key in this edition's clip.
    pub members: Vec<(usize, String)>,
}

struct Group {
    edition: Edition,
    captures: Vec<(usize, Capture)>,
}

pub struct Pull {
    request: Uuid,
    graph: String,
    targets: Vec<Target>,
    groups: Vec<Group>,
    bytes: usize,
}
impl Pull {
    pub fn for_graph(mut self, graph: impl Into<String>) -> Self {
        self.graph = graph.into();
        self
    }

    pub fn new(request: Uuid, captures: Vec<Capture>) -> Result<Self, String> {
        if captures.is_empty() || request.is_nil() {
            return Err("Missing capture request or selection".into());
        }
        let mut positions = BTreeMap::new();
        let targets = captures.iter().map(|c| c.target.clone()).collect();
        let mut groups = Vec::<Group>::new();
        let mut bytes = 0usize;
        for (index, capture) in captures.into_iter().enumerate() {
            let target_bytes = serde_json::to_vec(&capture.target)
                .map_err(|e| e.to_string())?
                .len();
            bytes = bytes
                .checked_add(capture.content.len())
                .and_then(|n| n.checked_add(target_bytes))
                .and_then(|n| n.checked_add(capture.media_type.len()))
                .ok_or("Capture queue overflow")?;
            let edition = &capture.target.edition;
            let position = *positions.entry(edition.clone()).or_insert_with(|| {
                groups.push(Group {
                    edition: edition.clone(),
                    captures: vec![],
                });
                groups.len() - 1
            });
            groups[position].captures.push((index, capture));
        }
        Ok(Self {
            request,
            graph: String::new(),
            targets,
            groups,
            bytes,
        })
    }
}

struct Material {
    clip: PortableClipV1,
    parts: Vec<PartInput>,
    members: Vec<(usize, String)>,
    context: CaptureContext,
}

impl Group {
    fn material(&self, request: Uuid, policy: ClipLimits) -> Result<Material, String> {
        if self.captures.len() > policy.max_parts {
            return Err("Clip exceeds the member limit".into());
        }
        let edition = &self.edition;
        let key = Hash::of(&serde_json::to_vec(edition).map_err(|e| e.to_string())?).to_hex();
        let context = CaptureContext {
            source: ClipSourceV1 {
                owner: Some(edition.owner.clone()),
                entity: edition.resource.clone(),
                revision: Some(edition.revision.clone()),
            },
            capture_id: format!("{request}:{key}"),
            provenance: ProvenanceRecord::self_imported("document selection"),
            trust: TrustEnvelope::self_asserted(),
            captured_at: Timestamp(crate::denizen::now_ms()),
        };
        let mut parts = vec![];
        let mut members = vec![];
        let mut anchors = vec![];
        let mut bytes = 0u64;
        for (local, (index, capture)) in self.captures.iter().enumerate() {
            let name = format!("member-{local}");
            let part = capture
                .part(name.clone(), policy)
                .map_err(|e| format!("Selection {}: {e}", index + 1))?;
            bytes = bytes
                .checked_add(part.bytes.len() as u64)
                .filter(|n| *n <= policy.max_bytes)
                .ok_or("Clip selections exceed the byte limit")?;
            if part.role == "segment" {
                let (duration, rate) = capture.duration()?;
                anchors.push(gather::portable_clip::segment_anchor(&name, duration, rate));
            }
            parts.push(part);
            anchors.push(ClipAnchorV1 {
                source: edition.resource.clone(),
                representation: Some(edition.representation.clone()),
                units: "document-target/v1".into(),
                selector: serde_json::to_value(&capture.target).map_err(|e| e.to_string())?,
                evidence: serde_json::json!({"member":name,"selection":index}),
            });
            members.push((*index, name));
        }
        let clip = PortableClipV1 {
            version: 1,
            clip_id: format!("document-clip:{}", context.capture_id),
            capture_id: context.capture_id.clone(),
            title: "Document selection".into(),
            source: context.source.clone(),
            source_evidence: serde_json::to_value(edition).map_err(|e| e.to_string())?,
            parts: vec![],
            anchors,
            tags: vec![],
        };
        Ok(Material {
            clip,
            parts,
            members,
            context,
        })
    }
}

impl Worker {
    pub(crate) fn retain_parts(
        &self,
        root: PathBuf,
        pull: Pull,
        access: crate::research::ClipAccess,
        epoch: u64,
        limits: StorageLimits,
    ) -> Result<Pending<Vec<Result<Retained, String>>>, String> {
        if pull.graph.trim().is_empty() {
            return Err("Missing clip destination graph".into());
        }
        if access.root != root || (access.epoch)() != Some(epoch) {
            return Err("Clip custody changed".into());
        }
        let policy = super::limits()?;
        let reserve = pull
            .bytes
            .checked_add(root.as_os_str().len())
            .and_then(|n| n.checked_add(pull.graph.len()))
            .and_then(|n| n.checked_add(journal::bound(&limits)))
            .and_then(|n| n.checked_add(policy.max_record_bytes))
            .and_then(|n| n.checked_add(usize::try_from(policy.max_bytes).ok()?))
            .ok_or("Capture queue overflow")?;
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Capture retired or custody changed".to_owned())
                    } else {
                        Ok(())
                    }
                };
                pull.groups
                    .into_iter()
                    .map(|group| {
                        let selections = group
                            .captures
                            .iter()
                            .map(|(i, _)| (i + 1).to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        (|| -> Result<_, String> {
                            check()?;
                            let material = group.material(pull.request, policy)?;
                            let native = NativeClip::Document {
                                clip: &material.clip,
                                parts: &material.parts,
                            };
                            let sealer = &*access.sealer;
                            let (id, retained) =
                                super::stage_native(&native, &material.context, policy, sealer)?;
                            check()?;
                            let store = owner
                                .store(&root, true, &limits)
                                .map_err(|e| e.to_string())?;
                            check()?;
                            let mut index = journal::load(store, sealer, &limits)?;
                            let outcome = Retained {
                                id,
                                members: material.members,
                            };
                            index.record_targets(
                                pull.request,
                                &pull.graph,
                                &pull.targets,
                                &outcome,
                            )?;
                            if pull.targets.len() > 1
                                && index.count(pull.request) == pull.targets.len()
                            {
                                index.complete_set(pull.request, pull.targets.len())?;
                            }
                            let encoded = journal::encode(&index, sealer, &limits)?;
                            check()?;
                            let id = super::retain_staged(
                                store,
                                &native,
                                &material.context,
                                policy,
                                sealer,
                                &limits,
                                id,
                                retained,
                            )?;
                            debug_assert_eq!(id, outcome.id);
                            journal::save(store, encoded)?;
                            check()?;
                            Ok(outcome)
                        })()
                        .map_err(|e| format!("Selection {selections} could not be retained: {e}"))
                    })
                    .collect()
            },
        )
        .map_err(str::to_string)
    }
}
