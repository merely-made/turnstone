use super::*;

impl Default for RedshankHost {
    fn default() -> Self {
        Self {
            model: RedshankModel::default(),
            store: None,
            #[cfg(feature = "audio")]
            graph: Default::default(),
            #[cfg(feature = "audio")]
            mount: Default::default(),
            runtime: OnceLock::new(),
            playback_wake: None,
            retained_voice: Arc::default(),
            fetch: None,
            output: Output::Silent,
            token: 0,
            control_generation: uuid::Uuid::new_v4(),
            selected: None,
            resumed_from_ms: None,
            anchors: BTreeMap::new(),
            capture_generations: BTreeMap::new(),
            next_note: 0,
            pending_note_open: None,
            pending_note_seek: None,
            next_note_seek: 0,
            hold_progress: false,
            span_stop_ms: None,
            note_warning: None,
        }
    }
}
