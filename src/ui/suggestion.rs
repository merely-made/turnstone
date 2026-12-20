use super::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Suggestion {
    Node {
        id: Uuid,
        url: String,
        label: String,
        host: String,
    },
    Go { url: String },
    Act {
        label: String,
        action: crate::action::Action,
    },
    Recall {
        url: String,
        title: Option<String>,
        at_ms: u64,
    },
    Web {
        query: String,
        target: Option<super::web_search::WebTarget>,
    },
    Hint(&'static str),
    Prompt(String),
}
