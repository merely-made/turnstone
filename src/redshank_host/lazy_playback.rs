use super::*;

impl RedshankHost {
    pub fn set_wake(&mut self, wake: armillary::Wake) {
        if let Some(runtime) = self.runtime() {
            runtime.set_wake(wake.clone());
        }
        self.playback_wake = Some(wake);
    }

    pub(super) fn ensure_runtime(&self) -> Option<&PlaybackRuntime> {
        if let Some(runtime) = self.runtime() {
            return Some(runtime);
        }
        if self.output != Output::Device {
            return None;
        }
        #[cfg(not(feature = "audio"))]
        return None;
        #[cfg(feature = "audio")]
        {
            let fetch = self.fetch.as_ref()?;
            let held = self.retained_voice.clone();
            let blobs: redshank_playback::HostBlobReader = Arc::new(move |id| {
                let mut held = held
                    .lock()
                    .map_err(|_| "Retained voice buffer unavailable")?;
                if held.as_ref().is_none_or(|(expected, _)| expected != id) {
                    return Err("Retained voice body is not admitted".into());
                }
                Ok(held.take().expect("checked").1)
            });
            let (runtime, mount) = self
                .graph
                .open()
                .and_then(|host| {
                    PlaybackRuntime::mount(&host, fetch.clone(), Some(blobs))
                        .map_err(|e| e.to_string())
                })
                .inspect_err(|error| {
                    tracing::warn!(%error, "Redshank could not mount on Turnstone's output");
                })
                .ok()?;
            let _ = runtime.command(PlaybackCommand::SetRate(
                self.model.settings.playback_rate_percent,
            ));
            let _ = runtime.command(PlaybackCommand::SetVolume(
                self.model.settings.volume_percent,
            ));
            if let Some(wake) = &self.playback_wake {
                runtime.set_wake(wake.clone());
            }
            self.mount.set(mount).ok()?;
            Some(self.runtime.get_or_init(|| runtime))
        }
    }

    #[cfg(feature = "audio")]
    pub(crate) fn tick_mount(&mut self) {
        if let Some(mount) = self.mount.get_mut()
            && let Err(error) = mount.tick()
        {
            tracing::warn!(%error, "Redshank playback mount stopped");
            self.retire_mount();
        }
    }

    #[cfg(feature = "audio")]
    pub(crate) fn retire_mount(&mut self) {
        self.mount.take();
        self.runtime.take();
        if let Ok(mut voice) = self.retained_voice.lock() {
            voice.take();
        }
    }
}
