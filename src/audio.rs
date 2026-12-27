//! Turnstone opens one output on demand. The UI thread services the mounted
//! players, including while there are no window or decoder events.
use std::cell::OnceCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::contributed_surface::{ContributedSurfacePane, SurfaceProviderRegistry};
use crate::hocket::Recorders;
use crate::redshank_host::RedshankHost;
use audio_runtime::{AudioHost, RuntimeConfig};

#[cfg(test)]
mod tests;

#[derive(Clone)]
pub(crate) struct OutputGraph {
    host: Rc<OnceCell<AudioHost>>,
    connect: fn(RuntimeConfig) -> Result<AudioHost, audio_runtime::RuntimeError>,
}

impl Default for OutputGraph {
    fn default() -> Self {
        Self {
            host: Rc::default(),
            connect: AudioHost::open,
        }
    }
}

impl OutputGraph {
    /// Only explicit media demand can open or reopen a device. In particular,
    /// opening an episode must never request microphone access.
    pub(crate) fn open(&self) -> Result<AudioHost, String> {
        let config = RuntimeConfig::default();
        if let Some(host) = self.host.get() {
            if host.sample_rate().is_none() {
                host.reopen(config).map_err(|error| error.to_string())?;
            }
            return Ok(host.clone());
        }
        let host = (self.connect)(config).map_err(|error| error.to_string())?;
        Ok(self.host.get_or_init(|| host).clone())
    }

    #[cfg(test)]
    pub(crate) fn offline() -> Self {
        Self {
            connect: |config| AudioHost::offline(config.graph, 48_000, 0, 2),
            ..Self::default()
        }
    }
}

pub(crate) struct Audio {
    graph: OutputGraph,
    recorders: Recorders,
    last: Option<Instant>,
}

impl Audio {
    pub(crate) fn install(
        player: &RedshankHost,
        providers: &mut SurfaceProviderRegistry,
        wake: armillary::Wake,
    ) -> Self {
        let graph = player.graph.clone();
        let recorders = Recorders::new(graph.clone(), wake);
        providers
            .register_provider(recorders.clone())
            .expect("unique Hocket recorder");
        Self {
            graph,
            recorders,
            last: None,
        }
    }

    pub(crate) fn request_close(&self, pane: &ContributedSurfacePane) -> bool {
        self.recorders.request_close(pane)
    }

    pub(crate) fn has_recorder(&self) -> bool {
        self.recorders.active()
    }

    fn active(&self) -> bool {
        self.recorders.active()
            || self
                .graph
                .host
                .get()
                .is_some_and(|host| host.sample_rate().is_some())
    }

    pub(crate) fn deadline(&self, now: Instant) -> Option<Instant> {
        // This is a graph control deadline. An idle browser's document poll
        // interval can be as long as a minute.
        self.active().then(|| {
            self.last
                .map_or(now, |last| last + Duration::from_millis(10))
        })
    }

    pub(crate) fn service(&mut self, player: &mut RedshankHost, now: Instant, now_ms: u64) {
        let Some(host) = self.graph.host.get() else {
            return;
        };
        let delta = self
            .last
            .replace(now)
            .map_or(0., |last| now.duration_since(last).as_secs_f32());
        let mut serviced = false;
        if host.sample_rate().is_some() {
            let result = host.service_with(|health| {
                player.tick_mount();
                self.recorders.tick(Some(health), now_ms, delta);
                serviced = true;
            });
            if let Err(error) = result {
                tracing::warn!(%error, "Turnstone audio update failed");
                host.close();
            }
        }
        // A lost stream skips the callback. Retire the old writer, but keep
        // project work and availability reporting alive while disconnected.
        if host.sample_rate().is_none() {
            player.retire_mount();
            if !serviced {
                self.recorders.tick(None, now_ms, delta);
            }
        }
        self.recorders.poll_projects();
        if !self.recorders.active() && player.runtime().is_none() {
            host.close();
            self.last = None;
        }
    }
}
