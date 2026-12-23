use super::*;

/// The nodes an author's journal entries after `cursor` touched, in any graph.
pub fn changed_nodes(app: &App, cursor: u64, author: &str) -> Vec<String> {
    let Ok(journal) = app.journal.lock() else {
        return Vec::new();
    };
    let nodes: std::collections::BTreeSet<String> = journal
        .entries()
        .iter()
        .rev()
        .take_while(|entry| entry.seq > cursor)
        .filter(|entry| entry.author.id == author)
        .flat_map(|entry| match app.graph_runtimes.canvas(entry.origin.graph) {
            Some(canvas) => touched_surface_ids(canvas.graph(), &entry.delta),
            None => touched_ids(&entry.delta).into_iter().map(str::to_owned).collect(),
        })
        .collect();
    nodes.into_iter().collect()
}
