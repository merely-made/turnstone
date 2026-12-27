use super::*;
use crate::document_parts::media::{self as cuts, frames, interval};
pub(super) use crate::document_parts::retention::is_timed;
use hound::WavReader;
use std::io::Cursor;
#[cfg(test)]
use symphonia::core::{
    formats::{FormatOptions, probe::Hint},
    io::MediaSourceStream,
    meta::MetadataOptions,
};
fn message(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Capture {
    /// For a native adapter that has already produced a standalone clip.
    /// This method never treats a full container as a seekable reference.
    pub fn segment(target: Target, media_type: &str, selected: Vec<u8>) -> Result<Self, String> {
        interval(&target)?;
        if !is_timed(media_type) || selected.is_empty() {
            return Err("Unsupported or empty segment".into());
        }
        Ok(Self {
            target,
            kind: CaptureKind::Element,
            content: selected,
            media_type: media_type.into(),
        })
    }

    pub(super) fn duration(&self) -> Result<(u64, u64), String> {
        if matches!(self.media_type.as_str(), "audio/wav" | "audio/x-wav") {
            let reader = WavReader::new(Cursor::new(&self.content)).map_err(message)?;
            let (lo, hi) = frames(
                &self.target,
                reader.spec(),
                super::super::limits()?.max_bytes,
            )?;
            if hi - lo != u64::from(reader.duration()) {
                return Err("WAVE body does not match the selected interval".into());
            }
            return Ok((hi - lo, u64::from(reader.spec().sample_rate)));
        }
        let (start, end, rate) = interval(&self.target)?;
        Ok((end - start, rate))
    }

    pub(super) fn segment_bytes(&self) -> Result<Vec<u8>, String> {
        let (duration, rate) = self.duration()?;
        if !matches!(self.media_type.as_str(), "audio/wav" | "audio/x-wav") {
            return Ok(self.content.clone());
        }
        // A native reader may supply a self-contained selection instead of
        // asking wav() to make the cut. Keep samples, discard embedded tags.
        let mut selected = self.target.clone();
        selected.selectors = vec![Selector::Time {
            track: "selection".into(),
            start: 0,
            end: duration,
            rate,
        }];
        Self::wav(selected, &self.content).map(|capture| capture.content)
    }

    pub fn wav(target: Target, supplied: &[u8]) -> Result<Self, String> {
        let bytes = cuts::wav(&target, supplied, super::super::limits()?.max_bytes)?;
        Self::segment(target, "audio/wav", bytes)
    }
    pub fn audio(
        target: Target,
        supplied: Vec<u8>,
        extension: &str,
        track_id: u32,
    ) -> Result<Self, String> {
        let bytes = cuts::audio(
            &target,
            supplied,
            extension,
            track_id,
            super::super::limits()?.max_bytes,
        )?;
        Self::segment(target, "audio/wav", bytes)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn target(start: u64, end: u64, rate: u64) -> Target {
        let mut target = Target::part(&Edition::new("reader", "private", "1", "media"), "track");
        target.selectors.push(Selector::Time {
            track: "secret track".into(),
            start,
            end,
            rate,
        });
        target
    }
    #[test]
    fn wave_cut_keeps_sample_boundaries_and_discards_private_chunks() {
        let mut original =
            include_bytes!("../../../scenarios/fixtures/retained_clips/voice.wav").to_vec();
        let reader = WavReader::new(Cursor::new(&original)).unwrap();
        let rate = reader.spec().sample_rate;
        let frames = reader.duration();
        let channels = usize::from(reader.spec().channels);
        let all = reader
            .into_samples::<i32>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        original.extend_from_slice(b"LIST\x08\0\0\0PRIVATE!");
        let len = (original.len() - 8) as u32;
        original[4..8].copy_from_slice(&len.to_le_bytes());
        let capture = Capture::wav(target(10, 100, rate.into()), &original).unwrap();
        assert!(!capture.content.windows(7).any(|w| w == b"PRIVATE"));
        let cut = WavReader::new(Cursor::new(capture.content))
            .unwrap()
            .into_samples::<i32>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(cut, &all[10 * channels..100 * channels]);
        assert!(Capture::wav(target(0, u64::from(frames) + 1, rate.into()), &original).is_err());
    }
    #[test]
    fn compressed_capture_keeps_only_requested_audio_frames() {
        for (ext, data) in [
            (
                "mp3",
                include_bytes!("../../../scenarios/fixtures/practice_audio/tone.mp3").as_slice(),
            ),
            (
                "mp4",
                include_bytes!("../../../scenarios/fixtures/practice_audio/video-tone.mp4")
                    .as_slice(),
            ),
        ] {
            let mut hint = Hint::new();
            hint.with_extension(ext);
            let input = MediaSourceStream::new(Box::new(Cursor::new(data)), Default::default());
            let format = symphonia::default::get_probe()
                .probe(
                    &hint,
                    input,
                    FormatOptions::default(),
                    MetadataOptions::default(),
                )
                .unwrap();
            let track = format
                .tracks()
                .iter()
                .find(|t| t.codec_params.as_ref().and_then(|c| c.audio()).is_some())
                .unwrap();
            let capture =
                Capture::audio(target(10, 50, 1000), data.to_vec(), ext, track.id).unwrap();
            assert_eq!(capture.duration().unwrap(), (1920, 48000));
            assert!(Capture::audio(target(10, 50, 1000), data.to_vec(), ext, u32::MAX).is_err());
        }
    }
}
