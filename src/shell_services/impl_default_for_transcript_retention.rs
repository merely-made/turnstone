use super::*;

impl Default for TranscriptRetention {
    fn default() -> Self {
        Self { max_entries: 200 }
    }
}
