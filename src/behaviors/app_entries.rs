use super::*;

pub(super) fn app_entries(app: &App, author_from: Option<(usize, &str)>) -> Vec<CommittedEntry> {
    let base = app.events_len() - app.unseen_events().len();
    app.unseen_events()
        .iter()
        .enumerate()
        .filter_map(|(offset, event)| {
            let index = base + offset;
            let author = match author_from {
                Some((from, subject)) if index >= from => subject,
                _ => mere::model::author::USER_AUTHOR,
            };
            let scope = app_event_scope(event)?;
            let ordinal = app.events_base() + index as u64 + 1;
            Some(CommittedEntry::new(ordinal, author, vec![scope]))
        })
        .collect()
}
