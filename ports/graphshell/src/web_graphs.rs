use cartography::canvas::{Canvas, project_canvas_strategy};
use kernel::geometry::PortablePoint;
use kernel::graph::Graph;
use kernel::graph::RelationClaim;
use kernel::graph::apply::{add_node, assert_relation};
use mere::profile::core::ids as core_ids;
use uuid::Uuid;

pub(crate) const LAYOUT: &str = "phyllotaxis.default";

pub(crate) fn requested() -> Option<(usize, u64)> {
    let search = web_sys::window()?.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    let nodes = params.get("nodes")?.parse().ok()?;
    let seed = params
        .get("seed")
        .and_then(|seed| seed.parse().ok())
        .unwrap_or(1);
    Some((nodes, seed))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Links {
    All,
    Tree,
    None,
}

pub(crate) fn links() -> Links {
    let requested = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("links"));
    match requested.as_deref() {
        Some("tree") => Links::Tree,
        Some("none") => Links::None,
        _ => Links::All,
    }
}

pub(crate) fn generated(nodes: usize, seed: u64, links: Links) -> Graph {
    let mut graph = Graph::new();
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let keys: Vec<_> = (0..nodes)
        .map(|index| {
            let id = Uuid::from_u128((u128::from(seed) << 64) | index as u128);
            add_node(
                &mut graph,
                Some(id),
                format!("https://node-{index}.generated.test/"),
                PortablePoint::new(0.0, 0.0),
            )
        })
        .collect();
    let link = || RelationClaim::of(core_ids::REL_HYPERLINK);
    for index in 1..nodes {
        let earlier = (next() % index as u64) as usize;
        if links != Links::None {
            assert_relation(&mut graph, keys[index], keys[earlier], link());
        }
    }
    if links == Links::All && nodes > 1 {
        for _ in 0..nodes / 2 {
            let from = (next() % nodes as u64) as usize;
            let to = (next() % nodes as u64) as usize;
            if from != to {
                assert_relation(&mut graph, keys[from], keys[to], link());
            }
        }
    }
    graph
}

fn graph_canvas(graph: Graph) -> Canvas {
    match crate::web_physics_worker::transport() {
        Some(transport) => Canvas::with_graph_remote(graph, transport),
        None => Canvas::with_graph(graph),
    }
}

pub(crate) fn placed_canvas(
    graph: Graph,
    positions: &[(kernel::graph::NodeKey, PortablePoint)],
    width: u32,
    height: u32,
) -> Canvas {
    let mut canvas = graph_canvas(graph);
    canvas.resize(width, height);
    canvas.set_layout_strategy(Some(LAYOUT.to_string()));
    canvas.apply_strategy_positions(positions);
    canvas.fit_to_content();
    canvas.set_territory_field(true);
    canvas.set_graph_grammar(true);
    canvas
}

pub(crate) fn prepared_canvas(graph: Graph, width: u32, height: u32) -> Canvas {
    let mut canvas = graph_canvas(graph);
    canvas.resize(width, height);
    canvas.set_layout_strategy(Some(LAYOUT.to_string()));
    let (registry, graph) = canvas.registry_and_graph();
    let positions = project_canvas_strategy(
        registry, LAYOUT, graph, None, width, height, None, None, true,
    );
    canvas.apply_strategy_positions(&positions);
    canvas.fit_to_content();
    canvas.set_territory_field(true);
    canvas.set_graph_grammar(true);
    canvas
}
