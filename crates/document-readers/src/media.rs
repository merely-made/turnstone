use super::*;
pub fn tracks(r: &mut Reading, bytes: &[u8]) -> Result<(), String> {
    use symphonia::core::{formats::probe::Hint, io::MediaSourceStream};
    let stream = MediaSourceStream::new(Box::new(Input::new(bytes.to_vec())), Default::default());
    let reader = symphonia::default::get_probe()
        .probe(&Hint::new(), stream, Default::default(), Default::default())
        .map_err(|e| e.to_string())?;
    for track in reader.tracks() {
        let key = format!("track:{}", track.id);
        let mut p = Part::new(
            &key,
            "media.track",
            format!("{:?} track {}", track.track_type(), track.id),
        )
        .role("media segment");
        if let (Some(base), Some(duration)) = (track.time_base, track.duration)
            && let Some(end) = duration
                .get()
                .checked_mul(u64::from(base.numer.get()))
                .filter(|n| *n > 0)
        {
            p.selectors.push(Selector::Time {
                track: key.clone(),
                start: 0,
                end,
                rate: u64::from(base.denom.get()),
            });
        } else {
            r.limitations.push(format!("Duration unavailable: {key}"));
        }
        r.push(None, p);
        if let Some(audio) = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            && let Some(channels) = &audio.channels
        {
            for i in 0..channels.count() {
                r.push(
                    Some(&key),
                    Part::new(
                        format!("{key}/{i}"),
                        "media.channel",
                        format!("Channel {}", i + 1),
                    )
                    .role("channel"),
                );
            }
        }
    }
    Ok(())
}

pub fn image(r: &mut Reading, bytes: &[u8]) -> Result<(), String> {
    let (w, h) = image::ImageReader::new(Input::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_dimensions()
        .map_err(|e| e.to_string())?;
    let mut p = Part::new("image", "raster", format!("{w} × {h} pixels")).role("media");
    p.selectors.push(Selector::Region {
        space: "image-pixels".into(),
        x: 0,
        y: 0,
        width: w.into(),
        height: h.into(),
    });
    p.actions.insert("crop".into());
    r.push(None, p);
    Ok(())
}

pub fn pdf(r: &mut Reading, bytes: &[u8]) -> Result<(), String> {
    let doc = lopdf::Document::load_mem(bytes).map_err(|e| e.to_string())?;
    if doc.is_encrypted() {
        return Err("Reader needs an unlocked PDF".into());
    }
    for (number, object) in doc.get_pages() {
        let id = format!("page:{number}");
        let mut p = Part::new(&id, "pdf.page", format!("Page {number}")).role("page");
        p.selectors.push(Selector::Native {
            scheme: "pdf-object/1".into(),
            value: format!("{} {}", object.0, object.1),
        });
        let mut parent = Some(object);
        let mut bounds = None;
        let mut rotation = None;
        for _ in 0..64 {
            let Some(dict) = parent.and_then(|k| doc.get_dictionary(k).ok()) else {
                break;
            };
            if rotation.is_none() {
                rotation = dict.get(b"Rotate").ok().and_then(|o| o.as_i64().ok())
            }
            if bounds.is_none() {
                bounds = dict
                    .get(b"CropBox")
                    .or_else(|_| dict.get(b"MediaBox"))
                    .ok()
                    .and_then(|o| o.as_array().ok())
                    .and_then(|v| {
                        v.iter()
                            .map(|n| n.as_float().ok().map(|f| f as f64))
                            .collect::<Option<Vec<_>>>()
                    });
            }
            if bounds.is_some() && rotation.is_some() {
                break;
            }
            parent = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
        }
        if let Some(b) = bounds
            && let [l, bottom, right, top] = b.as_slice()
            && right > l
            && top > bottom
        {
            let turn = rotation.unwrap_or(0).rem_euclid(360);
            p.selectors.push(Selector::Region {
                space: format!("{id}/pdf-points/rotation:{turn}"),
                x: l.floor() as i64,
                y: bottom.floor() as i64,
                width: (right.ceil() - l.floor()) as u64,
                height: (top.ceil() - bottom.floor()) as u64,
            });
        }
        r.push(None, p);
        match doc.extract_text(&[number]) {
            Ok(value) if !value.trim().is_empty() => {
                for (n, line) in value.lines().enumerate() {
                    let mut p = text(format!("{id}/{n}"), "pdf.text", line).role("passage");
                    p.selectors.push(Selector::Native {
                        scheme: "pdf-page-line/1".into(),
                        value: format!("{number}/{n}"),
                    });
                    r.push(Some(&id), p)
                }
            },
            _ => r
                .limitations
                .push(format!("Page {number}: text unavailable")),
        }
    }
    r.limitations.push(
        "PDF text uses extraction order; semantic order and glyph-to-page mapping unavailable"
            .into(),
    );
    Ok(())
}
