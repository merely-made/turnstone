use super::*;
use cambium::scope_navigation::{HistoryTarget, NodeActivation};
use graphshell::scope_policy::*;
use uuid::Uuid;
type Navigation = ScopeNavigation<tabard::ReadingAnchor>;
type Visit = ScopeVisit<tabard::ReadingAnchor>;
#[derive(Default)]
pub(super) struct State {
    history_menu: history_menu::HistoryMenu,
    owner: Option<Uuid>,
    navigation: Navigation,
    hint: Option<ScopeDirection>,
    pending: std::collections::VecDeque<ScopeCommand>,
    dirty: bool,
    restoring: bool,
    pub(super) activation: NodeActivation<(u64, Uuid)>,
    pub(super) gesture_epoch: u64,
    pub(super) pending_closes: std::collections::VecDeque<Uuid>,
}
pub(super) fn owner(page: &TreePage) -> Option<Uuid> {
    page.forme.as_ref().map(|p| p.model().document.graph_id)
}
pub(super) fn place(page: &TreePage) -> Option<ScopePlace<Uuid, Uuid>> {
    let graph = owner(page)?;
    let pane = page.forme.as_ref()?;
    let mut place = page
        .instrument
        .scope
        .navigation
        .current()
        .map(|v| v.place.clone())
        .filter(|p| p.graph == graph)
        .unwrap_or(ScopePlace {
            contexts: None,
            level: ScopeLevel::Graph,
            graph,
            root: None,
            focus: None,
        });
    if pane.stage.record.reading_active() {
        let focus = pane.current().preferences.focused_reading;
        if focus.is_none() {
            place = place.project(ScopeLevel::Graph, None, None);
            return Some(place);
        }
        if place.level != ScopeLevel::Document || place.focus != focus {
            place = place.reading(graph, focus.unwrap());
        }
    } else if place.level != ScopeLevel::Overmap {
        if place.level == ScopeLevel::Document {
            place = place.project(ScopeLevel::Graph, None, place.focus);
        }
        if let Some(focus) = page.shared.canvas.borrow().focused_member() {
            place.select(focus);
        }
    }
    Some(place)
}
pub(super) fn capture(page: &TreePage) -> Option<Visit> {
    let place = place(page)?;
    let camera = page.shared.canvas.borrow().camera();
    let anchor = place.focus.and_then(|member| {
        super::reading::capture_progress(page)
            .0
            .get(&member)
            .cloned()
    });
    Some(ScopeVisit {
        place,
        camera: Some(ScopeCamera {
            x: camera.offset.0,
            y: camera.offset.1,
            zoom: camera.zoom,
        }),
        anchor,
    })
}
pub(super) fn initialize(page: &mut TreePage) {
    let Some(graph) = owner(page) else {
        return;
    };
    if page.instrument.scope.owner != Some(graph) {
        let saved = page
            .forme
            .as_ref()
            .unwrap()
            .model()
            .preferences
            .scope_navigation
            .clone();
        page.instrument.scope = State {
            owner: Some(graph),
            navigation: saved,
            ..Default::default()
        };
        if let Some(mut visit) = page.instrument.scope.navigation.current().cloned() {
            if visit.place.level == ScopeLevel::Document {
                if let Some(anchor) = visit
                    .place
                    .focus
                    .and_then(|m| {
                        page.forme
                            .as_ref()
                            .and_then(|p| p.model().preferences.reading_anchors.get(&m))
                    })
                    .cloned()
                {
                    visit.anchor = Some(anchor);
                }
                page.instrument.scope.navigation.capture(visit.clone());
            }
            let restored_layout = page.forme.as_ref().and_then(|pane| {
                let key = pane.stage.key.as_ref()?;
                pane.model()
                    .preferences
                    .workspaces
                    .contains_key(key)
                    .then(|| pane.stage.record.clone())
            });
            if restored_layout.is_none() || (crossing(page, false).is_none() && crossing(page, true).is_none()) {
                page.instrument.scope.restoring = true;
                apply(page, &visit);
                page.instrument.scope.restoring = false;
            }
            if let (Some(layout), Some(pane)) = (restored_layout, &mut page.forme) {
                pane.stage.record = layout;
                pane.stage.dirty = false;
            }
        } else if let Some(visit) = capture(page) {
            page.instrument.scope.navigation.capture(visit);
        }
    }
}
pub(super) fn record_reading(page: &mut TreePage, member: Uuid) {
    if page.instrument.scope.restoring {
        return;
    }
    initialize(page);
    let Some(mut visit) = capture(page) else {
        return;
    };
    visit.place = page
        .instrument
        .scope
        .navigation
        .current()
        .map(|v| v.place.reading(visit.place.graph, member))
        .unwrap_or_else(|| visit.place.reading(visit.place.graph, member));
    visit.anchor = super::reading::capture_progress(page)
        .0
        .get(&member)
        .cloned();
    page.instrument.scope.navigation.visit(visit);
    page.instrument.scope.dirty = true;
}
pub(super) fn copy_scope(page: &TreePage) -> Navigation {
    page.instrument.scope.navigation.clone()
}

pub(super) fn adopt_reading_scope(page: &mut TreePage) {
    if let Some(pane) = &page.forme {
        page.instrument.scope.navigation = pane.model().preferences.scope_navigation.clone();
    }
}

pub(super) fn capture_origin(page: &mut TreePage) {
    if page.instrument.scope.restoring {
        return;
    }
    initialize(page);
    if let Some(visit) = capture(page) {
        page.instrument.scope.navigation.capture(visit);
    }
}
pub(super) fn retain_anchor(
    page: &mut TreePage,
    anchors: &std::collections::BTreeMap<Uuid, tabard::ReadingAnchor>,
) {
    let Some(mut visit) = page
        .instrument
        .scope
        .navigation
        .current()
        .cloned()
        .filter(|v| v.place.level == ScopeLevel::Document)
    else {
        return;
    };
    if let Some(anchor) = visit.place.focus.and_then(|m| anchors.get(&m)) {
        if visit.anchor.as_ref() != Some(anchor) {
            visit.anchor = Some(anchor.clone());
            page.instrument.scope.navigation.capture(visit);
            page.instrument.scope.dirty = true;
        }
    }
}
pub(super) fn label(page: &TreePage, place: &ScopePlace<Uuid, Uuid>) -> String {
    let canvas = page.shared.canvas.borrow();
    let title = |member: Option<Uuid>| {
        member
            .and_then(|id| {
                canvas
                    .graph()
                    .get_node_by_id(super::forme::document(page, id))
                    .map(|(key, _)| canvas.graph().node_display_label(key))
            })
            .unwrap_or_else(|| "document".into())
    };
    match place.level {
        ScopeLevel::Document => title(place.focus),
        ScopeLevel::Forme(_) => "Reading layout".into(),
        ScopeLevel::Neighborhood => format!("Neighborhood of {}", title(place.root)),
        ScopeLevel::Graph => "Local Mere".into(),
        ScopeLevel::Overmap => "Meres".into(),
    }
}
mod history;
pub(super) mod history_menu;
use history::history_target;
pub(super) use history::{crossing, reader_step};

pub(super) fn controls(page: &TreePage) -> Child {
    let place = place(page);
    let snapshot = ScopeControls {
        back: history_target(page, false),
        forward: history_target(page, true),
        up: place.as_ref().and_then(|p| p.up()).map(|p| label(page, &p)),
        down: place
            .as_ref()
            .and_then(|p| p.down())
            .map(|p| label(page, &p)),
        hint: page.instrument.scope.hint,
    };
    personal::toolbar::compass(page, &snapshot).unwrap_or_else(|| {
        history_menu::source(cambium::scope_navigation::scope_controls(snapshot, command))
    })
}
pub(super) fn trail(page: &TreePage) -> Option<Child> {
    let place = place(page)?;
    let trail = place.trail();
    let nested = trail
        .iter()
        .filter(|p| p.level == ScopeLevel::Neighborhood)
        .count()
        > 1;
    let last = trail.len().saturating_sub(1);
    let crumbs = trail
        .into_iter()
        .enumerate()
        .map(|(index, destination)| ScopeCrumb {
            label: if destination.level == ScopeLevel::Neighborhood && !nested {
                "Neighborhood".into()
            } else {
                label(page, &destination)
            },
            target: ScopeDestination::Place(destination),
            current: index == last,
        })
        .collect();
    Some(cambium::scope_navigation::scope_trail(crumbs, command))
}

pub(super) fn command(page: &mut TreePage, command: ScopeCommand) {
    if let ScopeCommand::Navigate(direction) = &command
        && history_menu::consumes(page, *direction)
    {
        return;
    }
    if command == ScopeCommand::EditLocation {
        super::location::edit(page);
        return;
    }
    if let ScopeCommand::Hint(hint) = command {
        page.instrument.scope.hint = hint;
        page.shared.dirty.set(true);
        return;
    }
    if page.product.as_ref().is_none_or(|p| p.selection_locked()) {
        return;
    }
    initialize(page);
    if page.forme.as_ref().is_none_or(|p| !p.available()) {
        if page.instrument.scope.pending.len() < 32 {
            page.instrument.scope.pending.push_back(command);
        }
        return;
    }
    let Some(origin) = capture(page) else {
        return;
    };
    let history = match command {
        ScopeCommand::Navigate(ScopeDirection::Back) => Some(false),
        ScopeCommand::Navigate(ScopeDirection::Forward) => Some(true),
        _ => None,
    };
    if let Some(forward) = history && crossing(page, forward).is_some() {
        page.instrument.scope.hint = None;
        super::forme::named::traverse(page, forward, 1);
        return;
    }
    page.instrument.scope.navigation.capture(origin.clone());
    let target = if let Some(forward) = history {
        if let Some(view) = reader_step(page, forward) {
            page.instrument.scope.hint = None;
            super::forme::step_reading(page, view, forward);
            return;
        }
        page.instrument
            .scope
            .navigation
            .destination(forward)
            .cloned()
    } else {
        let place = match command {
            ScopeCommand::Navigate(ScopeDirection::Up) => origin.place.up(),
            ScopeCommand::Navigate(ScopeDirection::Down) => origin.place.down(),
            ScopeCommand::To(ref destination) => destination
                .resolve(&origin.place)
                .filter(|p| p != &origin.place),
            _ => None,
        };
        place.map(|place| {
            let saved = page
                .instrument
                .scope
                .navigation
                .saved_matching(|p| p.same_scope(&place));
            ScopeVisit {
                camera: saved.and_then(|v| v.camera),
                anchor: saved.and_then(|v| v.anchor.clone()),
                place,
            }
        })
    };
    let Some(target) = target else {
        return;
    };
    page.instrument.scope.restoring = true;
    let applied = apply(page, &target);
    page.instrument.scope.restoring = false;
    if !applied {
        return;
    }
    if let Some(forward) = history {
        page.instrument.scope.navigation.step(forward);
    } else {
        page.instrument.scope.navigation.visit(target);
    }
    page.instrument.scope.hint = None;
    page.instrument.scope.dirty = true;
    page.shared.dirty.set(true);
}
fn apply(page: &mut TreePage, visit: &Visit) -> bool {
    if owner(page) != Some(visit.place.graph) {
        return false;
    }
    let p = &visit.place;
    if !page
        .shared
        .canvas
        .borrow()
        .graph()
        .nodes()
        .any(|(_, n)| Some(n.id) == p.focus.map(|m| super::forme::document(page, m)))
        && p.focus.is_some()
    {
        return false;
    }
    let forme_context = p.trail().into_iter().find_map(|p| {
        if let ScopeLevel::Forme(id) = p.level {
            Some(id)
        } else {
            None
        }
    });
    if let Some(id) = forme_context {
        if page.forme.as_ref().is_none_or(|pane| {
            pane.current().document.id.as_uuid() != id
                || p.focus
                    .is_some_and(|m| !pane.current().members().contains(&m))
        }) {
            return false;
        }
    }
    if p.level == ScopeLevel::Document {
        let Some(member) = p.focus else {
            return false;
        };
        if page
            .forme
            .as_ref()
            .is_some_and(|p| p.model().members().contains(&member))
        {
            super::forme::edit(page, None, true, |w, g| w.open_view(member, g));
            if let Some(pane) = &mut page.forme {
                pane.show_reading(true);
            }
        } else {
            super::forme::read_related(page, member);
        }
        if let Some(anchor) = visit.anchor.clone().or_else(|| {
            page.forme
                .as_ref()
                .and_then(|p| p.model().preferences.reading_anchors.get(&member).cloned())
        }) {
            super::reading::restore_anchor(page, member, anchor);
        }
    } else {
        if let Some(pane) = &mut page.forme {
            pane.show_reading(false);
        }
        let mut canvas = page.shared.canvas.borrow_mut();
        if matches!(p.level, ScopeLevel::Forme(_)) {
            let members = super::forme::documents(page.forme.as_ref().unwrap().current());
            canvas.scope_to_exact_members(members);
        } else if p.level == ScopeLevel::Neighborhood {
            let Some(root) = p
                .root
                .or(p.focus)
                .map(|id| super::forme::document(page, id))
            else {
                return false;
            };
            if canvas.graph().get_node_by_id(root).is_none() {
                return false;
            }
            let Some(members) = incipit::navigation::neighborhood_members(canvas.graph(), root)
            else {
                return false;
            };
            canvas.scope_to_exact_members(members);
        } else {
            canvas.clear_scope();
        }
        if let Some(member) = p.focus {
            canvas.select_member(super::forme::document(page, member));
        }
        if let Some(camera) = visit.camera {
            canvas.set_camera(cartography::canvas::CameraView {
                offset: (camera.x, camera.y),
                zoom: camera.zoom,
            });
        } else {
            canvas.fit_visible();
        }
    }
    if p.level != ScopeLevel::Document {
        super::forme::selection_changed(page);
    }
    true
}
pub(super) fn refresh(page: &TreePage) {
    if let Some(place) = place(page).filter(|p| matches!(p.level, ScopeLevel::Forme(_))) {
        let ScopeLevel::Forme(id) = place.level else {
            unreachable!()
        };
        if let Some(pane) = page
            .forme
            .as_ref()
            .filter(|p| p.current().document.id.as_uuid() == id)
        {
            let members = super::forme::documents(pane.current());
            let mut canvas = page.shared.canvas.borrow_mut();
            let exact = members.iter().copied().collect();
            if canvas.scope_members().as_ref() != Some(&exact) {
                canvas.scope_to_exact_members(members);
                page.shared.dirty.set(true);
            }
        }
        return;
    }
    let Some(place) = place(page).filter(|p| p.level == ScopeLevel::Neighborhood) else {
        return;
    };
    let Some(root) = place.root.or(place.focus) else {
        return;
    };
    let mut canvas = page.shared.canvas.borrow_mut();
    let Some(members) = incipit::navigation::neighborhood_members(canvas.graph(), root) else {
        return;
    };
    if canvas.scope_members().as_ref() != Some(&members) {
        canvas.scope_to_exact_members(members);
        page.shared.dirty.set(true);
    }
}
pub(super) fn needs_poll(page: &TreePage) -> bool {
    history_menu::due(page).is_some()
        || owner(page).is_some()
        && (page.instrument.scope.owner != owner(page)
            || page.forme.as_ref().is_some_and(|p| p.available())
                && (page.instrument.scope.dirty
                    || !page.instrument.scope.pending.is_empty()
                    || !page.instrument.scope.pending_closes.is_empty()))
}
pub(super) fn poll(page: &mut TreePage) {
    if let Some(direction)=history_menu::due(page) { history_menu::open(page, direction); }
    initialize(page);
    if page.forme.as_ref().is_none_or(|p| !p.available()) {
        return;
    }
    if let Some(command) = page.instrument.scope.pending.pop_front() {
        self::command(page, command);
    }
    if page.forme.as_ref().is_some_and(|p| p.available())
        && let Some(member) = page.instrument.scope.pending_closes.pop_front()
    {
        super::forme::close_reading(page, member);
    }
    if page.instrument.scope.dirty && page.forme.as_ref().is_some_and(|p| p.available()) {
        let nav = page.instrument.scope.navigation.clone();
        let pane = page.forme.as_mut().unwrap();
        let update = pane.session.preferences_update(false, |preferences| {
            preferences.scope_navigation = nav.clone();
        });
        pane.save(update);
        page.instrument.scope.dirty = false;
    }
}
pub(super) fn overmap(page: &TreePage) -> Option<Child> {
    if place(page)?.level != ScopeLevel::Overmap {
        return None;
    }
    Some(meres(page))
}

pub(super) fn meres(page: &TreePage) -> Child {
    let count = page.shared.canvas.borrow().graph().nodes().count();
    Box::new(
        el(
            "div",
            (
                el("h2", "Meres"),
                cambium::shell_navigation_item(
                    "Local Mere",
                    format!("Current local dataspace · {count} documents"),
                    Default::default(),
                    |page: &mut TreePage, _| {
                        command(page, ScopeCommand::Navigate(ScopeDirection::Down))
                    },
                ),
            ),
        )
        .attr("class", "scope-overmap"),
    )
}
pub(super) fn fields(page: &TreePage, snapshot: ProbeSnapshot) -> ProbeSnapshot {
    snapshot
        .with_field(
            "scope-trail",
            place(page)
                .map(|p| {
                    p.trail()
                        .iter()
                        .map(|p| p.level.label())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .unwrap_or_default(),
        )
        .with_field(
            "scope-level",
            place(page).map(|p| p.level.label()).unwrap_or("Graph"),
        )
        .with_field(
            "scope-focus",
            place(page)
                .and_then(|p| p.focus)
                .map(|m| m.to_string())
                .unwrap_or_default(),
        )
        .with_field(
            "scope-back",
            history_target(page, false).is_some().to_string(),
        )
        .with_field(
            "scope-forward",
            history_target(page, true).is_some().to_string(),
        )
}
