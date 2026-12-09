// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use cambium::{button, el};
use mere_view::ViewStatus;

use super::{GraphView, State, actions, coop, history, kept};

pub(super) fn view(state: &State) -> GraphView {
    let toolbar = matches!(state.model.status, ViewStatus::Ready).then(|| {
        let buttons: Vec<GraphView> = if state.kept.open || state.actions.open {
            vec![Box::new(button(
                "Back to resident graph",
                |state: &mut State, _| {
                    if state.kept.open {
                        state.toggle_kept();
                    } else if state.requested == state.completed {
                        let offers = state.actions.offers.take();
                        state.actions = actions::Panel::default();
                        state.actions.offers = offers;
                    }
                },
            ))]
        } else if state.history.is_pinned() {
            history::toolbar(state)
        } else {
            let mut buttons: Vec<GraphView> = Vec::new();
            if state.history.reading.revision.is_some() {
                buttons.push(Box::new(button("Graph history", |state: &mut State, _| {
                    state.history.toggle()
                })));
            }
            buttons.push(Box::new(button("Kept pages", |state: &mut State, _| {
                state.toggle_kept()
            })));
            buttons.push(coop::toggle_button(state));
            if state.actions.has_offers() {
                buttons.push(Box::new(button(
                    "Record actions",
                    |state: &mut State, _| {
                        state.actions.open = true;
                    },
                )));
            }
            buttons
        };
        el("nav", buttons).attr("class", "resident-graph-toolbar")
    });
    let observation = coop::observation(state);
    if state.kept.open || state.actions.open {
        let part = if state.kept.open {
            kept::view(state)
        } else {
            actions::view(state)
        };
        return Box::new(
            el("div", (toolbar, part))
                .attr("class", "resident-graph")
                .attr("data-coop-observation", observation),
        );
    }
    let graph = mere_view::mere_view(
        state.mere_view(),
        |state: &mut State, event| {
            state
                .view
                .apply_and_lay_out(event, &state.model, state.size.0, state.size.1)
        },
        State::request,
    );
    // The focused record is read in Inspect, which follows this pane's
    // published record (synthesis D1, D7); the graph keeps the pane's height.
    let coop = (!state.history.is_pinned() && state.coop.is_open()).then(|| coop::view(state));
    let history = state.history.is_open().then(|| history::view(state));
    Box::new(
        el::<_, State, ()>("div", (toolbar, history, graph, coop))
            .attr("class", "resident-graph")
            .attr("data-coop-observation", observation),
    )
}
