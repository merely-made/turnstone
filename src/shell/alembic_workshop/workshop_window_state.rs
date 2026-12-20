use super::*;

impl WorkshopWindow {
    pub(super) fn state(&self) -> Option<&SurfaceState> {
        self.host.s.runner.as_ref().map(|runner| runner.state())
    }

    pub(super) fn update(&mut self, f: impl FnOnce(&mut SurfaceState)) {
        if let Some(runner) = self.host.s.runner.as_mut() {
            runner.update(f);
            if let Some(native) = self.host.native_window() {
                native.request_redraw();
            }
        }
    }

    pub(super) fn status(&mut self, status: impl Into<String>, error: Option<String>) {
        let status = status.into();
        self.update(|state| {
            state.status = status;
            state.error = error;
        });
    }
}
