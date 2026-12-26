use sprigging::DialColors;

use super::Shell;
use crate::panes::PaneKindId;
use crate::zoom_dial::PANE_KIND;

impl Shell {
    /// Carries out what the open zoom dials asked for, then shows them the page as it now is.
    pub(super) fn serve_zoom_dial(&mut self) {
        self.app.follow_zoom_subject();
        for action in self.zoom_dial.clone().take_actions(&mut self.app) {
            self.act(action);
        }
        let kind = PaneKindId::new(PANE_KIND);
        if !self.renderers.contributed.shows(&kind) {
            return;
        }
        let (theme, _) = self.app.sheet_theme();
        self.zoom_dial.publish(
            self.app.zoom_reading(),
            DialColors {
                track: sprigging::ColorF {
                    a: theme.muted.a * 0.35,
                    ..theme.muted
                },
                stop: theme.muted,
                value: theme.accent,
                needle: theme.ink,
                applied: theme.ink,
            },
        );
        if self.renderers.contributed.poll_kind(&kind) {
            self.request_redraw();
        }
    }
}
