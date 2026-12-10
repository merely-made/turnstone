// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

pub(super) fn shared_scenario_from_env() -> Option<taproot::Scenario> {
    let path = std::path::PathBuf::from(std::env::var_os("TURNSTONE_SCENARIO")?);
    let text = scenario_text(&path, std::fs::read_to_string(&path));
    Some(taproot::Scenario::parse(&text).unwrap_or_else(|err| {
        taproot::Scenario::parse(&failing_text(&format!("parse error: {err}")))
            .expect("fallback scenario parses")
    }))
}

/// Scenario text that logs `why` and fails a step (an assert on a field no
/// snapshot has), so the run reports RESULT fail with the reason rather than
/// timing out or passing with nothing run.
fn failing_text(why: &str) -> String {
    let why = why.replace(['\r', '\n'], " ");
    format!("log {why}\nassert snap __never__ == 1")
}

/// The text to run for the scenario file at `path`: its expanded body, or a
/// failing scenario naming the file when it is unreadable, has no steps, or
/// does not expand.
fn scenario_text(path: &std::path::Path, body: std::io::Result<String>) -> String {
    let body = match body {
        Ok(body) => body,
        Err(err) => {
            return failing_text(&format!(
                "scenario file {} cannot be read: {err}",
                path.display()
            ));
        },
    };
    if !body
        .lines()
        .map(str::trim)
        .any(|line| !line.is_empty() && !line.starts_with('#'))
    {
        return failing_text(&format!("scenario file {} has no steps", path.display()));
    }
    body.lines()
        .enumerate()
        .map(|(index, line)| crate::scenario::expand_env(line, index + 1))
        .collect::<Result<Vec<_>, _>>()
        .map(|lines| lines.join("\n"))
        .unwrap_or_else(|err| failing_text(&format!("parse error: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_scenario_file_fails_and_names_the_file() {
        let path = std::path::Path::new("C:/nowhere/missing.scn");
        let err = std::fs::read_to_string(path);
        assert!(err.is_err());
        let text = scenario_text(path, err);
        assert!(text.contains("missing.scn"), "{text}");
        assert!(text.contains("__never__"), "{text}");
        taproot::Scenario::parse(&text).unwrap();
    }

    #[test]
    fn an_empty_or_comment_only_scenario_fails() {
        let path = std::path::Path::new("empty.scn");
        for body in ["", "\n  \n", "# only a note\n\n"] {
            let text = scenario_text(path, Ok(body.to_string()));
            assert!(text.contains("empty.scn has no steps"), "{body:?}: {text}");
            assert!(text.contains("__never__"), "{body:?}: {text}");
            taproot::Scenario::parse(&text).unwrap();
        }
    }

    #[test]
    fn a_scenario_with_a_step_is_kept() {
        let path = std::path::Path::new("ok.scn");
        let text = scenario_text(path, Ok("# note\nsettle 2\n".into()));
        assert!(!text.contains("__never__"), "{text}");
        assert!(text.contains("settle 2"));
    }
}
