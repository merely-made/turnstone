use super::*;

pub fn context_for(entries: &[CommittedEntry], wake: &servitor::Wake) -> TriggerContext {
    let woken_by = wake
        .matched
        .iter()
        .filter_map(|seq| entries.iter().find(|entry| entry.seq == *seq))
        .map(|entry| TriggerEntry {
            seq: entry.seq,
            author: entry.author.clone(),
            nodes: entry
                .scopes
                .iter()
                .filter_map(|scope| scope.segments().last().cloned())
                .collect(),
        })
        .collect();
    TriggerContext { woken_by }
}
