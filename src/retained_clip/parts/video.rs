//! An explicit cut from the held container, never an address. FFmpeg gets
//! two pipes, one specific demuxer, a numeric track, and no inherited tags,
//! captions, covers, chapters, other tracks, decoder preroll or attachments.
use super::*;
use crate::document_parts::media::interval;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn process() -> Result<Command, String> {
    let path = document_readers::ffmpeg().ok_or("Video cut unavailable · FFmpeg not installed")?;
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command.env_remove("FFREPORT").args([
        "-nostdin",
        "-hide_banner",
        "-nostats",
        "-loglevel",
        "error",
        "-xerror",
        "-abort_on",
        "empty_output",
        "-protocol_whitelist",
        "pipe",
        "-threads",
        "2",
        "-max_pixels",
        "33554432",
    ]);
    Ok(command)
}

fn run(mut command: Command, input: &[u8], limit: u64) -> Result<Vec<u8>, String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Video codec unavailable: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("Video pipe unavailable")?;
    let stdout = child.stdout.take().ok_or("Video result unavailable")?;
    std::thread::scope(|scope| {
        let reader = scope.spawn(move || {
            let mut bytes = Vec::new();
            stdout
                .take(limit.saturating_add(1))
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        });
        let _writer = scope.spawn(move || stdin.write_all(input));
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(result)) => break result,
                Ok(None) if started.elapsed() < Duration::from_secs(120) => {
                    std::thread::sleep(Duration::from_millis(15))
                },
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Video cut could not complete within the work limit".into());
                },
            }
        };
        let bytes = reader
            .join()
            .map_err(|_| "Video pipe stopped")?
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > limit {
            return Err("Video cut over the clip budget".into());
        }
        if !status.success() || bytes.is_empty() {
            return Err("FFmpeg could not safely cut this track from held bytes".into());
        }
        Ok(bytes)
    })
}

impl Capture {
    pub(crate) fn video(
        target: Target,
        supplied: &[u8],
        track: u32,
        limit: u64,
    ) -> Result<Self, String> {
        let (start, end, rate) = interval(&target)?;
        if !matches!(target.selectors.as_slice(),[Selector::Time {track:id,..}] if *id==format!("track:{track}"))
            || rate > i32::MAX as u64
            || end > i64::MAX as u64
        {
            return Err("Unsupported video time base or track".into());
        }
        let mut command = process()?;
        let map = if supplied.get(4..8) == Some(b"ftyp") {
            command.args(["-f", "mov", "-enable_drefs", "0", "-use_absolute_path", "0"]);
            format!("0:i:{track}")
        } else if target.edition.profile == "retained-clip/1"
            && supplied.starts_with(b"\x1a\x45\xdf\xa3")
        {
            command.args(["-f", "matroska"]);
            "0:v:0".into()
        } else {
            return Err("Video cuts require a held MP4 or a retained video segment".into());
        };
        let trim = format!(
            "setpts=PTS-STARTPTS,settb=1/{rate},trim=start_pts={start}:end_pts={end},setpts=PTS-STARTPTS,format=yuv420p"
        );
        command.args([
            "-i",
            "pipe:0",
            "-map",
            &map,
            "-an",
            "-sn",
            "-dn",
            "-map_metadata",
            "-1",
            "-map_metadata:s:v",
            "-1",
            "-map_chapters",
            "-1",
            "-vf",
            &trim,
            "-fps_mode",
            "passthrough",
            "-flags:v",
            "+bitexact",
            "-fflags",
            "+bitexact",
            "-threads",
            "2",
            "-c:v",
            "libvpx",
            "-deadline",
            "realtime",
            "-cpu-used",
            "5",
            "-f",
            "webm",
            "pipe:1",
        ]);
        let bytes = run(command, supplied, limit)?;
        if !bytes.starts_with(b"\x1a\x45\xdf\xa3") || !bytes.windows(5).any(|w| w == b"V_VP8") {
            return Err("Invalid video output".into());
        }
        Self::segment(target, "video/webm", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_cut_has_only_the_selected_frame_and_is_independently_decodable() {
        if document_readers::ffmpeg().is_none() {
            return;
        }
        let mut t = Target::part(&Edition::new("local", "video.mp4", "1", "mp4"), "track:1");
        t.selectors.push(Selector::Time {
            track: "track:1".into(),
            start: 40,
            end: 80,
            rate: 1000,
        });
        let held = include_bytes!("../../../scenarios/fixtures/practice_audio/video-tone.mp4");
        let doc = document_readers::Source {
            owner: "local",
            address: "video.mp4",
            media_type: "video/mp4",
            body: "",
            bytes: held,
        }
        .read()
        .unwrap();
        let track = doc.parts.iter().find(|p| p.id == "track:1").unwrap();
        assert!(track.actions.contains("video"));
        let [
            Selector::Time {
                track: key,
                rate,
                end,
                ..
            },
        ] = track.selectors.as_slice()
        else {
            panic!("missing duration")
        };
        let (a, b) = crate::document_parts::media::ticks([40, 80], *rate, *end).unwrap();
        let mut pick = Target::part(&doc.edition, &track.id);
        pick.selectors = vec![Selector::Time {
            track: key.clone(),
            start: a,
            end: b,
            rate: *rate,
        }];
        assert!(doc.contains(&pick));
        let cut = Capture::video(pick, held, 1, 100000).unwrap();
        assert_eq!(cut.media_type, "video/webm");
        assert!(!cut.content.windows(5).any(|w| w == b"A_AAC"));
        assert!(!cut.content.windows(4).any(|w| w == b"ftyp"));
        let mut decode = process().unwrap();
        decode.args([
            "-f", "matroska", "-i", "pipe:0", "-map", "0:v:0", "-pix_fmt", "rgb24", "-f",
            "rawvideo", "pipe:1",
        ]);
        assert_eq!(
            run(decode, &cut.content, 100000).unwrap().len(),
            16 * 16 * 3
        );
        assert!(Capture::video(t.clone(), held, 2, 100000).is_err());
        assert!(Capture::video(t.clone(), held, 1, 6).is_err());
        assert!(Capture::video(t.clone(), b"playlist", 1, 100000).is_err());
        t.selectors = vec![Selector::Time {
            track: "track:1".into(),
            start: 145,
            end: 155,
            rate: 1000,
        }];
        assert!(Capture::video(t, held, 1, 100000).is_err());
    }
}
