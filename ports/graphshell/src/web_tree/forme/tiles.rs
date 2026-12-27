use super::*;
use crate::web_tree::{location, query_view, reading, stage};

fn offer_link_values(page: &TreePage, member: Uuid, links: Vec<String>) {
    let Ok(mut canvas) = page.shared.canvas.try_borrow_mut() else {
        return;
    };
    if !canvas.suggestion_settings().on || canvas.has_offered_links(member) {
        return;
    }
    canvas.offer_page_links(member, links);
    page.shared.dirty.set(true);
}

struct ReadingTile {
    document: Uuid,
    address: String,
    title: String,
    tags: Vec<String>,
}

fn tile_faces(
    tree: &TileTree,
    metadata: &std::collections::BTreeMap<Uuid, ReadingTile>,
    out: &mut std::collections::HashMap<workbench::TileId, String>,
) {
    match tree {
        TileTree::Stack(stack) => {
            for tile in &stack.tabs {
                if let ContentSource::Open { id, .. } = &tile.content
                    && let Ok(member) = id.parse::<Uuid>()
                    && let Some(reading) = metadata.get(&member)
                {
                    out.insert(
                        tile.id,
                        cartography::canvas::inline_face_url(&reading.address),
                    );
                }
            }
        },
        TileTree::Split { children, .. } => {
            for child in children {
                tile_faces(&child.tree, metadata, out);
            }
        },
    }
}

fn tile_members(tree: &TileTree, out: &mut Vec<Uuid>) {
    match tree {
        TileTree::Stack(stack) => {
            for tile in &stack.tabs {
                if let ContentSource::Open { id, .. } = &tile.content
                    && let Ok(id) = id.parse()
                {
                    out.push(id);
                }
            }
        },
        TileTree::Split { children, .. } => {
            for child in children {
                tile_members(&child.tree, out);
            }
        },
    }
}

pub(in crate::web_tree) fn workbench(page: &TreePage) -> Option<Child> {
    let pane = page.forme.as_ref().filter(|p| p.reading_visible())?;
    let displayed = pane.candidate.as_ref().unwrap_or_else(|| pane.model());
    let (tree, tile_metadata) = {
        let canvas = page.shared.canvas.borrow();
        let graph = canvas.graph();
        let tree = pane.stage.reading_tree(displayed, graph);
        let mut metadata = std::collections::BTreeMap::new();
        if let Some(tree) = &tree {
            let mut members = Vec::new();
            tile_members(tree, &mut members);
            for member in members {
                let document = displayed.document_for_view(member);
                let Some((key, node)) = graph.get_node_by_id(document) else {
                    continue;
                };
                let mut tags: Vec<_> = graph
                    .node_content_tags(key)
                    .unwrap_or_default()
                    .into_iter()
                    .collect();
                tags.sort();
                metadata.insert(
                    member,
                    ReadingTile {
                        document,
                        address: node.url().to_owned(),
                        title: node.title.clone(),
                        tags,
                    },
                );
            }
        }
        (tree, metadata)
    };
    Some(match tree {
        None => turnstone::panes::empty_read("Panes and Read selected"),
        Some(tree) => {
            let compact = matches!(tree, TileTree::Stack(_))
                && matches!(
                    &displayed.geometry,
                    Some(platen::TreeGeometry::Split { .. })
                );
            let mut faces = std::collections::HashMap::new();
            tile_faces(&tree, &tile_metadata, &mut faces);
            let moving = pane.moving;
            let locked = pane.model().locked || pane.backend.is_read_only();
            let reading_shared = page.shared.clone();
            let reading_store = page.product.as_ref().and_then(|p| p.retained_store());
            let mut query_appearances = std::collections::BTreeMap::new();
            let mut appearances = std::collections::BTreeMap::new();
            reading::prepare(page);
            for member in reading::active_members(&tree) {
                let document = displayed.document_for_view(member);
                if let Some(snapshot) = query_view::appearance(page, document) {
                    query_appearances.insert(member, snapshot);
                    continue;
                }
                let (appearance, links) = {
                    let canvas = page.shared.canvas.borrow();
                    let graph = canvas.graph();
                    let Some((_, node)) = graph.get_node_by_id(document) else {
                        continue;
                    };
                    let address = node.url();
                    let appearance = if matches!(
                        mere_document_lanes::retained_clip::request(address),
                        Ok(Some(mere_document_lanes::retained_clip::ClipRequest::Read(
                            _
                        )))
                    ) {
                        Some(reading::clip_appearance(
                            &reading_shared,
                            member,
                            address,
                            reading_store.clone(),
                        ))
                    } else if let Some(file) =
                        reading::picked::appearance(&reading_shared, member, document, address)
                    {
                        Some(file)
                    } else {
                        node.body.as_deref().map(|body| {
                            reading::appearance_parts(
                                &reading_shared,
                                member,
                                address,
                                &node.title,
                                node.media_type.as_deref().unwrap_or("text/plain"),
                                body,
                            )
                        })
                    };
                    let links =
                        if canvas.suggestion_settings().on && !canvas.has_offered_links(document) {
                            node.body.as_deref().map(|body| {
                                gather::page_links::html_links(
                                    address,
                                    node.media_type.as_deref(),
                                    body,
                                )
                            })
                        } else {
                            None
                        };
                    (appearance, links)
                };
                if let Some(links) = links {
                    offer_link_values(page, document, links);
                }
                if let Some(appearance) = appearance {
                    appearances.insert(member, appearance);
                }
            }
            let reading_toolbars: std::collections::BTreeMap<_, _> = pane
                .model()
                .members()
                .iter()
                .map(|member| (*member, reading::toolbar_snapshot(page, *member)))
                .collect();
            let tab_visibility: std::collections::BTreeMap<_, _> = displayed
                .layout()
                .slot_views()
                .flat_map(|stack| {
                    let visible =
                        compact || cambium::TabStripPolicy::Multiple.visible(stack.members.len());
                    stack
                        .members
                        .iter()
                        .copied()
                        .map(move |member| (member, visible))
                        .collect::<Vec<_>>()
                })
                .collect();
            let tile_metadata = Rc::new(tile_metadata);
            let query_appearances = Rc::new(query_appearances);
            let appearances = Rc::new(appearances);
            let reading_toolbars = Rc::new(reading_toolbars);
            let tab_visibility = Rc::new(tab_visibility);
            let local = stage::active(page) && !page.shared.remote_is_shown();
            let reading = move |tile: &Tile| -> Slot<TreePage, ()> {
                let ContentSource::Open { id, .. } = &tile.content else {
                    return Slot::Hole;
                };
                let Some(member) = id.parse::<Uuid>().ok() else {
                    return Slot::View(Box::new(el("p", "This access is no longer present")));
                };
                let Some(metadata) = tile_metadata.get(&member) else {
                    return Slot::View(Box::new(el("p", "This access is no longer present")));
                };
                let title = metadata.title.clone();
                let address = metadata.address.clone();
                let mut controls: Vec<Child> = Vec::new();
                if !metadata.tags.is_empty() {
                    controls.push(Box::new(
                        el("p", metadata.tags.join(" · ")).attr("class", "shell-reading-status"),
                    ));
                }
                controls.push(reading::toolbar(
                    member,
                    reading_toolbars[&member].clone(),
                    tab_visibility.get(&member).copied().unwrap_or(false),
                ));
                if let Some(snapshot) = query_appearances.get(&member) {
                    controls.push(query_view::render(snapshot.clone()));
                }
                if let Some(appearance) = appearances.get(&member) {
                    controls.push(reading::render(appearance.clone()));
                } else if local && !query_appearances.contains_key(&member) {
                    controls.push(location::address_only(metadata.document, &address));
                }
                if !locked {
                    controls.push(Box::new(
                        button("Move tile", move |p: &mut TreePage, _| {
                            begin_move(p, member);
                        })
                        .attr("data-forme-move", "true")
                        .attr(
                            "data-forme-control",
                            json!([address.as_str(), "move"]).to_string(),
                        )
                        .attr("aria-label", format!("Move tile: {title}")),
                    ));
                    if moving.is_some_and(|m| m != member) {
                        for (label, edge) in [
                            ("Preview left", workbench::Edge::Left),
                            ("Preview right", workbench::Edge::Right),
                            ("Preview above", workbench::Edge::Top),
                            ("Preview below", workbench::Edge::Bottom),
                        ] {
                            controls.push(Box::new(
                                button(label, move |p: &mut TreePage, _| preview(p, member, edge))
                                    .attr("data-forme-preview", format!("{edge:?}").to_lowercase())
                                    .attr(
                                        "data-forme-control",
                                        json!([
                                            address.as_str(),
                                            format!("{edge:?}").to_lowercase()
                                        ])
                                        .to_string(),
                                    )
                                    .attr("aria-label", format!("{label}: {title}")),
                            ));
                        }
                    }
                }
                Slot::View(Box::new(
                    el("article", controls)
                        .attr(
                            "class",
                            if appearances.contains_key(&member) {
                                "reading-pane retained-reading-pane"
                            } else {
                                "reading-pane"
                            },
                        )
                        .attr("aria-label", format!("Reading access {title}"))
                        .attr("data-forme-access", member.to_string())
                        .attr("data-forme-address", address),
                ))
            };
            Box::new(
                cambium::on_key(
                    el(
                        "div",
                        cambium::frisket_with_faces(
                            &tree,
                            None,
                            &|_| None,
                            &|tile| faces.get(&tile).cloned(),
                            cambium::TabStripPolicy::Multiple,
                            move |page, event| {
                                if compact
                                    && matches!(
                                        event,
                                        TileEvent::Dragged {
                                            to: workbench::DropTarget::Stack { .. },
                                            ..
                                        }
                                    )
                                {
                                    return;
                                }
                                tile_event(page, event)
                            },
                            reading,
                        ),
                    ),
                    |p: &mut TreePage, event| {
                        if shortcut(p, &event) {
                            event.prevent_default();
                            event.stop_propagation();
                        }
                    },
                )
                .attr("class", "forme-workbench cambium-document-rail"),
            )
        },
    })
}
