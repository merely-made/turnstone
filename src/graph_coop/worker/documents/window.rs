use super::*;
use chirograph::document::Part;

pub(super) struct Window {
    offset: usize,
    limit: usize,
    matches: Option<Vec<usize>>,
}
impl Default for Window {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: 12,
            matches: None,
        }
    }
}

impl DocumentPanel {
    pub fn visible<'a>(&self, key: Key, body: &'a Selection) -> Vec<&'a Part> {
        let parts = &body.reading.parts;
        let Some(window) = self.windows.get(&key) else {
            return parts.iter().take(Window::default().limit).collect();
        };
        if let Some(indices) = &window.matches {
            indices
                .iter()
                .skip(window.offset)
                .take(window.limit)
                .filter_map(|i| parts.get(*i))
                .collect()
        } else {
            parts
                .iter()
                .skip(window.offset)
                .take(window.limit)
                .collect()
        }
    }
    pub fn paging(&self, key: Key, total: usize) -> (usize, usize, usize) {
        let default = Window::default();
        let w = self.windows.get(&key).unwrap_or(&default);
        let count = w.matches.as_ref().map_or(total, Vec::len);
        (w.offset, w.offset.saturating_add(w.limit).min(count), count)
    }
    pub fn page(&mut self, key: Key, forward: bool) {
        let w = self.windows.entry(key).or_default();
        w.offset = if forward {
            w.offset.saturating_add(w.limit)
        } else {
            w.offset.saturating_sub(w.limit)
        };
        self.redraw_local();
    }
    pub fn find(&mut self, key: Key, query: &str, page: &str) -> Result<(), String> {
        let body = self.open.get(&key).ok_or("Reading closed")?;
        let w = self.windows.entry(key).or_default();
        if !page.trim().is_empty() {
            w.limit = page
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Use a positive number of parts")?;
        }
        let term = query.trim().to_lowercase();
        w.offset = 0;
        w.matches = (!term.is_empty()).then(|| {
            body.reading
                .parts
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    (p.label.to_lowercase().contains(&term)
                        || p.kind.to_lowercase().contains(&term)
                        || p.roles
                            .iter()
                            .any(|role| role.name.to_lowercase().contains(&term))
                        || p.text
                            .as_ref()
                            .is_some_and(|t| t.to_lowercase().contains(&term)))
                    .then_some(i)
                })
                .collect()
        });
        self.redraw_local();
        Ok(())
    }
    pub fn collapse(&mut self, key: Key) {
        self.open.remove(&key);
        self.windows.remove(&key);
        self.range = self.range.take().filter(|a| a.key != key);
        self.first = self.first.take().filter(|a| a.key != key);
        self.redraw_local();
    }
    pub(super) fn reveal_point(&mut self, target: &Anchor) {
        let Some(body) = self.open.get(&target.key) else {
            return;
        };
        let Some(i) = body
            .reading
            .parts
            .iter()
            .position(|p| p.id == target.target.part)
        else {
            return;
        };
        let window = self.windows.entry(target.key).or_default();
        window.matches = None;
        window.offset = (i / window.limit) * window.limit;
    }
}
