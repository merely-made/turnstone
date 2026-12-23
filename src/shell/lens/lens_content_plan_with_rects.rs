use super::*;
use super::super::live_views::{has_showing, tile_has_showing};

pub(super) fn lens_content_plan_with_rects(
    app: &crate::app::App,
    contents: &super::super::NodeDocuments,
    ordinal: usize,
    w: u32,
    h: u32,
    frame_rects: Option<&[(PaneId, Rect)]>,
    frame_floats: &[(PaneId, Rect, Rect)],
) -> Vec<crate::surface::Surface> {
    let Some(Some(space)) = app.lenses.get(ordinal) else {
        return Vec::new();
    };
    let area = Rect::full(w.max(1), h.max(1));
    let workspace_area = crate::chrome_view::workspace_area_for_window(
        app.shell_chrome_config(),
        ordinal + 1,
        w.max(1),
        h.max(1),
    );
    let (pane_rects, divider_rects, float_rects): (
        Vec<(crate::panes::PaneId, Rect)>,
        Vec<(u32, Rect)>,
        Vec<(crate::panes::PaneId, Rect)>,
    ) = match app.blueprint_space(crate::action::SpaceRef::Lens(ordinal)) {
        Some(blueprint) => {
            let placements = crate::panes::place_space(blueprint, workspace_area, None);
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
    let mut base: Vec<(SurfaceKind, Rect)> = pane_rects
        .iter()
        .filter_map(|(id, rect)| {
            lens_pane_content(app, ordinal, *id).map(|content| (id, rect, content))
        })
        .map(|(id, rect, content)| {
            if matches!(content, PaneContent::Orrery) {
                (SurfaceKind::Graph(*id), *rect)
            } else if let PaneContent::Tile(m) = content
                && tile_has_showing(app, contents, *id, m)
            {
                (SurfaceKind::Content(m), *rect)
            } else {
                (SurfaceKind::Pane(*id), *rect)
            }
        })
        .collect();
    if app
        .blueprint_space(crate::action::SpaceRef::Lens(ordinal))
        .is_none()
    {
        base.insert(0, (SurfaceKind::Frame, area));
    }
    base.extend(
        divider_rects
            .iter()
            .map(|(index, rect)| (SurfaceKind::Divider(*index), *rect)),
    );
    let workbench_pane = pane_rects
        .iter()
        .find(|(id, _)| {
            matches!(
                lens_pane_content(app, ordinal, *id),
                Some(PaneContent::Workbench)
            )
        })
        .map(|(id, rect)| (*id, *rect));
    let tiles: Vec<(uuid::Uuid, Rect)> = workbench_pane
        .map(|(pane, rect)| {
            let geom = app
                .workbench_for_pane(pane)
                .and_then(|workbench| workbench.to_arrangement().1);
            crate::workbench_tiling::place_reading_workbench(app, pane, geom.as_ref(), rect)
                .cells
                .iter()
                .filter_map(|c| {
                    let target = app.read_target(pane, c.active_member()?);
                    has_showing(app, contents, target).then(|| (target.member, c.body()))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut surfaces = crate::surface::assemble(&base, &tiles, None, None);
    let mut appearance_roles = Vec::new();
    if let Some((pane, rect)) = workbench_pane {
        let geom = app
            .workbench_for_pane(pane)
            .and_then(|workbench| workbench.to_arrangement().1);
        for cell in
            crate::workbench_tiling::place_reading_workbench(app, pane, geom.as_ref(), rect).cells
        {
            if let Some(view) = cell.active_member()
                && let target = app.read_target(pane, view)
                && has_showing(app, contents, target)
            {
                appearance_roles.push((
                    target.member,
                    crate::surface::appearance::workbench_appearance_role(pane, view),
                    cell.body(),
                ));
            }
        }
    }
    appearance_roles.extend(pane_rects.iter().filter_map(|(pane, rect)| {
        match lens_pane_content(app, ordinal, *pane) {
            Some(PaneContent::Tile(node)) if tile_has_showing(app, contents, *pane, node) => {
                Some((node, 0x1000_0000_0000_0000 | pane.0, *rect))
            },
            _ => None,
        }
    }));
    appearance_roles.extend(
        float_rects.iter().filter_map(|(pane, rect)| {
            match lens_pane_content(app, ordinal, *pane) {
                Some(PaneContent::Tile(node)) if tile_has_showing(app, contents, *pane, node) => {
                    Some((node, 0x1000_0000_0000_0000 | pane.0, *rect))
                },
                _ => None,
            }
        }),
    );
    for (id, rect) in float_rects {
        let Some(content) = lens_pane_content(app, ordinal, id) else {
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
        if matches!(content, PaneContent::Workbench) {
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
    crate::surface::appearance::assign_content_appearance_ids(
        &mut surfaces,
        ordinal as u32 + 1,
        &appearance_roles,
    );
    surfaces
}
