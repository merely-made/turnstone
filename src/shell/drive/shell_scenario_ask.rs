// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::ask::{AskAction, AskBand};

/// The Ask a scenario reads: the one holding the keys, else the first shown.
fn read_band(asks: &crate::ask::AskStore) -> Option<AskBand> {
    asks.focused_anchor()
        .or_else(|| asks.anchors().next())
        .and_then(|anchor| asks.band(anchor))
}

/// Everything the Ask shows as words: prompt rows, the line as shown (bullets
/// when the kind hides it, so a secret never reaches a log), buttons and the
/// refusal.
fn band_text(band: &AskBand) -> String {
    let mut parts = band.lines.clone();
    parts.extend(band.line.clone());
    parts.extend(band.fields.iter().map(|f| format!("{}: {}", f.label, f.text)));
    parts.extend(band.buttons.iter().map(|b| b.label.clone()));
    parts.extend(band.error.clone());
    parts.join("\n")
}

impl Shell {
    pub(super) fn scenario_ask(&mut self, step: &crate::scenario::Step) -> Result<(), String> {
        use crate::scenario::Step;
        match step {
            Step::AssertAsk(open) => {
                let waiting = !self.app.asks.is_empty();
                if waiting != *open {
                    let state = if *open { "open" } else { "closed" };
                    return Err(format!(
                        "assert ask {state}: {} Ask(s) wait",
                        self.app.asks.len()
                    ));
                }
            },
            Step::AssertAskCount(want) => {
                let got = self.app.asks.len();
                if got != *want {
                    return Err(format!("assert ask-count {want}: {got} Ask(s) wait"));
                }
            },
            Step::AssertAskText(want) => {
                let band =
                    read_band(&self.app.asks).ok_or("assert ask-text: no Ask is waiting")?;
                let text = band_text(&band);
                if !text.contains(want.as_str()) {
                    return Err(format!(
                        "assert ask-text '{want}': the Ask says '{}'",
                        text.replace('\n', " | ")
                    ));
                }
            },
            Step::FocusAsk => {
                let anchor = self
                    .app
                    .asks
                    .anchors()
                    .next()
                    .ok_or("focus ask: no Ask is waiting")?;
                self.act(Action::Ask(AskAction::Focus(anchor)));
            },
            _ => unreachable!("dispatch group disagrees with exhaustive routing"),
        }
        Ok(())
    }

    /// Typed text for the Ask that holds the keys: `Ok(true)` when it took
    /// it, `Ok(false)` when no Ask has the keys, an error when the Ask takes
    /// no text. A web decision's sign-in draft takes it as before.
    pub(super) fn scenario_ask_text(&mut self, verb: &str, text: &str) -> Result<bool, String> {
        let Some(ask) = self.app.asks.focused() else {
            return Ok(false);
        };
        if !ask.accepts_text() {
            return Err(format!("{verb}: the focused Ask takes no text"));
        }
        let action = if ask.kind.decision().is_some() {
            Action::InsertAuthentication(text.to_string())
        } else {
            Action::Ask(AskAction::Insert(text.to_string()))
        };
        self.act(action);
        Ok(true)
    }
}
