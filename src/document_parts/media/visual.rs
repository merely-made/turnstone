//! Crop the original sample grid, not a rendered preview. Positions in a
//! private observation are deliberately absent from the outgoing image.
use super::{Selector, Target, message};
use crate::document_parts::{Reading, selected_text};
use image::{ImageEncoder, codecs::png::PngEncoder};
use std::{collections::BTreeSet, io::Cursor};

#[derive(Clone, Debug)]
pub struct Crop {
    pub target: Target,
    pub rect: Option<[u32; 4]>,
    pub credit: Option<String>,
    extras: Vec<Target>,
    structure: bool,
}

impl Crop {
    pub fn private(target: Target, rect: Option<[u32; 4]>) -> Self {
        Self {
            target,
            rect,
            credit: None,
            extras: Vec::new(),
            structure: false,
        }
    }
    pub fn parse(name: &str, input: &str, selected: &[Target]) -> Result<Self, String> {
        let target = selected.last().ok_or("Select a part to capture")?.clone();
        let (bounds, credit) = match name {
            "Crop" => (input, None),
            "Share crop" | "Crop + text" | "Crop + parts" => {
                let (bounds, credit) = input
                    .split_once('|')
                    .ok_or("Use x y width height | credit or | credit for the viewport")?;
                if credit.trim().is_empty() {
                    return Err("Approve the credit for this crop".into());
                }
                (bounds, Some(credit.trim().to_owned()))
            },
            _ => return Err("Unknown capture action".into()),
        };
        let rect = if bounds.trim().is_empty() {
            None
        } else {
            let values = bounds
                .split_whitespace()
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Use x y width height")?;
            let r: [u32; 4] = values.try_into().map_err(|_| "Use x y width height")?;
            if r[2] == 0 || r[3] == 0 {
                return Err("Empty crop".into());
            }
            Some(r)
        };
        let structure = name == "Crop + parts";
        let extras = if structure {
            selected.to_vec()
        } else if name == "Crop + text" {
            vec![target.clone()]
        } else {
            Vec::new()
        };
        if extras.iter().any(|t| t.edition != target.edition) {
            return Err("Choose parts from the same edition for this crop".into());
        }
        Ok(Self {
            target,
            rect,
            credit,
            extras,
            structure,
        })
    }
    /// The optional companion selection is never inferred from intersecting
    /// boxes. A cut through a paragraph grants none of that paragraph's text.
    pub fn companions(&self, doc: &Reading) -> Result<Vec<(Target, String)>, String> {
        self.extras
            .iter()
            .map(|t| Ok((t.clone(), selected_text(doc, t)?)))
            .collect()
    }
    /// Outward IDs are assigned later, after retention. Relationships are
    /// ordinal pairs in the reviewed selection. Exclude all crossing links.
    pub fn links(&self, doc: &Reading) -> Vec<(usize, usize)> {
        if !self.structure {
            return vec![];
        }
        let mut links = (1..=self.extras.len())
            .map(|i| (0, i))
            .collect::<BTreeSet<_>>();
        for edge in &doc.edges {
            if !(edge.structural() || edge.kind == "link") {
                continue;
            }
            let resolve = |id: &str| {
                self.extras
                    .iter()
                    .position(|t| t.part == id && t.selectors.is_empty())
            };
            if let (Some(a), Some(b)) = (resolve(&edge.from), resolve(&edge.to))
                && a != b
            {
                links.insert((a + 1, b + 1));
            }
        }
        links.into_iter().collect()
    }
}

/// Logical document coordinates at the top-left of the sampled area, and
/// the number of original pixels per logical unit, for this specific frame.
#[derive(Clone, Debug)]
pub struct Frame {
    pub origin: [f64; 2],
    pub scale: [f64; 2],
    pub space: &'static str,
    pub stamp: String,
}

impl Frame {
    pub fn image() -> Self {
        Self {
            origin: [0.; 2],
            scale: [1.; 2],
            space: "image-pixels",
            stamp: "bitmap".into(),
        }
    }
    fn intersects(&self, bounds: [u32; 4], sel: &Selector) -> bool {
        let Selector::Region {
            space,
            x,
            y,
            width,
            height,
        } = sel
        else {
            return false;
        };
        if space != self.space || !sel.valid() {
            return false;
        }
        for (axis, pos, length) in [(0, *x, *width), (1, *y, *height)] {
            let a = (pos as f64 - self.origin[axis]) * self.scale[axis];
            let b = a + length as f64 * self.scale[axis];
            if b <= bounds[axis] as f64 || a >= (bounds[axis] + bounds[axis + 2]) as f64 {
                return false;
            }
        }
        true
    }
}
pub fn return_target(mut t: Target) -> Target {
    if matches!(t.selectors.last(),Some(Selector::Native{scheme,..}) if matches!(scheme.as_str(),"turnstone.crop/v1"|"turnstone.crop/v2"))
        && matches!(t.selectors.iter().rev().nth(1),Some(Selector::Region{space,..}) if space=="observed-pixels")
    {
        t.selectors.truncate(t.selectors.len() - 2);
    }
    t
}

fn dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(message)?
        .into_dimensions()
        .map_err(message)
}
/// The only region that travels with a crop is its own, rebased to (0,0).
pub fn image_region(bytes: &[u8]) -> Result<Selector, String> {
    let (width, height) = dimensions(bytes)?;
    Ok(Selector::Region {
        space: "image-pixels".into(),
        x: 0,
        y: 0,
        width: width.into(),
        height: height.into(),
    })
}

pub fn crop_image(
    crop: &Crop,
    doc: &Reading,
    bytes: &[u8],
    limit: u64,
) -> Result<(Target, Vec<u8>), String> {
    let size = dimensions(bytes)?;
    let (png, _region) = super::raster(bytes, crop.rect, limit)?;
    Ok((anchor(crop, doc, size, Frame::image())?, png))
}

/// `window` is the verified reader texture rectangle in physical pixels.
/// Neither application chrome nor another tile enters the encoding buffer.
pub fn crop_viewport(
    crop: &Crop,
    doc: &Reading,
    frame: Frame,
    rgba: &[u8],
    dimensions: (u32, u32),
    window: [u32; 4],
    limit: u64,
) -> Result<(Target, Vec<u8>), String> {
    let [left, top, width, height] = window;
    fits(window, dimensions)?;
    let size = (width, height);
    let [x, y, w, h] = crop.rect.unwrap_or([0, 0, width, height]);
    fits([x, y, w, h], size)?;
    let total = u128::from(dimensions.0) * u128::from(dimensions.1) * 4;
    let len = u128::from(w) * u128::from(h) * 4;
    if total != rgba.len() as u128 || len > u128::from(limit) {
        return Err("Frame changed or crop exceeds clip budget".into());
    }
    let mut selected = Vec::with_capacity(len as usize);
    for row in top + y..top + y + h {
        let start = (row as usize * dimensions.0 as usize + (left + x) as usize) * 4;
        selected.extend_from_slice(&rgba[start..start + w as usize * 4]);
    }
    let mut encoded = Vec::new();
    PngEncoder::new(&mut encoded)
        .write_image(&selected, w, h, image::ExtendedColorType::Rgba8)
        .map_err(message)?;
    if encoded.len() as u64 > limit {
        return Err("Encoded crop exceeds clip budget".into());
    }
    Ok((anchor(crop, doc, size, frame)?, encoded))
}

fn fits([x, y, w, h]: [u32; 4], size: (u32, u32)) -> Result<(), String> {
    if w == 0
        || h == 0
        || x.checked_add(w).is_none_or(|n| n > size.0)
        || y.checked_add(h).is_none_or(|n| n > size.1)
    {
        return Err("Crop outside the observed reader".into());
    }
    Ok(())
}
fn anchor(crop: &Crop, doc: &Reading, size: (u32, u32), frame: Frame) -> Result<Target, String> {
    if !doc.contains(&crop.target)
        || frame.space.is_empty()
        || frame.stamp.is_empty()
        || frame.scale.iter().any(|s| !s.is_finite() || *s <= 0.)
        || frame.origin.iter().any(|p| !p.is_finite())
    {
        return Err("Invalid observation or edition changed".into());
    }
    let mut target = crop.target.clone();
    let bounds = crop.rect.unwrap_or([0, 0, size.0, size.1]);
    fits(bounds, size)?;
    let mut overlaps = vec![];
    for part in &doc.parts {
        let regions: Vec<_> = part
            .selectors
            .iter()
            .filter(|s| frame.intersects(bounds, s))
            .collect();
        if !regions.is_empty() {
            overlaps.push((&part.id, regions));
        }
    }
    let [x, y, width, height] = bounds;
    target.selectors.push(Selector::Region {
        space: "observed-pixels".into(),
        x: x.into(),
        y: y.into(),
        width: width.into(),
        height: height.into(),
    });
    target.selectors.push(Selector::Native{scheme:"turnstone.crop/v2".into(),value:serde_json::to_string(&serde_json::json!({
        "frame":frame.stamp,"space":frame.space,"origin":frame.origin,"scale":frame.scale,"pixels":size,"overlaps":overlaps
    })).map_err(message)?});
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::document::{Edition, Part};
    #[test]
    fn reader_crop_excludes_chrome_and_requires_explicit_companions() {
        let mut doc = Reading::new(Edition::new("owner", "private", "v", "html"));
        for (id, text, x) in [
            ("a", "Visible passage", 12),
            ("b", "Approved", 13),
            ("concealed", "secret", 13),
            ("outside", "other", 5000),
        ] {
            let mut p = Part::new(id, "passage", id);
            p.text = Some(text.to_owned());
            p.selectors.push(Selector::Region {
                space: "document-css-px".into(),
                x,
                y: 46,
                width: 16,
                height: 8,
            });
            doc.push(None, p);
        }
        doc.connect("a", "b", "link");
        doc.connect("b", "concealed", "link");
        let targets = ["a", "b"].map(|id| Target::part(&doc.edition, id));
        let only = Crop::parse("Share crop", "1 0 1300 2 | Source", &targets).unwrap();
        let frame = Frame {
            origin: [10., 46.],
            scale: [2., 2.],
            space: "document-css-px",
            stamp: "frame 12".into(),
        };
        let mut pixels = image::RgbaImage::from_pixel(1400, 8, image::Rgba([244, 0, 0, 255]));
        for y in 3..5 {
            for x in 21..1321 {
                pixels.put_pixel(x, y, image::Rgba([0, 55, 0, 255]));
            }
        }
        let (target, encoded) = crop_viewport(
            &only,
            &doc,
            frame.clone(),
            pixels.as_raw(),
            (1400, 8),
            [20, 3, 1350, 2],
            1 << 20,
        )
        .unwrap();
        let png = image::load_from_memory(&encoded).unwrap().into_rgba8();
        assert_eq!(png.dimensions(), (1300, 2));
        assert!(png.pixels().all(|p| p[0] == 0 && p[1] == 55));
        let private = serde_json::to_string(&target).unwrap();
        assert!(
            private.contains("concealed")
                && !private.contains("outside")
                && !private.contains("secret")
        );
        assert_eq!(return_target(target), targets[1]);
        assert!(only.companions(&doc).unwrap().is_empty() && only.links(&doc).is_empty());
        let text = Crop::parse("Crop + text", "| Source", &targets).unwrap();
        assert_eq!(
            text.companions(&doc).unwrap(),
            [(targets[1].clone(), "Approved".into())]
        );
        assert!(text.links(&doc).is_empty());
        let linked = Crop::parse("Crop + parts", "| Source", &targets).unwrap();
        assert_eq!(linked.companions(&doc).unwrap().len(), 2);
        assert_eq!(linked.links(&doc), [(0, 1), (0, 2), (1, 2)]);
        assert!(
            crop_viewport(
                &only,
                &doc,
                frame,
                pixels.as_raw(),
                (1400, 8),
                [20, 3, 1300, 2],
                1 << 20
            )
            .is_err()
        );
    }
}
