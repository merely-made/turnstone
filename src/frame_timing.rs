use std::time::Duration;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FrameTimings {
    pub suggestions: Duration,
    pub suggestion_runs: u32,
    pub suggestion_refits: u32,
    pub chrome_sync: Duration,
    pub chrome_scene: Duration,
    pub chrome_syncs: u32,
    pub pane_scenes: Duration,
    pub raster: Duration,
    pub surface_raster: SurfaceRasterSplit,
    pub compose: Duration,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceRaster {
    pub rasterized: u32,
    pub dirty_tiles: usize,
}

impl SurfaceRaster {
    fn note(&mut self, dirty: usize) {
        self.rasterized += 1;
        self.dirty_tiles += dirty;
    }

    fn add(&mut self, other: Self) {
        self.rasterized += other.rasterized;
        self.dirty_tiles += other.dirty_tiles;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceRasterSplit {
    pub graph: SurfaceRaster,
    pub content: SurfaceRaster,
    pub pane: SurfaceRaster,
    pub divider: SurfaceRaster,
    pub frame: SurfaceRaster,
    pub chrome: SurfaceRaster,
}

impl SurfaceRasterSplit {
    pub fn note(&mut self, kind: crate::surface::SurfaceKind, dirty: usize) {
        self.bucket(kind).note(dirty);
    }

    fn bucket(&mut self, kind: crate::surface::SurfaceKind) -> &mut SurfaceRaster {
        use crate::surface::SurfaceKind;
        match kind {
            SurfaceKind::Graph(_) => &mut self.graph,
            SurfaceKind::Content(_) => &mut self.content,
            SurfaceKind::Pane(_) => &mut self.pane,
            SurfaceKind::Divider(_) => &mut self.divider,
            SurfaceKind::Frame => &mut self.frame,
            SurfaceKind::FloatFrame(_) => &mut self.frame,
            SurfaceKind::Chrome => &mut self.chrome,
        }
    }

    pub fn totals(&self) -> SurfaceRaster {
        let mut total = SurfaceRaster::default();
        for class in [
            self.graph,
            self.content,
            self.pane,
            self.divider,
            self.frame,
            self.chrome,
        ] {
            total.add(class);
        }
        total
    }

    fn add(&mut self, other: Self) {
        self.graph.add(other.graph);
        self.content.add(other.content);
        self.pane.add(other.pane);
        self.divider.add(other.divider);
        self.frame.add(other.frame);
        self.chrome.add(other.chrome);
    }
}

impl FrameTimings {
    pub(crate) fn absorb(&mut self, other: Self) {
        self.suggestions += other.suggestions;
        self.suggestion_runs += other.suggestion_runs;
        self.suggestion_refits += other.suggestion_refits;
        self.chrome_sync += other.chrome_sync;
        self.chrome_scene += other.chrome_scene;
        self.chrome_syncs += other.chrome_syncs;
        self.pane_scenes += other.pane_scenes;
        self.raster += other.raster;
        self.compose += other.compose;
        self.surface_raster.add(other.surface_raster);
    }

    pub fn note_suggestions(&mut self, elapsed: Duration, refit: bool) {
        self.suggestions += elapsed;
        self.suggestion_runs += 1;
        if refit {
            self.suggestion_refits += 1;
        }
    }

    pub fn note_surface_raster(&mut self, split: SurfaceRasterSplit) {
        self.surface_raster.add(split);
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

pub fn ms(duration: Duration) -> f32 {
    duration.as_secs_f32() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestion_runs_and_refits_count_separately() {
        let mut timings = FrameTimings::default();
        timings.note_suggestions(Duration::from_millis(3), false);
        timings.note_suggestions(Duration::from_millis(5), true);

        assert_eq!(timings.suggestion_runs, 2);
        assert_eq!(timings.suggestion_refits, 1);
        assert_eq!(timings.suggestions, Duration::from_millis(8));
    }

    #[test]
    fn reset_clears_between_frame_accumulation() {
        let mut timings = FrameTimings::default();
        timings.note_suggestions(Duration::from_millis(4), true);
        timings.raster = Duration::from_millis(9);
        timings
            .surface_raster
            .note(crate::surface::SurfaceKind::Chrome, 234);

        timings.reset();

        assert_eq!(timings, FrameTimings::default());
    }

    #[test]
    fn raster_totals_are_derived_from_the_split() {
        use crate::panes::PaneId;
        use crate::surface::SurfaceKind;

        let mut split = SurfaceRasterSplit::default();
        split.note(SurfaceKind::Chrome, 3);
        split.note(SurfaceKind::Graph(PaneId(1)), 40);
        split.note(SurfaceKind::Graph(PaneId(1)), 2);

        assert_eq!(split.chrome.rasterized, 1);
        assert_eq!(split.chrome.dirty_tiles, 3);
        assert_eq!(split.graph.rasterized, 2);
        assert_eq!(split.graph.dirty_tiles, 42);

        assert_eq!(split.pane, SurfaceRaster::default());

        let totals = split.totals();
        assert_eq!(totals.rasterized, 3);
        assert_eq!(totals.dirty_tiles, 45);
    }

    #[test]
    fn ms_reports_the_frame_log_unit() {
        assert!((ms(Duration::from_micros(1500)) - 1.5).abs() < f32::EPSILON);
    }
}
