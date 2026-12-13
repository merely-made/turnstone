// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// All three methods share the key queue: a late preedit cannot overtake a
/// commit, and text is never interpolated into an executable script.
pub(super) enum InputCommand {
    Key(String),
    Composition(String),
    Insert(String),
}

impl InputCommand {
    pub(super) fn method(&self) -> &'static str {
        match self {
            Self::Key(_) => "Input.dispatchKeyEvent",
            Self::Composition(_) => "Input.imeSetComposition",
            Self::Insert(_) => "Input.insertText",
        }
    }

    pub(super) fn params(&self) -> &str {
        match self {
            Self::Key(s) | Self::Composition(s) | Self::Insert(s) => s,
        }
    }

    pub(super) fn ime(event: inker::SurfaceImeEvent) -> Result<Self, SurfaceError> {
        use inker::SurfaceImeEvent as Ime;
        let (text, start, end) = match event {
            Ime::Preedit { text, selection } => {
                let (start, end) = Ime::preedit_utf16(&text, selection)?;
                (text, start, end)
            },
            Ime::Cancel => (String::new(), 0, 0),
            Ime::Commit(text) => {
                return Ok(Self::Insert(
                    serde_json::json!({ "text": text }).to_string(),
                ));
            },
            Ime::Finish { .. } => {
                return Err(SurfaceError::Unsupported(
                    "WebView2 requires the committed text".into(),
                ));
            },
        };
        Ok(Self::Composition(
            serde_json::json!({
                "text": text, "selectionStart": start, "selectionEnd": end,
            })
            .to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inker::SurfaceImeEvent as Ime;

    #[test]
    fn scry_orders_composition_and_commit_between_keys_in_utf16() {
        let mut queue = KeyboardDispatchQueue::default();
        let text = "a🎵中";
        queue.enqueue(vec!["down".into()]).unwrap();
        queue.pending.push_back(
            InputCommand::ime(Ime::Preedit {
                text: text.into(),
                selection: Some((1, 2)),
            })
            .unwrap(),
        );
        queue
            .pending
            .push_back(InputCommand::ime(Ime::Commit(text.into())).unwrap());
        let now = Instant::now();
        assert_eq!(
            queue.next(now).unwrap().unwrap().method(),
            "Input.dispatchKeyEvent"
        );
        assert!(queue.next(now).unwrap().is_none());
        queue.complete(Ok(()));
        let preedit = queue.next(now).unwrap().unwrap();
        assert_eq!(preedit.method(), "Input.imeSetComposition");
        let json: serde_json::Value = serde_json::from_str(preedit.params()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"text": text, "selectionStart": 1, "selectionEnd": 3})
        );
        queue.complete(Ok(()));
        let insert = queue.next(now).unwrap().unwrap();
        assert_eq!(insert.method(), "Input.insertText");
        let json: serde_json::Value = serde_json::from_str(insert.params()).unwrap();
        assert_eq!(json, serde_json::json!({"text":text}));
        assert!(
            InputCommand::ime(Ime::Preedit {
                text: text.into(),
                selection: Some((0, 4))
            })
            .is_err()
        );
        let cancel = InputCommand::ime(Ime::Cancel).unwrap();
        let json: serde_json::Value = serde_json::from_str(cancel.params()).unwrap();
        assert_eq!(json["text"], "");
    }
}
