use super::*;
use crate::linked_queries::{Change, Proposal, Reach};
use turnstone_ontology::RecordLink;

fn row(subject: &str) -> (String, RecordLink) {
    let link = RecordLink {
        subject: subject.into(),
        predicate: "cites".into(),
        object: "urn:work".into(),
    };
    ("urn:source".into(), link)
}

fn rows(app: &App) -> Vec<String> {
    let mut rows = Vec::new();
    app.linked_query_rows(&mut |text, _| rows.push(text));
    rows
}

#[test]
fn a_proposal_says_what_would_change_and_cancel_drops_it() {
    let mut app = App::test_stub();
    let profile = selected_profile().unwrap();
    let query = ViewQuery::Incoming {
        record: "urn:work".into(),
    };
    let sources = vec!["urn:source".to_string()];
    let view = SavedView::new("Citations".into(), "here".into(), sources, query, profile).unwrap();
    app.research_search.linked.outcome.proposal = Some(Box::new(Proposal {
        view,
        keys: Vec::new(),
        catalog: "revision".into(),
        change: Change {
            kept: vec![row("urn:kept")],
            added: Vec::new(),
            removed: vec![row("urn:gone")],
        },
        reach: vec![Reach {
            view: "Other citations".into(),
            change: Some(Change {
                added: vec![row("urn:new")],
                ..Default::default()
            }),
        }],
        editions: Vec::new(),
    }));
    let shown = rows(&app);
    for text in [
        "Preview · 2 matches become 1 · 1 the same",
        "Would leave · urn:gone → cites → urn:work",
        "Also changes saved query · Other citations · 1 added, 0 would leave",
        "Cancel, change nothing",
    ] {
        assert!(shown.iter().any(|row| row == text), "{text} in {shown:#?}");
    }
    let effects = app.linked_query_command(Command::CancelProposal);
    assert!(
        matches!(effects[..], [Effect::Redraw]),
        "nothing is asked of the store"
    );
    assert!(app.research_search.linked.outcome.proposal.is_none());
}
