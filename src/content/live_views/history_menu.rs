//! Jump to a page without loading the intervening documents. The showing
//! retains the old cursor until its own producer commits the requested URL.
use super::*;
use crate::content::SurfaceTraversal;
use crate::panes::named::history::menu::Direction;

impl App {
    pub(crate) fn history_addresses(&self, view: Uuid, direction: Direction) -> Vec<String> {
        let addresses = |p: &NodeHistoryProjection| match direction {
            Direction::Back => p
                .entries
                .iter()
                .take(p.current_index)
                .rev()
                .cloned()
                .collect(),
            Direction::Forward => p
                .entries
                .iter()
                .skip(p.current_index + 1)
                .cloned()
                .collect(),
        };
        if let Some(page) = self.reading.pages.owners.get(&view) {
            return addresses(page.projection(view));
        }
        self.graph_runtimes
            .graph_containing_member(view)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .and_then(|canvas| {
                let (key, _) = canvas.graph().get_node_by_id(view)?;
                Some(addresses(&canvas.graph().node_history_projection(key)))
            })
            .unwrap_or_default()
    }

    pub(crate) fn jump_page(
        &mut self,
        view: Uuid,
        direction: Direction,
        distance: usize,
    ) -> Vec<Effect> {
        let back = !direction.forward();
        if !self.node_uses_web_surface(view) {
            return self.step_page_by(view, back, distance);
        }
        if distance == 1 {
            return if self.reading.pages.contains(view) {
                self.live_step(view, back)
            } else if direction.forward() {
                self.nav_forward()
            } else {
                self.nav_back()
            };
        }
        self.ensure_live_origin(view);
        let Some(page) = self.reading.pages.owners.get_mut(&view) else {
            return vec![Effect::Redraw];
        };
        let Some((from, target)) = page.step_by(view, back, distance) else {
            return vec![Effect::Redraw];
        };
        if !crate::shell::web_link(&target) || self.content.surface_traversal_pending(view) {
            return vec![Effect::Redraw];
        }
        let step = SurfaceTraversal {
            distance,
            from,
            target: target.clone(),
            back,
            request: None,
        };
        if step.from == step.target {
            page.commit(view, &target, page.current, Some(step));
            return vec![Effect::SaveReadingPreferences, Effect::Redraw];
        }
        self.content.surface_traversals.insert(view, step);
        self.send_live_control(view, ContentControl::Navigate(target))
    }
}
