use super::*;
use super::live_views::{has_showing, tile_has_showing};

pub(super) fn primary_content_plan_with_rects(
    app: &App,
    contents: &NodeDocuments,
    width: u32,
    height: u32,
    frame_rects: Option<&[(crate::panes::PaneId, Rect)]>,
    frame_floats: &[(crate::panes::PaneId, Rect, Rect)],
) -> Vec<crate::surface::Surface> {
    let area = Rect::full(width.max(1), height.max(1));
    let workspace_area = crate::chrome_view::workspace_area(
        app.shell_chrome_config(),
        true,
        width.max(1),
        height.max(1),
    );
    let (pane_rects, divider_rects, float_rects): (
        Vec<(crate::panes::PaneId, Rect)>,
        Vec<(u32, Rect)>,
        Vec<(crate::panes::PaneId, Rect)>,
    ) = match app.blueprint_space(crate::action::SpaceRef::Primary) {
        Some(blueprint) => {
            let placements = crate::panes::place_space(blueprint, workspace_area, app.maximized);
            (
                placements
                    .panes
                    .into_iter()
                    .map(|pane| (pane.id, pane.rect))
                    .collect(),
                placements
                    .dividers
                    .into_iter()
                    .map(|divider| (divider.index, divider.rect))
                    .collect(),
                placements
                    .floats
                    .into_iter()
                    .map(|pane| (pane.id, pane.rect))
                    .collect(),
            )
        },
        None => (
            frame_rects.unwrap_or_default().to_vec(),
            Vec::new(),
            frame_floats
                .iter()
                .map(|(id, _, body)| (*id, *body))
                .collect(),
        ),
    };
    let covered_read_pane = app
        .history_page
        .open
        .then(|| app.history_page_read_pane())
        .flatten();
    let overlay_open = app.history_page.open && covered_read_pane.is_none();
    let mut graph_rects = Vec::new();
    let mut base: Vec<(SurfaceKind, Rect)> = pane_rects
        .iter()
        .filter_map(|(id, rect)| app.pane_content(*id).map(|content| (id, rect, content)))
        .map(|(id, rect, content)| {
            if matches!(content, PaneContent::Orrery) {
                graph_rects.push((*id, *rect));
                (SurfaceKind::Graph(*id), *rect)
            } else if let PaneContent::Tile(m) = content
                && !overlay_open
                && tile_has_showing(app, contents, *id, *m)
            {
                (SurfaceKind::Content(*m), *rect)
            } else {
                (SurfaceKind::Pane(*id), *rect)
            }
        })
        .collect();
    if app
        .blueprint_space(crate::action::SpaceRef::Primary)
        .is_none()
    {
        base.insert(0, (SurfaceKind::Frame, area));
    }
    base.extend(
        divider_rects
            .iter()
            .map(|(index, rect)| (SurfaceKind::Divider(*index), *rect)),
    );
    let workbench_panes: Vec<_> = pane_rects
        .iter()
        .filter(|(id, _)| {
            covered_read_pane != Some(*id)
                && matches!(app.pane_content(*id), Some(PaneContent::Workbench))
        })
        .map(|(id, rect)| (*id, *rect))
        .collect();
    let tiles: Vec<(uuid::Uuid, Rect)> = workbench_panes
        .iter()
        .flat_map(|(pane, rect)| {
            let geom = app
                .workbench_for_pane(*pane)
                .and_then(|workbench| workbench.to_arrangement().1);
            crate::workbench_tiling::place_reading_workbench(app, *pane, geom.as_ref(), *rect)
                .cells
                .iter()
                .filter_map(|c| {
                    let target = app.read_target(*pane, c.active_member()?);
                    has_showing(app, contents, target).then(|| (target.member, c.body()))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let wb_in_lens = workbench_panes.is_empty()
        && app.lenses.iter().flatten().any(|space| {
            space
                .iter_leaves()
                .any(|(_, c, _)| matches!(c, PaneContent::Workbench))
        });
    let tiled_in_lens = |id: &uuid::Uuid| {
        wb_in_lens && {
            app.lenses.iter().flatten().flat_map(|space| space.iter_leaves())
                .filter(|(_, content, _)| matches!(content, PaneContent::Workbench))
                .filter_map(|(pane, _, _)| app.workbench_for_pane(pane))
                .any(|w| w.slot_views().any(|slot| {
                    slot.members.get(slot.active).is_some_and(|&view| w.document_for_view(view) == *id)
                }))
        }
    };
    let tile_paned = |id: &uuid::Uuid| {
        app.frisket
            .iter_leaves()
            .chain(app.lenses.iter().flatten().flat_map(|s| s.iter_leaves()))
            .any(|(_, c, _)| matches!(c, PaneContent::Tile(m) if *m == *id))
    };
    let focused_graph = app
        .focused_graph_pane()
        .or_else(|| graph_rects.first().map(|(pane, _)| *pane));
    let content = focused_graph
        .filter(|_| !app.map_navigation_active() && !app.history_page.open)
        .and_then(|pane| {
            let cr = graph_rects
                .iter()
                .find(|(candidate, _)| *candidate == pane)
                .map(|(_, rect)| *rect)?;
            app.graph_pane_focused_member(pane)
                .filter(|id| contents.contains_key(id))
                .filter(|id| {
                    !tiles.iter().any(|(member, _)| member == id)
                        && !tiled_in_lens(id)
                        && !tile_paned(id)
                })
                .map(|node| (node, crate::surface::content_rect(cr)))
        });
    let chrome = Some(area);
    let mut surfaces = crate::surface::assemble(&base, &tiles, content, None);
    let mut appearance_roles: Vec<(uuid::Uuid, u64, Rect)> = pane_rects
        .iter()
        .filter_map(|(pane, rect)| match app.pane_content(*pane) {
            Some(PaneContent::Tile(node))
                if !overlay_open && tile_has_showing(app, contents, *pane, *node) =>
            {
                Some((*node, 0x1000_0000_0000_0000 | pane.0, *rect))
            },
            _ => None,
        })
        .collect();
    for (pane, rect) in &workbench_panes {
        let geom = app
            .workbench_for_pane(*pane)
            .and_then(|workbench| workbench.to_arrangement().1);
        for cell in
            crate::workbench_tiling::place_reading_workbench(app, *pane, geom.as_ref(), *rect).cells
        {
            if let Some(view) = cell.active_member()
                && let target = app.read_target(*pane, view)
                && has_showing(app, contents, target)
            {
                appearance_roles.push((
                    target.member,
                    crate::surface::appearance::workbench_appearance_role(*pane, view),
                    cell.body(),
                ));
            }
        }
    }
    if let Some((node, rect)) = content {
        let pane = focused_graph.expect("content inset has a graph pane");
        appearance_roles.push((node, 0x3000_0000_0000_0000 | pane.0, rect));
    }
    appearance_roles.extend(float_rects.iter().filter_map(|(pane, rect)| {
        match app.pane_content(*pane) {
            Some(PaneContent::Tile(node)) if tile_has_showing(app, contents, *pane, *node) => {
                Some((*node, 0x1000_0000_0000_0000 | pane.0, *rect))
            },
            _ => None,
        }
    }));
    for (id, rect) in float_rects {
        let Some(content) = app.pane_content(id).cloned() else {
            continue;
        };
        if let Some((_, outer, _)) = frame_floats.iter().find(|(pane, _, _)| *pane == id) {
            let kind = SurfaceKind::FloatFrame(id);
            surfaces.push(crate::surface::Surface {
                id: crate::surface::SurfaceId::for_kind(kind),
                kind,
                rect: *outer,
            });
        }
        let kind = match &content {
            PaneContent::Orrery => SurfaceKind::Graph(id),
            PaneContent::Tile(member) if tile_has_showing(app, contents, id, *member) => {
                SurfaceKind::Content(*member)
            },
            _ => SurfaceKind::Pane(id),
        };
        surfaces.push(crate::surface::Surface {
            id: crate::surface::SurfaceId::for_kind(kind),
            kind,
            rect,
        });
        if matches!(content, PaneContent::Workbench) && covered_read_pane != Some(id) {
            let geom = app
                .workbench_for_pane(id)
                .and_then(|w| w.to_arrangement().1);
            for cell in
                crate::workbench_tiling::place_reading_workbench(app, id, geom.as_ref(), rect).cells
            {
                if let Some(view) = cell.active_member()
                    && let target = app.read_target(id, view)
                    && has_showing(app, contents, target)
                {
                    let node = target.member;
                    let body = cell.body();
                    appearance_roles.push((
                        node,
                        crate::surface::appearance::workbench_appearance_role(id, view),
                        body,
                    ));
                    surfaces.push(crate::surface::Surface {
                        id: crate::surface::SurfaceId::content(node),
                        kind: SurfaceKind::Content(node),
                        rect: body,
                    });
                }
            }
        }
    }
    if let Some(rect) = chrome {
        surfaces.push(crate::surface::Surface {
            id: crate::surface::SurfaceId::CHROME,
            kind: SurfaceKind::Chrome,
            rect,
        });
    }
    crate::surface::appearance::assign_content_appearance_ids(&mut surfaces, 0, &appearance_roles);
    surfaces
}
