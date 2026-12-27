use super::Shell;
use crate::panes::{PaneId, PaneKindId, kind};

impl Shell {
    pub(super) fn service_audio(&mut self, now: std::time::Instant) {
        if self.audio.deadline(now).is_some_and(|due| now >= due) {
            self.audio
                .service(&mut self.app.redshank, now, crate::denizen::now_ms());
        }
    }

    pub(super) fn poll_recorders(&mut self) {
        if self
            .renderers
            .contributed
            .poll_kind(&PaneKindId::new(kind::HOCKET))
        {
            self.request_redraw();
        }
    }

    /// Keep the live recorder mounted until its project can be closed. Reveal
    /// a hidden pane so that the preservation choices can actually be used.
    pub(super) fn can_close_recorders(&mut self, includes: impl Fn(PaneId, usize) -> bool) -> bool {
        let blocked = self.renderers.contributed.iter().find_map(|(id, pane)| {
            (includes(id, self.app.pane_window_slot(id)) && !self.audio.request_close(pane))
                .then_some(id)
        });
        let Some(id) = blocked else { return true };
        self.app.reveal_pane(id);
        self.renderers
            .contributed
            .poll_kind(&PaneKindId::new(kind::HOCKET));
        self.request_redraw();
        false
    }
}
