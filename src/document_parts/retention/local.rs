//! Retained parts keep the identity of this capture. A subclip targets the
//! retained member, not a current (possibly edited) version of its source.
use super::*;
use chirograph::document::{Edition, Part, Target};
use gather::portable_clip::segment_duration;

pub struct RetainedReading {
    pub doc: Reading,
    pub origins: Vec<Option<Target>>,
    pub media: BTreeMap<String, Vec<u8>>,
    pub invited: bool,
}

pub fn retained_reading(local: &LocalClip, address: &str) -> Result<RetainedReading, String> {
    if requires_export_grant(&local.clip) {
        let selected = reopen_deposit(local)?;
        return Ok(RetainedReading {
            doc: selected.reading,
            origins: vec![],
            media: BTreeMap::new(),
            invited: true,
        });
    }
    let clip = &local.clip;
    let mut doc = Reading::new(Edition::new(
        "turnstone",
        address,
        &clip.capture_id,
        "retained-clip/1",
    ));
    let mut origins = Vec::new();
    let mut media = BTreeMap::new();
    for (n, part) in clip.parts.iter().enumerate() {
        let mut item = Part::new(
            &part.name,
            &part.media_type,
            format!("{} {}", part.role, n + 1),
        );
        let payload = local
            .payloads
            .iter()
            .find(|p| p.id == part.manifest)
            .ok_or("Missing retained material")?;
        let mime = part.media_type.split(';').next().unwrap_or_default();
        if mime == "text/plain" {
            let text =
                std::str::from_utf8(&payload.bytes).map_err(|_| "Malformed retained text")?;
            item.label = text.chars().take(96).collect();
            item.text = Some(text.into());
            item = item.role("passage");
        } else if mime.starts_with("image/") {
            item.kind = "raster".into();
            item = item.role("figure");
            item.selectors
                .push(crate::document_parts::media::image_region(&payload.bytes)?);
            item.actions.insert("crop".into());
            media.insert(part.name.clone(), payload.bytes.clone());
        } else if is_timed(mime)
            && let Some((end, rate)) = segment_duration(clip, &part.name)
        {
            item = item.role("media segment");
            item.kind = "media.track".into();
            if mime.starts_with("video/") {
                item.actions.insert("video".into());
                item.label = format!("Video segment {}", n + 1);
            }
            item.selectors.push(Selector::Time {
                track: format!("track:{n}"),
                start: 0,
                end,
                rate,
            });
            media.insert(part.name.clone(), payload.bytes.clone());
        }
        doc.push(None, item);
        let original = clip
            .anchors
            .iter()
            .find(|a| {
                a.units == "document-target/v1"
                    && a.source == clip.source.entity
                    && a.evidence["member"].as_str() == Some(part.name.as_str())
            })
            .and_then(|a| serde_json::from_value::<Target>(a.selector.clone()).ok())
            .filter(|t| {
                t.edition.resource == clip.source.entity
                    && clip.source.revision.as_ref() == Some(&t.edition.revision)
            });
        origins.push(original);
    }
    for part in &clip.parts {
        for child in &part.dependencies {
            doc.connect(&part.name, child, "contains");
        }
    }
    doc.validate()?;
    Ok(RetainedReading {
        doc,
        origins,
        media,
        invited: false,
    })
}
