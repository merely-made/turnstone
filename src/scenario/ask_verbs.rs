// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The scenario verbs that drive Asks (synthesis D38): `assert ask open|closed`,
//! `assert ask-count <n>`, `assert ask-text <text>` and `focus ask`. `type`,
//! `insert` and `key` reach the Ask holding the keys through the shell, and a
//! button in a tile's Ask band is clicked with the workbench selector
//! (`click surface:workbench role:button Deny`).

use super::Step;

/// `focus <what>`. `None` when `what` is not an Ask.
pub(super) fn parse_focus(what: &str) -> Option<Step> {
    (what == "ask").then_some(Step::FocusAsk)
}

/// `assert <what> <arg>`. `None` when `what` is not an Ask assertion.
pub(super) fn parse_assert(what: &str, arg: &str) -> Option<Result<Step, String>> {
    Some(match what {
        "ask" => match arg {
            "open" => Ok(Step::AssertAsk(true)),
            "closed" => Ok(Step::AssertAsk(false)),
            _ => Err("assert ask wants open|closed".into()),
        },
        "ask-count" => arg
            .parse()
            .map(Step::AssertAskCount)
            .map_err(|_| "assert ask-count wants a number".into()),
        "ask-text" if !arg.is_empty() => Ok(Step::AssertAskText(arg.to_string())),
        "ask-text" => Err("assert ask-text wants the text to find".into()),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    #[test]
    fn ask_verbs_parse_into_typed_steps() {
        let steps = parse(
            "assert ask open\nassert ask closed\nassert ask-count 2\nassert ask-text Rename session\nfocus ask",
        )
        .unwrap();
        assert!(matches!(
            steps.as_slice(),
            [
                Step::AssertAsk(true),
                Step::AssertAsk(false),
                Step::AssertAskCount(2),
                Step::AssertAskText(text),
                Step::FocusAsk,
            ] if text == "Rename session"
        ));
    }

    #[test]
    fn a_malformed_ask_verb_names_its_line() {
        for bad in [
            "assert ask maybe",
            "assert ask-count many",
            "assert ask-text",
            "focus tile",
        ] {
            let error = parse(&format!("settle 1\n{bad}")).unwrap_err();
            assert!(error.contains("line 2"), "{bad}: {error}");
        }
    }

    #[test]
    fn other_lines_are_not_ask_verbs() {
        assert!(parse_assert("omnibar", "open").is_none());
        assert!(parse_focus("pane").is_none());
    }
}
