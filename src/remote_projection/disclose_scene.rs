use super::*;

pub(crate) fn disclose_scene(
    graph: &kernel::graph::Graph,
    focused: Option<NodeKey>,
    card_extent: (f32, f32),
    spiral: sceno::Spiral,
) -> cartography::CoveredScene {
    let extents: HashMap<NodeKey, (f32, f32)> =
        graph.nodes().map(|(key, _)| (key, card_extent)).collect();
    let signals = cartography::canvas::ChannelRegistry::new().disclose(
        graph,
        &[cartography::ORDER_RECENCY, cartography::WEIGHT_RECENCY],
        focused,
    );
    let mut mapped = cartography::project_spiral_score(
        graph,
        &signals,
        cartography::ORDER_RECENCY,
        Some(&extents),
        focused,
    );
    mapped.score.arrangement = Arrangement::Spiral(spiral);
    let solved = scenomise::solve(&mapped.score);
    let cartography::CoveredScene {
        mut scene,
        coverage,
    } = cartography::scene_from_projection(
        &mapped.projection,
        |key| {
            graph
                .get_node(key)
                .expect("projection key came from the live graph")
                .id
                .to_string()
        },
        |key| extents.get(&key).copied(),
    );
    for ((item, score_item), solved_item) in scene
        .items
        .iter_mut()
        .zip(mapped.score.items.iter())
        .zip(solved.items.iter())
    {
        item.transform = solved_item.transform;
        item.representation = score_item.representation.clone();
        item.layer = score_item.layer;
        item.visible = score_item.visible;
    }
    scene.bounds = solved.bounds;
    scene.generation = mapped.score.generation;
    scenomise::relation_forms::refresh_scene(&mut scene);
    cartography::CoveredScene { scene, coverage }
}
