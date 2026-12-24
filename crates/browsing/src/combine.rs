use kernel::graph::Graph;
use kernel::graph::difference::{self, Ask};
use kernel::graph::revert::Part;
use kernel::graph::{CapturedDelta, replay_captured_deltas_onto};
use mere_records::keyed::{Merging, Records};

use serde::Deserialize;

use crate::records::{SESSION, Session};
use crate::{Browsing, VOCABULARY, shared_part, validate};

const READING_PLACE: [&str; 2] = ["web.scroll", "web.page_scale"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
}

pub struct Combined {
    pub graph: Graph,
    pub asks: Vec<Ask>,
}

fn apart(graph: &Graph) -> Result<(Graph, Records), String> {
    let records = VOCABULARY.read(graph)?;
    let mut pages = graph.clone();
    VOCABULARY.write(&mut pages, &Records::default())?;
    Ok((pages, records))
}

pub fn combine(shared: &[Graph], ours: &Graph, theirs: &Graph) -> Result<Combined, String> {
    let (mut graph, our_records) = apart(ours)?;
    let (their_pages, their_records) = apart(theirs)?;
    let shared = shared.iter().map(apart).collect::<Result<Vec<_>, _>>()?;
    let (pages, records): (Vec<_>, Vec<_>) = shared.into_iter().unzip();
    let nothing = Graph::new();
    let base = pages.first().unwrap_or(&nothing);
    let both = difference::combine(base, &graph, &their_pages);
    replay_captured_deltas_onto(&mut graph, both.edits);
    let merged = Browsing
        .merge(&records, &our_records, &their_records)
        .map_err(|conflict| format!("the saved records differ: {conflict:?}"))?;
    VOCABULARY.write(&mut graph, &merged)?;
    Ok(Combined {
        graph,
        asks: both.asks,
    })
}

pub fn settle(
    accepted: Option<&Graph>,
    ours: &Graph,
    heads: &[Graph],
    shared: &[Graph],
    choice: Option<Side>,
) -> Result<Combined, String> {
    let mut asks = Vec::new();
    let mut theirs = heads.first().ok_or("that session has no version")?.clone();
    for head in &heads[1..] {
        let both = combine(shared, &theirs, head)?;
        theirs = both.graph;
        asks.extend(both.asks);
    }
    let accepted = accepted.map(std::slice::from_ref).unwrap_or_default();
    let mut both = match choice {
        Some(Side::Theirs) => combine(accepted, &theirs, ours)?,
        _ => combine(accepted, ours, &theirs)?,
    };
    both.asks.extend(asks);
    let settled = |part: &Part| matches!(part, Part::Facet(_, facet) if READING_PLACE.contains(&facet.as_str()));
    both.asks
        .retain(|ask| choice.is_none() && !settled(&ask.part));
    validate(&both.graph)?;
    Ok(both)
}

pub fn about(graph: &Graph) -> Result<Option<Session>, String> {
    let records = VOCABULARY.read(graph)?;
    let held = records.0.get(SESSION);
    held.map(|body| Session::deserialize(body).map_err(|error| error.to_string()))
        .transpose()
}

pub fn outgoing(
    graph: &Graph,
    accepted: Option<&Graph>,
    mut session: Session,
) -> Result<Graph, String> {
    let mut shared = shared_part(graph)?;
    let mut records =
        accepted.map_or_else(|| Ok(Records::default()), |held| VOCABULARY.read(held))?;
    if let Some(held) = accepted.map(about).transpose()?.flatten()
        && held.name == session.name
    {
        session.changed_at_ms = held.changed_at_ms;
    }
    let body = serde_json::to_value(session).map_err(|error| error.to_string())?;
    records.0.insert(SESSION.into(), body);
    VOCABULARY.write(&mut shared, &records)?;
    Ok(shared)
}

pub fn incoming(sent: &Graph, live: &Graph, now: &Graph) -> Result<Vec<CapturedDelta>, String> {
    let ((sent, _), (now, _)) = (apart(sent)?, apart(now)?);
    Ok(difference::combine(&sent, live, &now).edits)
}
