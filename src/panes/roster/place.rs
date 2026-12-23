use cambium::{GridFocus, GridSpec, Key, KeyEvent, NamedKey};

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

    pub(super) fn grid_focus(&self) -> GridFocus {
        let focus = self.place().focus;
        GridFocus {
            requested: focus.requested && self.shown == self.tabs.selected,
            ..focus
        }
    }

    pub(super) fn settle(&mut self, generation: u64) {
        if self.shown != self.tabs.selected || self.rows.generation() != generation {
            self.shown = self.tabs.selected;
            for place in &mut self.places {
                place.focus.requested = false;
            }
        }
        let (rows, end) = (self.row_count(), self.max_scroll());
        if let Some(place) = self.places.get_mut(self.tabs.selected) {
            place.scroll = place.scroll.clamp(0.0, end);
            place.focus.row = place
                .focus
                .row
                .and_then(|row| Some(row.min(rows.checked_sub(1)?)));
        }
    }

    pub(crate) fn scroll_by(&mut self, dy: f32) {
        if self.tabs.selected == TABLE_TAB {
            if let Some(table) = &mut self.projection.table {
                table.scroll_by(dy);
            }
            return;
        }
        let (rows, body, end) = (self.row_count(), self.body_height(), self.max_scroll());
        let Some(place) = self.places.get_mut(self.tabs.selected) else {
            return;
        };
        place.scroll = (place.scroll + dy).clamp(0.0, end);
        place.focus.requested = false;
        let drawn = rows_spec().window(rows, body, place.scroll).range();
        if let Some(row) = place.focus.row.filter(|row| !drawn.contains(row)) {
            let first = (place.scroll / ROW_HEIGHT).ceil() as usize;
            let last = ((place.scroll + body) / ROW_HEIGHT).floor() as usize;
            place.focus.row = Some(row.clamp(first, last.saturating_sub(1).max(first)));
        }
    }

    pub(super) fn focus_cell(&mut self, row: Option<usize>, col: usize) {
        let (body, end) = (self.body_height(), self.max_scroll());
        let Some(place) = self.places.get_mut(self.tabs.selected) else {
            return;
        };
        place.focus = GridFocus {
            row,
            col,
            requested: true,
        };
        if let Some(row) = row {
            let top = row as f32 * ROW_HEIGHT;
            let lowest = top + ROW_HEIGHT - body;
            place.scroll = place.scroll.min(top).max(lowest).clamp(0.0, end);
        }
    }

    pub(super) fn move_focus(&mut self, columns: usize, event: &KeyEvent) {
        let focus = self.place().focus;
        let page = ((self.body_height() / ROW_HEIGHT).round() as usize).max(1);
        let size = (self.row_count(), columns);
        if let Some((row, col)) = step(focus, &event.key, event.mods.ctrl, size, page) {
            self.focus_cell(row, col);
            event.prevent_default();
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

fn step(
    focus: GridFocus,
    key: &Key,
    control: bool,
    (rows, columns): (usize, usize),
    page: usize,
) -> Option<(Option<usize>, usize)> {
    let Key::Named(key) = key else {
        return None;
    };
    let GridFocus { row, col, .. } = focus;
    let last_row = rows.checked_sub(1);
    let last_col = columns.saturating_sub(1);
    let down = |by: usize| Some(row.map_or(by - 1, |row| row + by).min(last_row?));
    Some(match key {
        NamedKey::ArrowLeft => (row, col.saturating_sub(1)),
        NamedKey::ArrowRight => (row, (col + 1).min(last_col)),
        NamedKey::ArrowUp => (row.and_then(|row| row.checked_sub(1)), col),
        NamedKey::ArrowDown => (down(1), col),
        NamedKey::PageUp => (row.map(|row| row.saturating_sub(page)), col),
        NamedKey::PageDown => (down(page), col),
        NamedKey::Home if control => (None, 0),
        NamedKey::End if control => (last_row, last_col),
        NamedKey::Home => (row, 0),
        NamedKey::End => (row, last_col),
        _ => return None,
    })
}
