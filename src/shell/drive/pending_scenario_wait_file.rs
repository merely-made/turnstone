use super::*;

impl PendingScenarioWait {
    // Keep the presentation watchdog alive while an outside observer (e.g.
    // VoiceOver) reads the frame. A populated file ends the hold immediately.
    pub(in super::super) fn defer_frame(&self, elapsed: std::time::Duration) -> bool {
        matches!(&self.condition, WaitCondition::File(path)
            if elapsed < std::time::Duration::from_secs(1) && !Self::file_ready(path))
    }

    fn file_ready(path: &std::path::Path) -> bool {
        std::fs::metadata(path).is_ok_and(|meta| meta.len() > 0)
    }

    pub(in super::super) fn file(path: std::path::PathBuf, frames: u32) -> Self {
        Self {
            condition: WaitCondition::File(path),
            remaining: frames.max(1),
        }
    }

    pub(in super::super) fn status(substring: String, frames: u32) -> Self {
        Self {
            condition: WaitCondition::Status(substring),
            remaining: frames.max(1),
        }
    }

    pub(in super::super) fn poll(&mut self, status: &[String]) -> Result<bool, String> {
        let ready = match &self.condition {
            WaitCondition::File(path) => Self::file_ready(path),
            WaitCondition::Status(substring) => status.iter().any(|line| line.contains(substring)),
        };
        if ready {
            return Ok(true);
        }
        if self.remaining == 0 {
            return Err(match &self.condition {
                WaitCondition::File(path) => {
                    format!("wait-file '{}': still missing or empty", path.display())
                },
                WaitCondition::Status(substring) => {
                    format!("wait-status '{substring}': place status is {status:?}")
                },
            });
        }
        self.remaining -= 1;
        Ok(false)
    }
}
