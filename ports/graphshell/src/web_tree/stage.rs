use super::*;
use cambium::{ShellControl, Slot, WorkspaceModel};
use graphshell::forme_workspace::FormeWorkspace;
use std::collections::BTreeMap;
use turnstone::application::Application;
use turnstone::panes::{self, GraphId, PaneContent, RailCommand, RailGroup, WorkspaceRecord, kind};
use workbench::{TileId, WorkspaceEvent};

pub(super) struct Stage {
    pub(super) record: WorkspaceRecord,
    pub(super) key: Option<String>,
    pub(super) dirty: bool,
    owner: GraphId,
    roster_size: Option<(u32, u32)>,
}

impl Stage {
    pub(super) fn restore(
        workspace: &FormeWorkspace,
        project: Option<&Application>,
    ) -> Result<Self, String> {
        let owner = GraphId::from_uuid(workspace.document.graph_id);
        let key = project.map(|app| format!("{}:{}:{}", app.id().len(), app.id(), app.workspace()));
        let saved = key
            .as_ref()
            .and_then(|key| workspace.preferences.workspaces.get(key));
        let record = match saved {
            Some(value) => WorkspaceRecord::restore(value.clone(), owner)?,
            None => WorkspaceRecord::new(project.map_or(kind::GRAPH, Application::root), owner),
        };
        Ok(Self {
            record,
            owner,
            key,
            dirty: false,
            roster_size: None,
        })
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
            RailCommand::Pane(role) => Some(stage.is_some_and(|s| s.active(role))),
            RailCommand::Tabs => Some(page.instrument.document_rail),
            _ => None,
        };
        group.push(instrument::activity(
            item.mark,
            item.label,
            item.name,
            ShellControl {
                pressed,
                disabled: stage.is_none() && matches!(item.command, RailCommand::Pane(_)),
                ..Default::default()
            },
            move |page| command(page, item.command),
        ));
    }
    Some(cambium::shell_activity_rail(views, tools, footer))
}

fn command(page: &mut TreePage, command: RailCommand) {
    match command {
        RailCommand::Search => location::edit(page),
        RailCommand::Fit => {
            forme::show_projection(page, true);
            page.shared.fit_pending.set(true);
        },
        RailCommand::Tabs => page.instrument.document_rail = !page.instrument.document_rail,
        RailCommand::Pane(kind::GRAPH) => {
            forme::show_projection(page, true);
            if let Some(pane) = &mut page.forme {
                pane.show_reading(false);
            }
        },
        RailCommand::Pane(kind::WORKBENCH) => {
            if page.shared.canvas.borrow().focused_member().is_some() {
                forme::show_projection(page, false);
            } else if let Some(pane) = &mut page.forme {
                pane.show_reading(true);
            }
        },
        RailCommand::Pane(role) => toggle(page, role),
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

fn event(page: &mut TreePage, owner: GraphId, event: WorkspaceEvent) {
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

pub(super) fn arrangement_controls(page: &TreePage) -> Vec<Child> {
    let mut sections = vec![forme::section(page)];
    if !page.resident_mere_shown() {
        sections.push(physics::section(page));
    }
    if page.product.is_some() {
        sections.push(backdrop::control(page));
    }
    sections.push(product::scenes_section(page));
    sections.push(product::projection_section(page));
    sections.push(presentation::section(page));
    sections.push(node_presentation::section(page));
    sections
}

fn arrange(page: &TreePage) -> Child {
    Box::new(
        el("aside", arrangement_controls(page))
            .attr("class", "tree-tools workspace-controls")
            .attr("aria-label", "Arrange"),
    )
}

pub(super) fn view(page: &TreePage, graph: Child, reading: Option<Child>) -> Child {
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
    for tile in frame.active_ids() {
        let Some((content, _)) = frame.panes.get(&tile.0) else {
            continue;
        };
        let role = content.kind_id();
        let admitted = page
            .product
            .as_ref()
            .and_then(|p| p.project.as_ref())
            .is_some_and(|project| project.available(role.as_str()));
        let child: Option<Child> = if admitted {
            match content {
                PaneContent::Orrery => graph.take(),
                PaneContent::Workbench => reading.take(),
                PaneContent::Overmap(_) => Some(scope_navigation::meres(page)),
                PaneContent::Inspector => Some(tools_region(page)),
                PaneContent::Roster => Some(Box::new(
                    el(
                        "div",
                        roster::view(page, stage.roster_size.unwrap_or(page.size)),
                    )
                    .attr("class", "turnstone-roster"),
                )),
                _ if role.as_str() == kind::ARRANGE => Some(arrange(page)),
                _ => None,
            }
        } else {
            None
        };
        let child = child.unwrap_or_else(|| {
            Box::new(el(
                "p",
                format!(
                    "{} is unavailable in this host. The saved pane is preserved.",
                    content.display_label()
                ),
            ))
        });
        slots.insert(tile.0, Rc::new(child));
    }
    let workspace = panes::presentation(&frame, None);
    let owner = stage.owner;
    let slots = Rc::new(slots);
    let view = cambium::workspace_view(
        &WorkspaceModel {
            workspace: &workspace,
            current: Some(TileId(record.current.0)),
            float_layer_visible: true,
        },
        move |page: &mut TreePage, action| event(page, owner, action),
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
    if let Some((_, _, width, height)) =
        find("turnstone-roster").and_then(|node| ctx.painted_rect(node))
    {
        let size = (
            width.max(1.0).round() as u32,
            height.max(1.0).round() as u32,
        );
        if ctx
            .runner
            .state()
            .forme
            .as_ref()
            .is_some_and(|p| p.stage.roster_size != Some(size))
        {
            ctx.runner.update(|page| {
                if let Some(pane) = &mut page.forme {
                    pane.stage.roster_size = Some(size);
                }
            });
            return;
        }
    }
    let Some((_, _, width, _)) = ctx.painted_rect(root) else {
        return;
    };
    let Some(pane) = ctx.runner.state().forme.as_ref() else {
        return;
    };
    let Ok(frame) = pane.stage.record.layout.outer_workspace() else {
        return;
    };
    let drawer = turnstone::chrome_layout::Drawer::in_workspace(width, 1.0, 1.0);
    panes::drawer::project(
        &mut handle.borrow_mut(),
        root,
        &frame.workspace,
        &frame,
        drawer,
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
