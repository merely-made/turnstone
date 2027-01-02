use super::*;
use cambium::{ShellControl, Slot, WorkspaceModel};
use graphshell::forme_workspace::FormeWorkspace;
use std::collections::BTreeMap;
use turnstone::application::Application;
use turnstone::panes::{self, GraphId, PaneContent, RailCommand, RailGroup, WorkspaceRecord, kind};
use workbench::{TileId, WorkspaceEvent};
mod activities;
pub(super) use activities::{
    cancel as cancel_activity, menu as activity_menu, menu_key as activity_key,
};

pub(super) struct Stage {
    pub(super) record: WorkspaceRecord,
    activities: activities::Interaction,
    pub(super) key: Option<String>,
    pub(super) dirty: bool,
    pub(super) owner: GraphId,
    pub(super) subgraphs: panes::roster::SubgraphIndex,
    pub(super) roster: panes::roster::RosterState<()>,
    pub(super) detached: Option<super::detach::Transfer>,
    roster_size: Option<(u32, u32)>,
    size: Option<(u32, u32)>,
    read_size: Option<(u32, u32)>,
    minimums: panes::PaneMinimums,
}

impl Stage {
    pub(super) fn restore(
        workspace: &FormeWorkspace,
        project: Option<&Application>,
    ) -> Result<Self, String> {
        let owner = GraphId::from_uuid(workspace.document.graph_id);
        let key = project.map(Application::workspace_key);
        let saved = key
            .as_ref()
            .and_then(|key| workspace.preferences.workspaces.get(key));
        let record = match saved {
            Some(value) => WorkspaceRecord::restore(value.clone(), owner)?,
            None => WorkspaceRecord::new(project.map_or(kind::GRAPH, Application::root), owner),
        };
        Ok(Self {
            record,
            activities: Default::default(),
            owner,
            key,
            dirty: false,
            roster_size: None,
            subgraphs: Default::default(),
            roster: panes::roster::RosterState::new(()),
            size: None,
            read_size: None,
            minimums: project
                .map(|app| app.pane_minimums().clone())
                .unwrap_or_default(),
            detached: None,
        })
    }

    fn projection(
        &self,
        frame: &panes::OuterWorkspace,
        workspace: workbench::Workspace,
    ) -> panes::StageProjection {
        let (width, height) = self.size.unwrap_or((u32::MAX, u32::MAX));
        panes::StageProjection::for_workspace(
            frame,
            workspace,
            Some(self.record.current),
            (width as f32, height as f32),
            1.0,
            &self.minimums,
        )
    }

    pub(super) fn reading_visible(&self) -> bool {
        if super::detach::reading(self) {
            return true;
        }
        if self.size.is_none() && self.detached.is_none() {
            return self.record.active(kind::WORKBENCH);
        }
        self.record.layout.outer_workspace().is_ok_and(|frame| {
            let mut workspace = frame.workspace.clone();
            super::detach::take_slot(self, &mut workspace);
            self.projection(&frame, workspace)
                .active_tiles()
                .iter()
                .any(|id| matches!(frame.panes.get(&id.0), Some((PaneContent::Workbench, _))))
        })
    }

    pub(super) fn reading_tree(
        &self,
        model: &FormeWorkspace,
        graph: &kernel::graph::Graph,
    ) -> Option<workbench::TileTree> {
        let tree = model.tile_tree(graph)?;
        if let Some((w, h)) = super::detach::read_size(self).or(self.read_size)
            && let Some(shape) = &model.geometry
            && let Some(platen::TreeGeometry::Stack { members, active }) = panes::compact_reading(
                shape,
                model.preferences.focused_reading,
                (w as f32, h as f32),
                1.,
                &self.minimums,
            )
        {
            let focus = members.get(active).and_then(|m| model.tile_for_member(*m));
            let tiles: Vec<_> = tree.tiles().into_iter().cloned().collect();
            let selected = tiles
                .iter()
                .position(|tile| Some(tile.id) == focus)
                .unwrap_or(0);
            return Some(workbench::TileTree::stack(tiles, selected));
        }
        Some(tree)
    }

    pub(super) fn pending(&self) -> bool {
        self.dirty && self.key.is_some()
    }

    pub(super) fn show(&mut self, role: &str) -> Result<(), String> {
        if !self.record.focused(role) {
            self.record.show(role, self.owner)?;
            self.dirty = true;
        }
        Ok(())
    }

    fn toggle(&mut self, role: &str) -> Result<(), String> {
        self.record.toggle_tool(role, self.owner)?;
        self.dirty = true;
        Ok(())
    }
}

pub(super) fn active(page: &TreePage) -> bool {
    page.product
        .as_ref()
        .is_some_and(|product| product.project.is_some())
        && page.forme.is_some()
}

pub(super) fn rail(page: &TreePage, project: &Application) -> Option<Child> {
    if !project.activity_rail {
        return None;
    }
    let stage = page.forme.as_ref().map(|pane| &pane.stage.record);
    let base = stage.and_then(|s| s.layout.base_activity());
    let mut views = Vec::new();
    let mut tools = Vec::new();
    let mut footer = Vec::new();
    for item in panes::activity_entries(project) {
        let group = match item.group {
            RailGroup::Stage => &mut views,
            RailGroup::Tools => &mut tools,
            RailGroup::Footer => &mut footer,
        };
        let pressed = match item.command {
            RailCommand::Pane(role) => Some(base.as_ref().is_some_and(|id| id.as_str() == role)),
            RailCommand::Tabs => Some(page.instrument.document_rail),
            _ => None,
        };
        let control = instrument::activity(
            item.mark,
            item.label,
            item.name,
            ShellControl {
                pressed,
                disabled: stage.is_none() && matches!(item.command, RailCommand::Pane(_)),
                ..Default::default()
            },
            move |page| command(page, item.command),
        );
        group.push(match item.command {
            RailCommand::Pane(role) if stage.is_some() => activities::source(control, role.into()),
            _ => control,
        });
    }
    if crate::controls::places::admitted(project) {
        for (role, name) in page.bench.personal.library().pinned() {
            let pressed = Some(base.as_ref().is_some_and(|id| id.as_str() == role.key()));
            let control = instrument::activity(
                "▤",
                &name,
                &name,
                ShellControl {
                    pressed,
                    disabled: stage.is_none(),
                    ..Default::default()
                },
                move |page| place_view(page, role, panes::ActivityPlacement::Base),
            );
            tools.push(activities::source(control, role));
        }
    }
    Some(cambium::shell_activity_rail(views, tools, footer))
}

pub(super) fn command(page: &mut TreePage, command: RailCommand) {
    match command {
        RailCommand::Search => location::edit(page),
        RailCommand::Tabs => page.instrument.document_rail = !page.instrument.document_rail,
        RailCommand::Fit => {
            if let Some(pane) = &mut page.forme {
                pane.show_reading(false);
            }
            page.shared.map_display.fit_pending.set(true);
        },
        RailCommand::Pane(role) => {
            activities::place(page, role.into(), panes::ActivityPlacement::Base)
        },
    }
    page.shared.dirty.set(true);
}

pub(super) fn toggle(page: &mut TreePage, role: &str) {
    if let Some(pane) = &mut page.forme {
        if let Err(error) = pane.stage.toggle(role) {
            pane.status = error;
        }
        page.shared.dirty.set(true);
    }
}

pub(super) fn arrange_read(page: &mut TreePage, split: bool) {
    let Some(pane) = &mut page.forme else { return };
    let stage = &mut pane.stage;
    match stage.record.arrange_read(stage.owner, split) {
        Ok(()) => stage.dirty = true,
        Err(error) => pane.status = error,
    }
    page.instrument.panes_open = false;
    page.shared.dirty.set(true);
}

fn event(page: &mut TreePage, owner: GraphId, mut event: WorkspaceEvent) {
    if super::detach::event(page, owner, &mut event) {
        return;
    }
    let Some(pane) = &mut page.forme else { return };
    if pane.stage.owner != owner {
        return;
    }
    match pane.stage.record.apply(event) {
        Ok(()) => pane.stage.dirty = true,
        Err(error) => pane.status = error,
    }
    page.shared.dirty.set(true);
}

pub(super) fn set_minimum(page: &mut TreePage, change: panes::minimums::Change) {
    let (Some(product), Some(pane)) = (&mut page.product, &mut page.forme) else {
        return;
    };
    if let Some(sizes) = product.save_minimum(change) {
        pane.stage.minimums = sizes;
    }
    page.shared.dirty.set(true);
}

pub(super) fn arrangement_controls(page: &TreePage) -> Vec<Child> {
    let mut sections = vec![];
    if let Some(project) = page.product.as_ref().and_then(|p| p.project.as_ref()) {
        sections.push((
            "Pane sizes",
            "minimum width height",
            panes::minimums::view(project.minimum_controls(), set_minimum),
        ));
    }
    if let Some(v) = forme::named::controls(page) {
        sections.push(("Arrangements", "named saved layout", v));
    }
    sections.push(("Workspace", "layout split", forme::section(page)));
    if !page.resident_mere_shown() {
        sections.push(("Physics", "motion", physics::section(page)));
    }
    if page.product.is_some() {
        sections.push(("Backdrop", "background", backdrop::control(page)));
    }
    sections.push(("Scenes", "saved map", product::scenes_section(page)));
    sections.push((
        "Projection",
        "graph grid",
        product::projection_section(page),
    ));
    sections.push(("Presentation", "display", presentation::section(page)));
    sections.push((
        "Node presentation",
        "labels display",
        node_presentation::section(page),
    ));
    vec![personal::arrange(page, sections)]
}

fn arrange(page: &TreePage) -> Child {
    Box::new(
        el("aside", arrangement_controls(page))
            .attr("class", "tree-tools workspace-controls")
            .attr("aria-label", "Arrange"),
    )
}

fn slot(
    page: &TreePage,
    content: &PaneContent,
    size: (u32, u32),
    graph: impl FnOnce() -> Option<Child>,
    reading: impl FnOnce() -> Option<Child>,
) -> Child {
    let role = content.kind_id();
    let admitted = page
        .product
        .as_ref()
        .and_then(|p| p.project.as_ref())
        .is_some_and(|project| project.available(role.as_str()));
    let child: Option<Child> = if admitted {
        match content {
            PaneContent::Orrery => graph(),
            PaneContent::Workbench => reading(),
            PaneContent::Overmap(_) => Some(scope_navigation::meres(page)),
            PaneContent::Inspector => Some(tools_region(page)),
            PaneContent::Roster => Some(Box::new(
                el(
                    "div",
                    roster::view(page, size),
                )
                .attr("class", "turnstone-roster"),
            )),
            _ if role.as_str() == kind::ARRANGE => Some(arrange(page)),
            _ if role.as_str() == crate::controls::places::DIAL => {
                Some(reading::zoom::docked(page))
            },
            _ if crate::controls::places::Role::parse(role.as_str()).is_some() => {
                Some(personal::dedicated(page, role.as_str()))
            },
            _ if role.as_str() == kind::SETTINGS => Some(personal::view(page)),
            _ if role.as_str() == kind::TRAIL => Some(personal::memory(page)),
            _ if role.as_str() == kind::COMMS => Some(personal::places(page)),
            _ => None,
        }
    } else {
        None
    };
    child.unwrap_or_else(|| {
        Box::new(el(
            "p",
            format!(
                "{} is unavailable in this host. The saved pane is preserved.",
                content.display_label()
            ),
        ))
    })
}

pub(super) fn detached_slot(page: &TreePage, tile: TileId, size: (u32, u32)) -> Option<Child> {
    let pane = page.forme.as_ref()?;
    let (_, content, _) = pane.stage.record.layout.iter_leaves().find(|(id, _, _)| id.0 == tile.0)?;
    Some(slot(
        page,
        content,
        size,
        || Some(super::map_view(page)),
        || super::forme_workbench(page),
    ))
}

fn has_rail(page: &TreePage) -> bool {
    page.product.as_ref().and_then(|p| p.project.as_ref())
        .is_some_and(|app| app.activity_rail)
}

pub(super) fn view(
    page: &TreePage,
    graph: Child,
    reading: Option<Child>,
) -> Child {
    let Some(pane) = &page.forme else {
        return graph;
    };
    let stage = &pane.stage;
    let record = &stage.record;
    let frame = match record.layout.outer_workspace() {
        Ok(frame) => frame,
        Err(error) => return Box::new(el("p", error)),
    };
    let mut graph = Some(graph);
    let mut reading = reading;
    let mut slots = BTreeMap::new();
    let mut workspace = panes::presentation(&frame, None);
    super::detach::take_slot(stage, &mut workspace);
    let projection = stage.projection(&frame, workspace).with_rail(&frame, has_rail(page));
    for tile in projection.active_tiles() {
        let Some((content, _)) = frame.panes.get(&tile.0) else {
            continue;
        };
        let child = slot(
            page,
            content,
            stage.roster_size.unwrap_or(page.size),
            || graph.take().or_else(|| Some(super::map_view(page))),
            || reading.take().or_else(|| super::forme_workbench(page)),
        );
        slots.insert(tile.0, Rc::new(child));
    }
    let workspace = projection.workspace;
    let owner = stage.owner;
    let slots = Rc::new(slots);
    let view = cambium::workspace_view(
        &WorkspaceModel {
            workspace: &workspace,
            current: Some(TileId(record.current.0)),
            float_layer_visible: true,
        },
        move |page: &mut TreePage, action| {
            if projection.compact
                && matches!(
                    action,
                    WorkspaceEvent::Tile(workbench::TileEvent::Dragged {
                        to: workbench::DropTarget::Stack { .. },
                        ..
                    })
                )
            {
                return;
            }
            event(page, owner, action);
        },
        move |tile| match slots.get(&tile.id.0) {
            Some(slot) => Slot::View(Box::new(slot.clone())),
            None => Slot::Hole,
        },
    );
    Box::new(
        el("div", view)
            .attr("class", "turnstone-workspace")
            .attr("aria-label", "Workspace"),
    )
}

pub(super) fn measure(ctx: &mut AppCtx<TreePage, Logic, Child>) {
    scope_navigation::history_menu::measure(ctx);
    let page = ctx.runner.state();
    if !active(page) {
        return;
    }
    let handle = ctx.runner.dom();
    let find = |class| {
        taproot::matching_classes(&handle.borrow(), &Selector::class(class))
            .into_iter()
            .next()
    };
    let Some(root) = find("turnstone-workspace") else {
        return;
    };
    let measure = |node| {
        let (_, _, width, height) = ctx.painted_rect(node)?;
        Some((
            width.max(1.0).round() as u32,
            height.max(1.0).round() as u32,
        ))
    };
    let Some(size) = measure(root) else { return };
    let roster = find("turnstone-roster").and_then(measure);
    let read = find("forme-workbench").and_then(measure);
    let Some(pane) = ctx.runner.state().forme.as_ref() else {
        return;
    };
    if pane.stage.size != Some(size)
        || (read.is_some() && pane.stage.read_size != read)
        || (roster.is_some() && pane.stage.roster_size != roster)
    {
        ctx.runner.update(|page| {
            if let Some(pane) = &mut page.forme {
                pane.stage.size = Some(size);
                if read.is_some() {
                    pane.stage.read_size = read;
                }
                if roster.is_some() {
                    pane.stage.roster_size = roster;
                }
            }
        });
        return;
    }
    let Ok(frame) = pane.stage.record.layout.outer_workspace() else {
        return;
    };
    let mut workspace = panes::presentation(&frame, None);
    super::detach::take_slot(&pane.stage, &mut workspace);
    let projection = pane.stage.projection(&frame, workspace).with_rail(&frame, has_rail(page));
    activities::measure(ctx, &pane.stage, root, projection.compact);
    panes::drawer::project(
        &mut handle.borrow_mut(),
        root,
        &projection.workspace,
        &frame,
        projection.drawer,
        !projection.compact && has_rail(page),
    );
}

pub(super) fn stylesheet() -> String {
    format!(
        "{}\n{}\n{}\n{}\n{SHEET}",
        panes::CAMBIUM_SHEET,
        panes::ACTIVITY_ICONS,
        cambium::projection_table::PROJECTION_TABLE_CSS,
        panes::frame_rules(1.0),
    )
}

const SHEET: &str = "
.turnstone-workspace { display:flex; flex:1 1 auto; min-width:0; min-height:0; position:relative; }
.turnstone-workspace .frisket-content { display:flex; flex-direction:column; min-width:0; min-height:0; overflow:hidden; }
.turnstone-roster .tablist { overflow-x:auto; }
.turnstone-roster .tab { flex-shrink:0; }
.turnstone-workspace .tree-tools { width:100%; height:100%; box-sizing:border-box; }
.turnstone-roster .grid-row-selected { background-color:var(--tabard-color-selection, #334859); }
.turnstone-roster .grid-cell, .turnstone-roster .grid-header-cell { white-space:nowrap; overflow:hidden; }
.turnstone-workspace .turnstone-roster { width:100%; height:100%; min-height:0; min-width:0; overflow:hidden; }
";

pub(super) fn place_view(
    page: &mut TreePage,
    role: crate::controls::places::Role,
    placement: panes::ActivityPlacement,
) {
    activities::place(page, role, placement)
}
