use super::*;

pub(in super::super) fn render(
    snapshot: (Result<QueryProjection, String>, Option<(Uuid, String)>),
) -> Child {
    let (projection, scope) = snapshot;
    let projection = match projection {
        Ok(p) => Rc::new(p),
        Err(e) => return Box::new(el("p", e).attr("role", "alert")),
    };
    let mut positions = vec![];
    let mut row = [0usize; 2];
    for node in &projection.nodes {
        let column = if node.identity.stratum == GraphStratum::Resource {
            0
        } else {
            1
        };
        positions.push((
            node.identity,
            20.0 + column as f64 * 350.0,
            20.0 + row[column] as f64 * 170.0,
        ));
        row[column] += 1;
    }
    let mut diagram: Vec<Child> = vec![];
    let links = presented_links(&projection);
    let mut add_stroke =
        |relation: &QueryRelation,
         cue,
         label: String,
         data_kind: String,
         link_attrs: Option<(LinkKey, LinkMarks, usize)>| {
            let Some((_, ax, ay)) = positions.iter().find(|(id, ..)| *id == relation.from) else {
                return;
            };
            let Some((_, bx, by)) = positions.iter().find(|(id, ..)| *id == relation.to) else {
                return;
            };
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx.hypot(dy);
            let angle = dy.atan2(dx).to_degrees();
            let pieces: Vec<Child> = model::stroke_parts(cue, length).into_iter().map(|part| {
                Box::new(el("div", ()).attr("aria-hidden", "true").attr("style", format!(
                    "display:block;position:absolute;left:{}px;top:{}px;width:{}px;height:{}px;background:currentColor;border-radius:{}px",
                part.offset, part.top, part.width, part.height, if part.rounded { 1.5 } else { 0.0 }
            ))) as Child
        }).collect();
            let mut stroke = el("div", pieces)
            .attr("role", "img")
            .attr("aria-label", label)
            .attr("data-query-relation", data_kind)
            .attr("style", format!("position:absolute;left:{}px;top:{}px;width:{length}px;height:3px;transform-origin:0 0;transform:rotate({angle}deg)", ax+145.0, ay+48.0));
            if let Some((key, marks, strength)) = link_attrs {
                stroke = stroke
                    .attr("data-link-key", key.stable_id())
                    .attr("data-link-forward", marks.forward.to_string())
                    .attr("data-link-reverse", marks.reverse.to_string())
                    .attr("data-link-opposed", marks.opposed.to_string())
                    .attr("data-link-strength", strength.to_string());
            }
            diagram.push(Box::new(stroke));
        };
    for link in &links {
        let relation = &projection.relations[link.representative];
        let kind = match link.key.stratum {
            LinkStratum::Resource => model::VisualRelationKind::ResourceLink,
            LinkStratum::Surface => model::VisualRelationKind::SurfaceLink,
        };
        let label = format!(
            "{}: {} to {}; {} held contributions; forward {}, reverse {}, opposed {}",
            kind.label(),
            link.key.first,
            link.key.second,
            link.strength,
            link.marks.forward,
            link.marks.reverse,
            link.marks.opposed
        );
        add_stroke(
            relation,
            kind.cue(&projection.spec.styles),
            label,
            format!("{kind:?}"),
            Some((link.key.clone(), link.marks, link.strength)),
        );
    }
    for relation in projection
        .relations
        .iter()
        .filter(|relation| relation.kind == model::VisualRelationKind::ShownBinding)
    {
        add_stroke(
            relation,
            relation.kind.cue(&projection.spec.styles),
            format!(
                "{}: {:?} {} to {:?} {}",
                relation.kind.label(),
                relation.source_from.stratum,
                relation.source_from.id,
                relation.source_to.stratum,
                relation.source_to.id
            ),
            format!("{:?}", relation.kind),
            None,
        );
    }
    for (node, (_, x, y)) in projection.nodes.iter().zip(&positions) {
        let mut content: Vec<Child> = vec![
            Box::new(el("strong", node.title.clone())),
            Box::new(
                el(
                    "p",
                    format!("{:?} · {}", node.identity.stratum, node.identity.id),
                )
                .attr("style", "font-size:10px;overflow-wrap:anywhere"),
            ),
        ];
        if node.identity.stratum == GraphStratum::Resource {
            if node.held_accesses.is_empty() {
                content.push(Box::new(el("span", "No held appearance")));
            }
            for (ordinal, access) in node.held_accesses.iter().enumerate() {
                let access = *access;
                let label = projection
                    .nodes
                    .iter()
                    .find(|n| n.identity == QueryNodeId::surface(access))
                    .map(|n| n.title.clone())
                    .unwrap_or_else(|| format!("appearance {}", ordinal + 1));
                let resource = node.identity.id;
                let source = projection.clone();
                let scope = scope.clone();
                content.push(Box::new(button(
                    format!("Open {label}"),
                    move |p: &mut TreePage, _| {
                        let result = p
                            .product
                            .as_ref()
                            .ok_or("Source unavailable".into())
                            .and_then(|product| {
                                if product.retained_scope() != scope {
                                    return Err("Query appearance belongs to another owner".into());
                                }
                                source.access_for(product.source_graph()?, resource, access)
                            });
                        match result {
                            Ok(()) => super::super::forme::open_retained(p, access),
                            Err(e) => p.query_views.editor.notice(e),
                        }
                    },
                )));
            }
        }
        diagram.push(Box::new(el("article", content).attr("aria-label", format!("{:?}: {}", node.identity.stratum, node.title)).attr("style", format!("position:absolute;z-index:1;left:{x}px;top:{y}px;width:290px;height:140px;overflow:auto;border:1px solid currentColor;background:var(--tabard-color-surface);padding:6px;overflow-wrap:anywhere"))));
    }
    let coverage = if projection.coverage.limits.is_empty() {
        "No known gaps in the supplied graph.".to_owned()
    } else {
        format!(
            "Known coverage limits: {}.",
            projection
                .coverage
                .limits
                .iter()
                .map(|limit| {
                    match limit.count {
                        Some(count) => format!("{} ({count})", limit.reason),
                        None => limit.reason.clone(),
                    }
                })
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let mut children: Vec<Child> = vec![
        Box::new(el("h3", projection.spec.title.clone())),
        Box::new(el(
            "p",
            format!(
                "Resources selected: {}. Unavailable: {}. Source revision: {}. {coverage}",
                projection.members.len(),
                projection.missing_resources.len(),
                projection.source_revision
            ),
        )),
        Box::new(el(
            "p",
            format!(
                "Resource links: {}. Surface links: {}. Cross-stratum edges: {}. Shown bindings have zero hop cost.",
                projection.spec.styles.resource_link.css(),
                projection.spec.styles.surface_link.css(),
                projection.spec.styles.cross_stratum_edge.css()
            ),
        )),
        Box::new(el("div", diagram).attr(
            "style",
            format!(
                "position:relative;min-width:700px;height:{}px",
                row[0].max(row[1]) * 170 + 30
            ),
        )),
    ];
    for link in &links {
        let source = projection.clone();
        let lease = scope.clone();
        let key = link.key.clone();
        let representative = projection.relations[link.representative].clone();
        let direction = match (link.marks.forward, link.marks.reverse) {
            (true, true) => "↔",
            (true, false) => "→",
            (false, true) => "←",
            (false, false) => "—",
        };
        let opposed = if link.marks.opposed {
            " · opposed"
        } else {
            ""
        };
        children.push(Box::new(button(
            format!(
                "Open {:?} link {} {} {} · {} held contributions{}",
                key.stratum, key.first, direction, key.second, link.strength, opposed
            ),
            move |p: &mut TreePage, _| {
                let result = p
                    .product
                    .as_ref()
                    .ok_or_else(|| "Source unavailable".to_owned())
                    .and_then(|product| {
                        if product.retained_scope() != lease
                            || !source.is_current(product.source_graph()?)
                        {
                            return Err("Query link belongs to an obsolete source".into());
                        }
                        let graph = product.source_graph()?;
                        let (first, second) = match key.stratum {
                            LinkStratum::Surface => (
                                representative.source_from.id,
                                representative.source_to.id,
                            ),
                            LinkStratum::Resource => {
                                let from = source
                                    .nodes
                                    .iter()
                                    .find(|node| {
                                        node.identity == representative.source_from
                                    })
                                    .and_then(|node| node.held_accesses.first())
                                    .copied()
                                    .ok_or("Resource link has no held appearance at its first endpoint")?;
                                let to = source
                                    .nodes
                                    .iter()
                                    .find(|node| node.identity == representative.source_to)
                                    .and_then(|node| node.held_accesses.first())
                                    .copied()
                                    .ok_or("Resource link has no held appearance at its second endpoint")?;
                                source.access_for(graph, representative.source_from.id, from)?;
                                source.access_for(graph, representative.source_to.id, to)?;
                                (from, to)
                            },
                        };
                        Ok(graphshell::link_inspection::LinkTarget::new(first, second))
                    });
                match result {
                    Ok(target) => {
                        if p.inspected_link != Some(target) {
                            p.opened_link_layout = None;
                            p.opened_link_error = None;
                            p.inspected_statement = None;
                            p.inspected_link_member = None;
                        }
                        p.inspected_link = Some(target);
                        p.set_tools(true);
                        p.query_views.editor.notice("Opened source link reading");
                        p.shared.dirty.set(true);
                    },
                    Err(error) => p.query_views.editor.notice(error),
                }
            },
        )));
        children.push(Box::new(el(
            "p",
            format!(
                "{:?} link · {} merged projection rows · forward {} · reverse {} · opposed {} · strength {}",
                link.key.stratum,
                link.rows,
                link.marks.forward,
                link.marks.reverse,
                link.marks.opposed,
                link.strength
            ),
        )));
    }
    for relation in projection
        .relations
        .iter()
        .filter(|relation| relation.kind == model::VisualRelationKind::ShownBinding)
    {
        children.push(Box::new(el(
            "p",
            format!(
                "{} · {:?} {} → {:?} {} · hop cost {}",
                relation.kind.label(),
                relation.source_from.stratum,
                relation.source_from.id,
                relation.source_to.stratum,
                relation.source_to.id,
                relation.hop_cost
            ),
        )));
    }
    let source = projection.clone();
    children.push(Box::new(button(
        "Freeze current query selection",
        move |p: &mut TreePage, _| {
            let result = scope
                .as_ref()
                .ok_or_else(|| String::from("Query owner unavailable"))
                .and_then(|scope| {
                    p.product
                        .as_mut()
                        .ok_or_else(|| String::from("Saved graph unavailable"))?
                        .freeze_query(scope, &source)
                });
            match result {
                Ok(correlation) => {
                    p.query_views.pending_freeze = Some(correlation);
                    p.query_views.editor.notice("Saving frozen selection…");
                },
                Err(e) => p.query_views.editor.notice(e),
            }
        },
    )));
    Box::new(
        el("section", children)
            .attr("aria-label", "Query graph")
            .attr("style", "overflow:auto;max-height:650px"),
    )
}
