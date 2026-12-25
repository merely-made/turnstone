use kernel::graph::Graph;
use kernel::graph::difference::{self, Ask};
use kernel::graph::revert::Part;
use kernel::graph::{CapturedDelta, replay_captured_deltas_onto};
use mere_records::keyed::{Merging, Records};

use periplus::FacetId;
use serde::Deserialize;
use std::collections::BTreeSet;

use crate::beside::Beside;
use crate::records::{SESSION, Session};
use crate::{Browsing, SAVED_SOURCES, VOCABULARY, shared_part, validate};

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
    let (ours_pages, our_records) = apart(ours)?;
    let mut graph = ours_pages.clone();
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
    let mut asks = both.asks;
    let from = [base, &ours_pages, &their_pages];
    asks.retain(|ask| !every_source(from, &mut graph, &ask.part));
    Ok(Combined { graph, asks })
}

fn every_source(from: [&Graph; 3], graph: &mut Graph, part: &Part) -> bool {
    let Part::Facet(page, facet) = part else {
        return false;
    };
    if facet.as_str() != SAVED_SOURCES {
        return false;
    }
    let facet = FacetId::new(SAVED_SOURCES);
    let named = from.map(|graph| {
        let held = graph.facets().get(page, &facet);
        held.map_or(Ok(Vec::new()), Vec::<String>::deserialize)
    });
    let [Ok(mut all), Ok(ours), Ok(theirs)] = named else {
        return false;
    };
    let count = |list: &[String], name: &str| list.iter().filter(|held| *held == name).count();
    let mentioned: BTreeSet<_> = ours.iter().chain(&theirs).collect();
    for name in mentioned {
        let wanted = count(&ours, name).max(count(&theirs, name));
        for _ in count(&all, name)..wanted {
            all.push(name.clone());
        }
    }
    let edit = CapturedDelta::ReplaySetNodeFacetById {
        node_id: page.to_string(),
        facet: SAVED_SOURCES.into(),
        value_json: serde_json::json!(all).to_string(),
    };
    replay_captured_deltas_onto(graph, vec![edit]);
    true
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
    beside: impl Into<Beside>,
) -> Result<Graph, String> {
    let mut beside = beside.into();
    let mut shared = shared_part(graph)?;
    let mut records =
        accepted.map_or_else(|| Ok(Records::default()), |held| VOCABULARY.read(held))?;
    if let Some(held) = accepted.map(about).transpose()?.flatten()
        && held.name == beside.session.name
    {
        beside.session.changed_at_ms = held.changed_at_ms;
    }
    beside.onto(&mut records)?;
    VOCABULARY.write(&mut shared, &records)?;
    Ok(shared)
}

pub fn incoming(sent: &Graph, live: &Graph, now: &Graph) -> Result<Vec<CapturedDelta>, String> {
    let ((sent, _), (now, _)) = (apart(sent)?, apart(now)?);
    Ok(difference::combine(&sent, live, &now).edits)
}
