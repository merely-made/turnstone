use cambium::{GridFocus, GridSpec};

use super::{RosterState, TABLE_TAB};

const ROW_HEIGHT: f32 = 26.0;
const HEADER_HEIGHT: f32 = 28.0;

#[derive(Clone, Copy, Default)]
pub(super) struct Place {
    pub(super) scroll: f32,
    pub(super) focus: GridFocus,
}

#[derive(Clone, Copy)]
pub(super) struct Around {
    rows: f32,
    table: f32,
}

impl Default for Around {
    fn default() -> Self {
        let strip = cambium::ShellMetrics::DOCUMENT_ROW_HEIGHT;
        Self {
            rows: strip + HEADER_HEIGHT,
            table: 140.0,
        }
    }
}

impl<B> RosterState<B> {
    pub(super) fn body_height(&self) -> f32 {
        let around = if self.tabs.selected == TABLE_TAB {
            self.around.table
        } else {
            self.around.rows
        };
        (self.viewport_h - around).max(0.0)
    }

    pub(crate) fn fit(&mut self, content_height: f32) {
        if let Some(around) = self.measured_around(content_height) {
            if self.tabs.selected == TABLE_TAB {
                self.around.table = around;
            } else {
                self.around.rows = around;
            }
        }
    }

    pub(crate) fn fits(&self, content_height: f32) -> bool {
        let held = if self.tabs.selected == TABLE_TAB {
            self.around.table
        } else {
            self.around.rows
        };
        self.measured_around(content_height)
            .is_none_or(|around| (around - held).abs() < 0.5)
    }

    fn measured_around(&self, content_height: f32) -> Option<f32> {
        let body = if self.tabs.selected == TABLE_TAB {
            self.projection.table.as_ref()?.body_height()
        } else {
            self.holds_rows().then(|| self.body_height())?
        };
        Some((content_height - body).max(0.0))
    }

    pub(crate) fn overflow(&self) -> Option<(f32, f32)> {
        if self.tabs.selected == TABLE_TAB {
            let table = self.projection.table.as_ref()?;
            return Some((table.scroll, table.max_scroll()));
        }
        self.holds_rows()
            .then(|| (self.place().scroll, self.max_scroll()))
    }

    pub(crate) fn row_count(&self) -> usize {
        self.row_tab()
            .and_then(|tab| self.rows.count(tab))
            .unwrap_or(0)
    }

    fn holds_rows(&self) -> bool {
        self.tabs.selected != TABLE_TAB && (self.tabs.selected == 0 || self.row_count() > 0)
    }

    pub(super) fn place(&self) -> Place {
        self.places
            .get(self.tabs.selected)
            .copied()
            .unwrap_or_default()
    }

    fn max_scroll(&self) -> f32 {
        rows_spec().max_scroll(self.row_count(), self.body_height())
    }

    pub(super) fn settle(&mut self) {
        let end = self.max_scroll();
        if let Some(place) = self.places.get_mut(self.tabs.selected) {
            place.scroll = place.scroll.clamp(0.0, end);
        }
    }

    pub(crate) fn scroll_by(&mut self, dy: f32) {
        if self.tabs.selected == TABLE_TAB {
            if let Some(table) = &mut self.projection.table {
                table.scroll_by(dy);
            }
            return;
        }
        let end = self.max_scroll();
        if let Some(place) = self.places.get_mut(self.tabs.selected) {
            place.scroll = (place.scroll + dy).clamp(0.0, end);
        }
    }

    /// Someone went to a cell, which has to be in sight then.
    pub(super) fn follow(&mut self, at: GridFocus) {
        let (body, end) = (self.body_height(), self.max_scroll());
        let Some(place) = self.places.get_mut(self.tabs.selected) else {
            return;
        };
        place.focus = at;
        if let Some(row) = at.row {
            let shown = rows_spec().scroll_to_show(row, body, place.scroll);
            place.scroll = shown.clamp(0.0, end);
        }
    }
}

pub(super) fn rows_spec() -> GridSpec {
    GridSpec {
        columns: Vec::new(),
        row_height: ROW_HEIGHT,
        header_height: HEADER_HEIGHT,
        overscan: 4,
    }
}
