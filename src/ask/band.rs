// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! What an anchor's Ask shows: the one projection the tile band, the window
//! band and the accessibility tree read, so they cannot disagree.

use super::{AskAnchor, AskKind, AskStore, DecisionAsk, DecisionControl};
use crate::user_agent_decision::{AuthenticationField, PermissionChoice, UserAgentRequestKey};

/// One sign-in field of a decision: its label, what it shows (the password as
/// bullets) and whether the keys are in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskField {
    pub field: AuthenticationField,
    pub label: &'static str,
    pub text: String,
    pub active: bool,
}

/// One button of a decision. `selected` marks where the keys are; `enabled` is
/// false while an answer is in flight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskButton {
    pub control: DecisionControl,
    pub label: String,
    pub selected: bool,
    pub enabled: bool,
}

/// The visible Ask of one anchor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskBand {
    pub anchor: AskAnchor,
    /// The kind's stable name, for selectors and observation.
    pub name: &'static str,
    /// Prompt rows, most important first.
    pub lines: Vec<String>,
    /// The typed line as it may be shown (bullets when the kind hides it),
    /// for a kind that takes one.
    pub line: Option<String>,
    /// The caret's byte offset into `line`.
    pub caret: usize,
    /// In-flight composition, shown at the caret.
    pub preedit: Option<String>,
    /// Why the last answer was not taken.
    pub error: Option<String>,
    /// `1 of N` when more Asks wait behind this one.
    pub count: Option<String>,
    /// Whether this Ask holds the keys.
    pub focused: bool,
    /// The engine request a web decision answers.
    pub request: Option<UserAgentRequestKey>,
    /// Sign-in fields, for a web sign-in.
    pub fields: Vec<AskField>,
    /// The choices of a web decision, in Tab order, fields excluded.
    pub buttons: Vec<AskButton>,
}

impl AskBand {
    /// The band's height in layout pixels, before the tile's chrome scale.
    pub fn height(&self) -> f32 {
        self.rows() as f32 * cambium::ShellMetrics::DOCUMENT_ROW_HEIGHT
    }

    /// Rows the band needs: the prompt rows, the line and the refusal.
    pub fn rows(&self) -> usize {
        self.lines.len()
            + usize::from(self.line.is_some())
            + self.fields.len()
            + usize::from(!self.buttons.is_empty())
            + usize::from(self.error.is_some())
    }

    /// The line split at the caret, for a view that paints the caret itself.
    pub fn line_at_caret(&self) -> Option<(&str, &str)> {
        let line = self.line.as_deref()?;
        let caret = self.caret.min(line.len());
        line.is_char_boundary(caret).then(|| line.split_at(caret))
    }

    /// One sentence for assistive technology: the prompt, then the count.
    pub fn spoken(&self) -> String {
        let mut spoken = self.lines.join(". ");
        if let Some(count) = &self.count {
            spoken.push_str(". ");
            spoken.push_str(count);
        }
        if let Some(error) = &self.error {
            spoken.push_str(". ");
            spoken.push_str(error);
        }
        spoken
    }
}

impl AskStore {
    /// The band `anchor` shows now, if an Ask waits there.
    pub fn band(&self, anchor: AskAnchor) -> Option<AskBand> {
        let ask = self.active(anchor)?;
        let masked = ask.kind.masked();
        let takes_line = ask.kind.takes_line();
        let (request, fields, buttons) = match &ask.kind {
            AskKind::Decision(decision) => decision_controls(decision),
            _ => (None, Vec::new(), Vec::new()),
        };
        Some(AskBand {
            anchor,
            name: ask.kind.name(),
            lines: ask.kind.prompt_lines(),
            line: takes_line.then(|| ask.line.presented(masked)),
            caret: ask.line.presented_cursor(masked),
            preedit: ask.line.presented_preedit(masked),
            error: ask.error.clone(),
            count: self.count_label(anchor),
            focused: self.focused_anchor() == Some(anchor),
            request,
            fields,
            buttons,
        })
    }

    /// Rows the band on `anchor` needs; zero when nothing waits there.
    pub fn band_rows(&self, anchor: AskAnchor) -> usize {
        self.band(anchor).map_or(0, |band| band.rows())
    }
}

fn decision_controls(
    ask: &DecisionAsk,
) -> (Option<UserAgentRequestKey>, Vec<AskField>, Vec<AskButton>) {
    let selected = ask.selected();
    let enabled = !ask.submitting;
    let may_remember = ask.may_remember_credentials();
    let mut fields = Vec::new();
    let mut buttons = Vec::new();
    for control in ask.controls() {
        let label = match control {
            DecisionControl::Choice(PermissionChoice::AllowOnce) => "Allow once",
            DecisionControl::Choice(PermissionChoice::AlwaysAllow) => "Always allow",
            DecisionControl::Choice(PermissionChoice::Deny) => "Deny",
            DecisionControl::Choice(PermissionChoice::Dismiss) => "Dismiss",
            DecisionControl::Remember if !may_remember => "Ask each time",
            DecisionControl::Remember if ask.authentication.remember_for_process => {
                "Remember until close: on"
            },
            DecisionControl::Remember => "Remember until close: off",
            DecisionControl::SignIn => "Sign in",
            DecisionControl::Cancel => "Cancel",
            DecisionControl::Field(field) => {
                let (label, text) = match field {
                    AuthenticationField::Username => {
                        ("Username", ask.authentication.username.as_str().to_string())
                    },
                    AuthenticationField::Password => {
                        ("Password", ask.authentication.password_mask())
                    },
                };
                fields.push(AskField {
                    field: *field,
                    label,
                    text,
                    active: selected == Some(*control),
                });
                continue;
            },
        };
        buttons.push(AskButton {
            control: *control,
            label: label.to_string(),
            selected: selected == Some(*control),
            enabled: enabled && (may_remember || *control != DecisionControl::Remember),
        });
    }
    (Some(ask.decision.request()), fields, buttons)
}
