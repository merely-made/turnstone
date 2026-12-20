use super::*;

impl Shell {
    pub(super) fn wait_frames(
        &mut self,
        frames: u32,
        mut condition: impl FnMut(&Shell) -> bool,
    ) -> bool {
        let attempts = frames.max(1);
        for attempt in 0..attempts {
            self.drain_fetch_updates();
            self.pump_research();
            self.poll_saved_reader_quotes();
            #[cfg(feature = "authoring")]
            self.finish_reader_note_jump();
            self.drain_research_worker_updates();
            while let Ok(update) = self.trail_rx.try_recv() {
                let effects = self.app.apply_update(update);
                self.run_effects(effects);
            }
            while let Ok(update) = self.place_rx.try_recv() {
                let effects = self.app.apply_update(update);
                self.run_effects(effects);
            }
            let _ = self.pump_visible_documents();
            self.refresh_knot_documents();
            if condition(self) {
                return true;
            }
            if attempt + 1 < attempts {
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        }
        false
    }
}
