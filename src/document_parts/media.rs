//! Copy only the selected audio frames. Container tags, cover art, other
//! tracks and decoder preroll stay with the source. Time is track-relative.
use super::{Selector, Target};
mod visual;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::io::Cursor;
use symphonia::core::{
    codecs::audio::AudioDecoderOptions,
    errors::Error as DecodeError,
    formats::{FormatOptions, probe::Hint},
    io::MediaSourceStream,
    meta::MetadataOptions,
};
pub use visual::{Crop, Frame, crop_image, crop_viewport, image_region, return_target};

#[cfg(target_arch = "wasm32")]
pub fn viewport_origin(session: &dyn inker::DocumentSession<netrender::Scene>) -> Option<[f64; 2]> {
    let reader = session
        .as_any_ref()
        .downcast_ref::<genet_documents::LiveryDocumentSession>()?;
    reader
        .document()
        .with_authoring_geometry(|g| [f64::from(g.scroll.0), f64::from(g.scroll.1)])
}

/// A start time may fall between ticks. Never include a sample from
/// before the requested instant. The end tick is exclusive.
pub fn ticks([from, to]: [u64; 2], rate: u64, end: u64) -> Result<(u64, u64), String> {
    let at = |ms: u64| {
        u64::try_from((u128::from(ms) * u128::from(rate)).div_ceil(1000)).map_err(message)
    };
    let (a, b) = (at(from)?, at(to)?);
    if rate == 0 || a >= b || b > end {
        return Err("Outside track or shorter than one tick".into());
    }
    Ok((a, b))
}

pub(crate) fn interval(target: &Target) -> Result<(u64, u64, u64), String> {
    let mut times = target.selectors.iter().filter_map(|s| match s {
        Selector::Time {
            start, end, rate, ..
        } if s.valid() => Some((*start, *end, *rate)),
        _ => None,
    });
    let one = times.next().ok_or("Missing or invalid track interval")?;
    if times.next().is_some() {
        return Err("Select each disjoint interval separately".into());
    }
    Ok(one)
}
pub(crate) fn frames(target: &Target, spec: WavSpec, limit: u64) -> Result<(u64, u64), String> {
    let (start, end, rate) = interval(target)?;
    if spec.channels == 0 || spec.sample_rate == 0 {
        return Err("Invalid audio format".into());
    }
    // First sample on or after start, up to but excluding end.
    let at = |t: u64| {
        u64::try_from((u128::from(t) * u128::from(spec.sample_rate)).div_ceil(u128::from(rate)))
            .map_err(|_| "Audio interval overflow".to_owned())
    };
    let (lo, hi) = (at(start)?, at(end)?);
    let size = u128::from(hi - lo)
        * u128::from(spec.channels)
        * u128::from(spec.bits_per_sample.div_ceil(8));
    if hi <= lo || size > u128::from(limit) {
        return Err("Empty or oversized audio selection".into());
    }
    Ok((lo, hi))
}
fn message(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn wav(target: &Target, supplied: &[u8], limit: u64) -> Result<Vec<u8>, String> {
    let mut reader = WavReader::new(Cursor::new(supplied)).map_err(message)?;
    let spec = reader.spec();
    let (lo, hi) = frames(target, spec, limit)?;
    if hi > u64::from(reader.duration()) {
        return Err("Selection exceeds WAVE duration".into());
    }
    reader
        .seek(u32::try_from(lo).map_err(message)?)
        .map_err(message)?;
    let mut out = Cursor::new(vec![]);
    let mut writer = WavWriter::new(&mut out, spec).map_err(message)?;
    let count = (hi - lo) * u64::from(spec.channels);
    match spec.sample_format {
        SampleFormat::Int => {
            let mut samples = reader.samples::<i32>();
            for _ in 0..count {
                let sample = samples
                    .next()
                    .ok_or("Truncated WAVE selection")?
                    .map_err(message)?;
                writer.write_sample(sample).map_err(message)?;
            }
        },
        SampleFormat::Float => {
            let mut samples = reader.samples::<f32>();
            for _ in 0..count {
                let sample = samples
                    .next()
                    .ok_or("Truncated WAVE selection")?
                    .map_err(message)?;
                if !sample.is_finite() {
                    return Err("Invalid WAVE sample".into());
                }
                writer.write_sample(sample).map_err(message)?;
            }
        },
    }
    writer.finalize().map_err(message)?;
    Ok(out.into_inner())
}

/// Decode one MP3 or AAC track. Start from packet zero to respect codec
/// dependencies; the output contains only the requested sample frames.
pub fn audio(
    target: &Target,
    supplied: Vec<u8>,
    extension: &str,
    track_id: u32,
    limit: u64,
) -> Result<Vec<u8>, String> {
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let stream = MediaSourceStream::new(Box::new(Cursor::new(supplied)), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(message)?;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.id == track_id)
        .ok_or("Selected track missing")?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("Selected track is not audio")?;
    let declared = track.duration.map(|d| d.get()).zip(track.time_base);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(message)?;
    let mut out = Cursor::new(vec![]);
    let mut destination = Some(&mut out);
    let mut writer = None;
    let mut position = 0u64;
    let mut samples = Vec::<f32>::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) if p.track_id == track_id => p,
            Ok(Some(_)) => continue,
            Ok(None) => break,
            Err(DecodeError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            },
            Err(e) => return Err(message(e)),
        };
        let audio = decoder.decode(&packet).map_err(message)?;
        if audio.frames() == 0 {
            continue;
        }
        let spec = WavSpec {
            channels: u16::try_from(audio.spec().channels().count()).map_err(message)?,
            sample_rate: audio.spec().rate(),
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        if writer.is_none() {
            let (lo, hi) = frames(target, spec, limit)?;
            if let Some((ticks, base)) = declared {
                let duration =
                    u128::from(ticks) * u128::from(base.numer.get()) * u128::from(spec.sample_rate)
                        / u128::from(base.denom.get());
                if duration > 0 && u128::from(hi) > duration {
                    return Err("Selection exceeds track duration".into());
                }
            }
            writer = Some((
                lo,
                hi,
                WavWriter::new(destination.take().ok_or("Decoder restarted")?, spec)
                    .map_err(message)?,
            ));
        }
        let (lo, hi, w) = writer.as_mut().ok_or("Missing audio writer")?;
        if w.spec() != spec {
            return Err("Track changed format during capture".into());
        }
        let packet_end = position
            .checked_add(audio.frames() as u64)
            .ok_or("Frame overflow")?;
        if packet_end > *lo {
            audio.copy_to_vec_interleaved::<f32>(&mut samples);
            let begin = usize::try_from(lo.saturating_sub(position)).map_err(message)?;
            let finish = usize::try_from((*hi).min(packet_end) - position).map_err(message)?;
            let channels = usize::from(spec.channels);
            let selected = samples
                .get(begin * channels..finish * channels)
                .ok_or("Truncated audio packet")?;
            for sample in selected {
                if !sample.is_finite() {
                    return Err("Invalid decoded audio sample".into());
                }
                w.write_sample(*sample).map_err(message)?;
            }
        }
        position = packet_end;
        if position >= *hi {
            break;
        }
    }
    let (_, hi, w) = writer.ok_or("No decoded audio frames")?;
    if position < hi {
        return Err("Selection exceeds decoded audio duration".into());
    }
    w.finalize().map_err(message)?;
    Ok(out.into_inner())
}

/// Keep only decoded pixels within this edition. Re-encoding RGBA discards
/// profiles, comments and bytes outside the region; don't scale for display.
pub fn raster(
    bytes: &[u8],
    rect: Option<[u32; 4]>,
    limit: u64,
) -> Result<(Vec<u8>, Selector), String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(message)?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(limit);
    reader.limits(limits);
    let image = reader.decode().map_err(message)?;
    let [x, y, w, h] = rect.unwrap_or([0, 0, image.width(), image.height()]);
    if w == 0
        || h == 0
        || x.checked_add(w).is_none_or(|right| right > image.width())
        || y.checked_add(h)
            .is_none_or(|bottom| bottom > image.height())
        || u128::from(w) * u128::from(h) * 4 > u128::from(limit)
    {
        return Err("Crop outside the observed bitmap or over budget".into());
    }
    let mut out = Cursor::new(Vec::new());
    image
        .crop_imm(x, y, w, h)
        .into_rgba8()
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(message)?;
    if out.get_ref().len() as u64 > limit {
        return Err("Encoded crop over budget".into());
    }
    Ok((
        out.into_inner(),
        Selector::Region {
            space: "image-pixels".into(),
            x: x.into(),
            y: y.into(),
            width: w.into(),
            height: h.into(),
        },
    ))
}

#[cfg(target_arch = "wasm32")]
pub fn segment_duration(target: &Target, mime: &str, bytes: &[u8]) -> Result<(u64, u64), String> {
    if mime == "video/webm" && bytes.starts_with(b"\x1a\x45\xdf\xa3") {
        let (start, end, rate) = interval(target)?;
        return Ok((end - start, rate));
    }
    if mime != "audio/wav" {
        return Err("Unsupported segment".into());
    }
    duration(bytes)
}

#[cfg(target_arch = "wasm32")]
pub fn duration(bytes: &[u8]) -> Result<(u64, u64), String> {
    let reader = WavReader::new(Cursor::new(bytes)).map_err(message)?;
    Ok((
        u64::from(reader.duration()),
        u64::from(reader.spec().sample_rate),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn selection_uses_the_first_tick_not_before_the_start() {
        assert_eq!(super::ticks([1, 2], 44100, 44100).unwrap(), (45, 89));
        assert!(super::ticks([0, 1001], 44100, 44100).is_err());
        assert!(super::ticks([1, 2], 20, 40).is_err());
        assert!(super::ticks([1, u64::MAX], u64::MAX, u64::MAX).is_err());
    }
    #[test]
    fn private_crop_is_exact_and_not_a_thumbnail() {
        let mut bitmap = image::RgbaImage::from_pixel(1600, 3, image::Rgba([1, 2, 3, 255]));
        bitmap.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        let mut input = std::io::Cursor::new(vec![]);
        bitmap
            .write_to(&mut input, image::ImageFormat::Png)
            .unwrap();
        let data = input.into_inner();
        let (bytes, _) = super::raster(&data, Some([1, 0, 1599, 3]), 1000000).unwrap();
        let crop = image::load_from_memory(&bytes).unwrap().into_rgba8();
        assert_eq!(crop.dimensions(), (1599, 3));
        assert!(crop.pixels().all(|p| p[0] == 1));
        assert!(super::raster(&data, Some([1, 0, 1600, 3]), 1000000).is_err());
    }
}
