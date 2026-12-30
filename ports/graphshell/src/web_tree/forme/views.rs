use super::*;
use crate::web_tree::{reading, scope_navigation};

impl TreePage {
    pub(in crate::web_tree) fn reading_graph(&self) -> Option<turnstone::panes::GraphId> {
        let session = self.forme.as_ref()?.model().document.graph_id;
        let product = self.product.as_ref()?;
        if self.shared.remote_is_shown()
            || product.session.parse::<Uuid>().ok()? != session
            || product.actual_session().is_some_and(|id| id != session)
        {
            return None;
        }
        Some(turnstone::panes::GraphId::from_uuid(session))
    }

    pub(in crate::web_tree) fn current_page(&self) -> Option<Uuid> {
        self.reading_graph()?;
        let pane = self.forme.as_ref()?;
        pane.stage
            .record
            .layout
            .pane_for_kind(turnstone::panes::kind::WORKBENCH)?;
        let layout = pane.current();
        let view = layout.preferences.focused_reading?;
        layout
            .members()
            .contains(&view)
            .then(|| layout.document_for_view(view))
    }
}

pub(in crate::web_tree) fn document(page: &TreePage, view: Uuid) -> Uuid {
    page.forme
        .as_ref()
        .map_or(view, |p| p.current().document_for_view(view))
}

pub(in crate::web_tree) fn documents(model: &FormeWorkspace) -> std::collections::BTreeSet<Uuid> {
    model
        .members()
        .into_iter()
        .map(|view| model.document_for_view(view))
        .collect()
}

fn record_focus(page: &mut TreePage) {
    if let Some(view) = page
        .forme
        .as_ref()
        .and_then(|p| p.model().preferences.focused_reading)
    {
        scope_navigation::record_reading(page, view);
    }
}

pub(in crate::web_tree) fn activate_view(page: &mut TreePage, member: Uuid) {
    let Some(tile) = page
        .forme
        .as_ref()
        .filter(|p| p.available() && p.model().members().contains(&member))
        .and_then(|p| p.model().tile_for_member(member))
    else {
        return;
    };
    scope_navigation::capture_origin(page);
    tile_event(page, TileEvent::Activated(tile));
}

pub(in crate::web_tree) fn duplicate_control(page: &TreePage) -> Child {
    let source = page
        .forme
        .as_ref()
        .filter(|p| p.available() && !p.backend.is_read_only())
        .and_then(|p| p.current().preferences.focused_reading);
    cambium::shell_control(
        "Duplicate view",
        "Duplicate view",
        cambium::ShellControl {
            disabled: source.is_none(),
            ..Default::default()
        },
        move |page: &mut TreePage, _| {
            let Some(source) = source else { return };
            if !page.forme.as_ref().is_some_and(|p| {
                p.available() && p.model().preferences.focused_reading == Some(source)
            }) {
                return;
            }
            page.instrument.panes_open = false;
            scope_navigation::capture_origin(page);
            let (anchors, trail) = reading::capture_progress(page);
            let scope = scope_navigation::copy_scope(page);
            edit(page, None, true, move |workspace, graph| {
                workspace.preferences.reading_anchors = anchors;
                workspace.preferences.reading_trail = trail;
                workspace.preferences.scope_navigation = scope;
                workspace.duplicate_view(source, graph).map(|_| ())
            });
            if let Some(pane) = &mut page.forme {
                if pane.model().preferences.focused_reading == Some(source) {
                    page.instrument.panes_open = true;
                    return;
                }
                pane.show_reading(true);
            }
            scope_navigation::adopt_reading_scope(page);
        },
    )
}

pub(in crate::web_tree) fn open_selected(page: &mut TreePage) {
    let selected = page.shared.canvas.borrow().selected_members();
    if selected.is_empty() {
        if let Some(pane) = &mut page.forme {
            pane.status = "Select a node to open it in the workbench".into();
        }
        return;
    }
    open_documents(page, selected, false);
}

pub(in crate::web_tree) fn open_retained(page: &mut TreePage, member: Uuid) {
    open_documents(page, vec![member], false);
}

pub(in crate::web_tree) fn read_related(page: &mut TreePage, member: Uuid) {
    open_documents(page, vec![member], true);
}

fn open_documents(page: &mut TreePage, members: Vec<Uuid>, stack: bool) {
    let tiles = members
        .into_iter()
        .filter_map(|view| {
            let member = document(page, view);
            (!crate::web_tree::comms_pane::open_correspondent(page, member)).then_some(member)
        })
        .collect::<Vec<_>>();
    if tiles.is_empty() || page.forme.as_ref().is_none_or(|pane| !pane.available()) {
        return;
    }
    scope_navigation::capture_origin(page);
    let (anchors, trail) = reading::capture_progress(page);
    let mut applied = false;
    edit(page, None, true, |workspace, graph| {
        workspace.preferences.reading_anchors = anchors;
        workspace.preferences.reading_trail = trail;
        for member in tiles {
            if stack {
                workspace.read(member, graph)?;
            } else {
                workspace.open(member, graph)?;
            }
        }
        applied = true;
        Ok(())
    });
    if applied {
        if let Some(pane) = &mut page.forme {
            pane.show_reading(true);
        }
        record_focus(page);
        page.shared.dirty.set(true);
    }
}

pub(in crate::web_tree) fn step_reading(page: &mut TreePage, view: Uuid, forward: bool) {
    page.step_reading_by(view, forward, 1);
}

impl TreePage {
    pub(in crate::web_tree) fn step_reading_by(
        &mut self,
        view: Uuid,
        forward: bool,
        distance: usize,
    ) {
        let page = self;
        let Some(pane) = page
            .forme
            .as_ref()
            .filter(|p| p.available() && p.model().members().contains(&view))
        else {
            return;
        };
        let Some(mut trail) = pane.model().preferences.trail_for_view(view).cloned() else {
            return;
        };
        let (mut anchors, active) = reading::capture_progress(page);
        if let Some(anchor) = anchors.get(&view) {
            trail.anchor_current(anchor.clone());
        }
        let Some(path) = (0..distance)
            .map(|_| trail.step(forward))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let Some(&destination) = path.last() else {
            return;
        };
        let anchor = trail.current_anchor().cloned();
        if let Some(anchor) = &anchor {
            anchors.insert(destination, anchor.clone());
        }
        let mut scope = scope_navigation::copy_scope(page);
        for member in path {
            if turnstone::panes::named::history::crossing(
                &scope,
                &pane.model().preferences.arrangement_crossings,
                forward,
            )
            .is_some()
                || !scope.destination(forward).is_some_and(|next| {
                    next.place.level == graphshell::scope_policy::ScopeLevel::Document
                        && next.place.focus == Some(member)
                        && next.place.graph == pane.model().document.graph_id
                })
            {
                break;
            }
            scope.step(forward);
        }
        if let Some(mut current) = scope.current().cloned() {
            current.place = current.place.reading(current.place.graph, destination);
            current.anchor = anchor.clone();
            scope.capture(current);
        }
        let mut moved = false;
        edit(page, None, true, |workspace, graph| {
            workspace.preferences.reading_anchors = anchors;
            workspace.preferences.reading_trail = active;
            workspace.open_view(destination, graph)?;
            workspace.preferences.reading_trail = trail;
            workspace.preferences.scope_navigation = scope;
            moved = true;
            Ok(())
        });
        if moved {
            scope_navigation::adopt_reading_scope(page);
            if let Some(anchor) = anchor {
                reading::restore_anchor(page, destination, anchor);
            }
        }
    }
}
