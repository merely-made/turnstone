// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The words an Ask shows above its line. These are the address line's old
//! prompt rows, unchanged, so scenarios and screen readers meet the same text
//! in its new place.

use super::AskKind;
use crate::ui::{
    MicronFormPrompt, MicronFormStage, SmolwebSubmissionPrompt, SmolwebSubmissionStage,
};

impl AskKind {
    /// The Ask's prompt, one string per row, most important first.
    pub fn prompt_lines(&self) -> Vec<String> {
        match self {
            Self::SmolwebInput(input) => vec![if input.sensitive {
                format!(
                    "Sensitive input \u{00b7} {} \u{00b7} Enter to submit",
                    input.prompt
                )
            } else {
                format!("{} \u{00b7} Enter to submit", input.prompt)
            }],
            Self::SmolwebSubmission(submission) => vec![submission_line(submission)],
            Self::MicronForm(prompt) => {
                let mut lines = vec![micron_line(prompt)];
                lines.extend(prompt.error.clone());
                lines
            },
            Self::SmolwebSubmissionResult(result) => vec![format!(
                "{} \u{00b7} {} \u{00b7} Enter to close",
                result.target, result.message
            )],
            Self::GeminiIdentity(input) => {
                let origin = crate::gemini_identity::capsule_origin(&input.identity_url)
                    .unwrap_or_else(|_| "this Gemini capsule".to_string());
                vec![format!(
                    "Create a client identity for {origin} \u{00b7} {} \u{00b7} Enter to create",
                    input.prompt
                )]
            },
            Self::GeminiTrust(input) => vec![
                format!("Certificate changed for {}", input.target),
                format!("Pinned: {}", input.pinned),
                format!("Presented: {}", input.seen),
                "Type trust and press Enter to replace the pin".to_string(),
            ],
            Self::Decision(ask) => vec![ask.decision.prompt()],
            Self::RenameSession(_) => vec!["Enter to rename this session".to_string()],
            Self::Place(prompt) => vec![prompt.hint().to_string()],
        }
    }
}

fn submission_line(submission: &SmolwebSubmissionPrompt) -> String {
    match submission.stage {
        SmolwebSubmissionStage::Body => match &submission.file_name {
            Some(name) => {
                format!("Body from {name} \u{00b7} Enter to continue or drop another file")
            },
            None => {
                "Type the submission body, or drop a file \u{00b7} Enter to continue".to_string()
            },
        },
        SmolwebSubmissionStage::Mime => {
            "MIME type \u{00b7} edit the suggested value \u{00b7} Enter to continue".to_string()
        },
        SmolwebSubmissionStage::Token => {
            "Optional Titan token \u{00b7} input is hidden \u{00b7} Enter to continue".to_string()
        },
        SmolwebSubmissionStage::Confirm => format!(
            "Send {} bytes to {} \u{00b7} type send and press Enter",
            submission.body.len(),
            submission.target
        ),
    }
}

fn micron_line(prompt: &MicronFormPrompt) -> String {
    match prompt.stage {
        MicronFormStage::Action => {
            let labels = prompt
                .form
                .actions()
                .iter()
                .enumerate()
                .map(|(index, action)| format!("{}: {}", index + 1, action.label))
                .collect::<Vec<_>>()
                .join(" \u{00b7} ");
            format!("Choose submit action ({labels})")
        },
        MicronFormStage::Field(index) => match prompt.form.fields().get(index) {
            Some(field) if field.masked() => {
                format!(
                    "{} \u{00b7} input is hidden \u{00b7} Enter to continue",
                    field.name()
                )
            },
            Some(field) => match &field.kind {
                nematic::micron::syntax::FieldKind::Checkbox { .. } => format!(
                    "{} = {} \u{00b7} use on or off \u{00b7} Enter to continue",
                    field.name(),
                    field.value()
                ),
                nematic::micron::syntax::FieldKind::Radio { .. } => format!(
                    "{} = {} \u{00b7} use on to select (clears its peer) or off \u{00b7} Enter to continue",
                    field.name(),
                    field.value()
                ),
                nematic::micron::syntax::FieldKind::Text {
                    rows: Some(rows), ..
                } if *rows > 1 => format!(
                    "{} \u{00b7} paste multiline text if needed \u{00b7} Enter to continue",
                    field.name()
                ),
                _ => format!("{} \u{00b7} Enter to continue", field.name()),
            },
            None => "Micron form is invalid".to_string(),
        },
        MicronFormStage::Confirm => {
            let label = prompt
                .form
                .actions()
                .get(prompt.action)
                .map(|action| action.label.as_str())
                .unwrap_or("submit");
            let target = prompt
                .resolved_target
                .as_deref()
                .unwrap_or("invalid target");
            format!("{label} \u{00b7} {target} \u{00b7} type send and press Enter")
        },
    }
}
