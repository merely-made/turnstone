use super::*;
use std::collections::{HashMap, HashSet};

fn subject(action: &Action, runtime_panes: &[String]) -> Option<String> {
    let short = |id: String| id[..8].to_string();
    match action {
        Action::RunPackCommand { id } => Some(id.clone()),
        Action::SummonPane(kind) if runtime_panes.iter().any(|id| id == kind.as_str()) => {
            Some(kind.as_str().to_string())
        },
        Action::SwitchSession(id) => Some(short(id.as_uuid().to_string())),
        Action::RunDenizen { member }
        | Action::UninstallDenizen { member }
        | Action::GoBackDenizen { member }
        | Action::SetLetInPaused { who: crate::let_in::LetIn::Resident(member), .. } => {
            Some(short(member.to_string()))
        },
        _ => None,
    }
}

pub(super) fn tell_rows_apart(rows: Vec<(String, Action)>) -> Vec<(String, Action)> {
    let mut first: HashMap<&str, &Action> = HashMap::new();
    let mut shared: HashSet<String> = HashSet::new();
    for (label, action) in &rows {
        if *first.entry(label).or_insert(action) != action {
            shared.insert(label.clone());
        }
    }
    if shared.is_empty() {
        return rows;
    }
    let runtime_panes = crate::panes::runtime_pane_ids();
    rows.into_iter()
        .map(|(label, action)| {
            let subject = shared
                .contains(&label)
                .then(|| subject(&action, &runtime_panes))
                .flatten();
            match subject {
                Some(subject) => (format!("{label} \u{00b7} {subject}"), action),
                None => (label, action),
            }
        })
        .collect()
}
