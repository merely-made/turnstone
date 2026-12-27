//! A contribution preview and a guest reading are the same outward object.
//! The private clip and its selectors are never part of that object.
use super::*;
use chirograph::document::{Part, Reading};
use gather::portable_clip::{Approval, ClipPackageV1, SelectionReading, validate_reviewed_clip};
use graphshell_host::coop::parts::Selection;

pub fn disclose(package: &ClipPackageV1) -> Result<Selection, String> {
    convert(package, super::super::limits()?)
}

fn convert(package: &ClipPackageV1, policy: ClipLimits) -> Result<Selection, String> {
    let clip = &package.clip;
    validate_reviewed_clip(clip, package, policy).map_err(|e| e.to_string())?;
    let credit = clip
        .source
        .owner
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or("Approve the source credit")?;
    let scoped = SelectionReading::read(clip).map_err(|e| e.to_string())?;
    let mut reading = Reading::new(Edition::new(
        "selection",
        &clip.source.entity,
        &clip.capture_id,
        "mere.selection/v1",
    ));
    reading.roots = scoped.roots;
    let mut assets = BTreeMap::new();
    let mut bytes = 0u64;
    for (index, member) in clip.parts.iter().enumerate() {
        let payload = &package
            .payloads
            .iter()
            .find(|p| p.id == member.manifest)
            .ok_or("Missing approved asset")?
            .bytes;
        bytes = bytes
            .checked_add(payload.len() as u64)
            .filter(|n| *n <= policy.max_bytes)
            .ok_or("Expanded selection exceeds clip byte budget")?;
        let label = if index == 0 {
            clip.title.clone()
        } else {
            format!("Part {}", index + 1)
        };
        let mut part = Part::new(&member.name, &member.media_type, label).role(&member.role);
        match member.media_type.as_str() {
            "text/plain" => {
                part.text = Some(
                    std::str::from_utf8(payload)
                        .map_err(|_| "Invalid approved text")?
                        .to_owned(),
                );
                part = part.role("passage");
            },
            "image/png" | "image/jpeg" | "image/webp" | "image/gif" => {
                let format = image::ImageFormat::from_mime_type(&member.media_type)
                    .ok_or("Unknown asset type")?;
                let mut decoder =
                    image::ImageReader::with_format(std::io::Cursor::new(payload), format);
                let mut limits = image::Limits::default();
                limits.max_alloc = Some(policy.max_bytes);
                decoder.limits(limits);
                let image = decoder.decode().map_err(|e| e.to_string())?;
                part.selectors.push(Selector::Region {
                    space: "image-pixels".into(),
                    x: 0,
                    y: 0,
                    width: image.width().into(),
                    height: image.height().into(),
                });
                part.assets.push(member.name.clone());
                assets.insert(member.name.clone(), payload.clone());
            },
            mime if media::is_timed(mime) => {
                let (duration, rate) = gather::portable_clip::segment_duration(clip, &member.name)
                    .ok_or("Missing approved interval")?;
                part = part.role("media-segment");
                part.selectors.push(Selector::Time {
                    track: member.name.clone(),
                    start: 0,
                    end: duration,
                    rate,
                });
                part.assets.push(member.name.clone());
                assets.insert(member.name.clone(), payload.clone());
            },
            _ => return Err("Approval needs a readable selection representation".into()),
        }
        reading.parts.push(part);
        for dependency in &member.dependencies {
            reading.connect(&member.name, dependency, "contains");
        }
    }
    for link in scoped.links {
        reading.connect(&link.from, &link.to, "link");
    }
    let selection = Selection {
        reading,
        assets,
        credit: credit.to_owned(),
    };
    selection.validate()?;
    Ok(selection)
}

impl Worker {
    pub(crate) fn prepare_selection(
        &self,
        access: crate::research::ClipAccess,
        epoch: u64,
        id: ManifestId,
        approval: Approval,
        limits: StorageLimits,
    ) -> Result<Pending<Result<Selection, String>>, String> {
        let policy = super::super::limits()?;
        let input = approval
            .roots
            .iter()
            .map(String::len)
            .chain(
                approval
                    .links
                    .iter()
                    .flat_map(|link| [link.from.len(), link.to.len()]),
            )
            .chain([
                approval.title.len(),
                approval.credit.as_ref().map_or(0, String::len),
            ])
            .try_fold(0usize, usize::checked_add)
            .filter(|n| *n <= policy.max_record_bytes)
            .ok_or("Approval exceeds metadata budget")?;
        let reserve = usize::try_from(policy.max_bytes)
            .ok()
            .and_then(|n| n.checked_mul(2))
            .and_then(|n| n.checked_add(policy.max_record_bytes))
            .and_then(|n| n.checked_add(input))
            .and_then(|n| n.checked_add(access.root.as_os_str().len()))
            .ok_or("Preview queue overflow")?;
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Contribution preview is no longer current".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                let store = owner
                    .store(&access.root, false, &limits)
                    .map_err(|e| e.to_string())?;
                let mut bounded = crate::research_storage::BudgetStore {
                    store,
                    budget: limits.budget(),
                };
                super::super::require_existing_seals(&mut bounded, [id])
                    .map_err(|e| e.to_string())?;
                check()?;
                let package = pollster::block_on(gather::portable_clip::export_reviewed_clip(
                    &mut bounded,
                    Some(&*access.sealer),
                    id,
                    &approval,
                    policy,
                ))
                .map_err(|e| e.to_string())?;
                super::super::require_existing_seals(
                    &mut bounded,
                    package.payloads.iter().map(|p| p.id),
                )
                .map_err(|e| e.to_string())?;
                let preview = convert(&package, policy)?;
                check()?;
                Ok(preview)
            },
        )
        .map_err(str::to_string)
    }
}
