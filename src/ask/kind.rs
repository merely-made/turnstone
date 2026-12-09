// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use uuid::Uuid;

use super::{AskAnchor, DecisionAsk};
use crate::content::NodeContent;
use crate::panes::SessionId;
use crate::ui::{
    GeminiIdentityPrompt, GeminiTrustPrompt, MicronFormPrompt, MicronFormStage, PlacePrompt,
    SmolwebInputPrompt, SmolwebSubmissionPrompt, SmolwebSubmissionResult, SmolwebSubmissionStage,
};
use crate::user_agent_decision::UserAgentRequestKey;

/// What an Ask is asking. Each variant carries the prompt state the address
/// line used to hold as an `OmnibarMode`.
#[derive(Clone, Debug, PartialEq)]
pub enum AskKind {
    /// A Gemini or Spartan page asked for a line of input.
    SmolwebInput(SmolwebInputPrompt),
    /// A Titan or Spartan upload being composed.
    SmolwebSubmission(SmolwebSubmissionPrompt),
    /// A Micron form being filled in.
    MicronForm(MicronFormPrompt),
    /// What a submission came back with; Enter closes it.
    SmolwebSubmissionResult(SmolwebSubmissionResult),
    /// A Gemini capsule asked for a client certificate.
    GeminiIdentity(GeminiIdentityPrompt),
    /// A Gemini server presented a certificate other than the pinned one.
    GeminiTrust(GeminiTrustPrompt),
    /// A web permission or HTTP sign-in request.
    Decision(DecisionAsk),
    /// A new name for a session (D36).
    RenameSession(SessionId),
    /// One place question (D36).
    Place(PlacePrompt),
}

/// What rejecting an Ask asks of the app. The store only removes the Ask;
/// the app carries this out.
#[derive(Clone, Debug, PartialEq)]
pub enum AskRejection {
    /// Fail the member's content with `reason` and close it, when it is still
    /// in the `awaiting` state this Ask was opened for.
    FailContent {
        node: Uuid,
        awaiting: NodeContent,
        reason: &'static str,
    },
    /// Cancel the submission in flight, if one is.
    CancelSubmission,
    /// Dismiss a permission request without granting or denying it.
    DismissPermission(UserAgentRequestKey),
    /// Cancel a sign-in request without supplying credentials.
    CancelAuthentication(UserAgentRequestKey),
    /// Nothing is waiting on the answer.
    Nothing,
}

impl AskKind {
    /// The member whose page asked, when a page did.
    pub fn member(&self) -> Option<Uuid> {
        match self {
            Self::SmolwebInput(prompt) => Some(prompt.node),
            Self::SmolwebSubmission(prompt) => prompt.source,
            Self::MicronForm(prompt) => Some(prompt.source),
            Self::GeminiIdentity(prompt) => Some(prompt.node),
            Self::GeminiTrust(prompt) => Some(prompt.node),
            Self::Decision(ask) => Some(ask.decision.request().node),
            Self::SmolwebSubmissionResult(_) | Self::RenameSession(_) | Self::Place(_) => None,
        }
    }

    /// Where this Ask goes when nothing else is known: its member's tile, or
    /// `window` when no page asked. A submission result names no member, so
    /// its opener passes the submitting tile through
    /// [`AskAnchor::for_member`] instead.
    pub fn anchor(&self, window: usize) -> AskAnchor {
        self.member()
            .map_or(AskAnchor::Window(window), AskAnchor::Tile)
    }

    /// The engine request this answers, for the two web decision kinds.
    pub fn request(&self) -> Option<UserAgentRequestKey> {
        match self {
            Self::Decision(ask) => Some(ask.decision.request()),
            _ => None,
        }
    }

    pub fn decision(&self) -> Option<&DecisionAsk> {
        match self {
            Self::Decision(ask) => Some(ask),
            _ => None,
        }
    }

    pub fn decision_mut(&mut self) -> Option<&mut DecisionAsk> {
        match self {
            Self::Decision(ask) => Some(ask),
            _ => None,
        }
    }

    /// A short stable name for accessibility and observation.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::SmolwebInput(_) => "input",
            Self::SmolwebSubmission(_) => "submission",
            Self::MicronForm(_) => "form",
            Self::SmolwebSubmissionResult(_) => "submission result",
            Self::GeminiIdentity(_) => "identity",
            Self::GeminiTrust(_) => "trust",
            Self::Decision(ask) => ask.decision.kind(),
            Self::RenameSession(_) => "rename session",
            Self::Place(_) => "place",
        }
    }

    /// Whether the typed line is hidden as it is typed.
    pub fn masked(&self) -> bool {
        match self {
            Self::SmolwebInput(SmolwebInputPrompt {
                sensitive: true, ..
            })
            | Self::SmolwebSubmission(SmolwebSubmissionPrompt {
                stage: SmolwebSubmissionStage::Token,
                ..
            }) => true,
            Self::MicronForm(MicronFormPrompt {
                stage: MicronFormStage::Field(index),
                form,
                ..
            }) => form
                .fields()
                .get(*index)
                .is_some_and(|field| field.masked()),
            _ => false,
        }
    }

    /// Whether this Ask captures a typed line at all. A submission result and
    /// a web decision are answered by Enter or by their own controls.
    pub const fn takes_line(&self) -> bool {
        !matches!(
            self,
            Self::SmolwebSubmissionResult(_) | Self::Decision(_) | Self::GeminiIdentity(_)
        )
    }

    /// What the app must undo when this Ask is rejected (Escape with the Ask
    /// focused, or its tile closing; D35).
    pub fn rejection(&self) -> AskRejection {
        match self {
            Self::SmolwebInput(prompt) => AskRejection::FailContent {
                node: prompt.node,
                awaiting: NodeContent::AwaitingInput,
                reason: "input cancelled",
            },
            Self::GeminiIdentity(prompt) => AskRejection::FailContent {
                node: prompt.node,
                awaiting: NodeContent::AwaitingIdentity,
                reason: "identity creation cancelled",
            },
            Self::GeminiTrust(prompt) => AskRejection::FailContent {
                node: prompt.node,
                awaiting: NodeContent::AwaitingTrust,
                reason: "certificate change rejected",
            },
            Self::SmolwebSubmissionResult(_) => AskRejection::CancelSubmission,
            Self::Decision(ask) if ask.is_authentication() => {
                AskRejection::CancelAuthentication(ask.decision.request())
            },
            Self::Decision(ask) => AskRejection::DismissPermission(ask.decision.request()),
            Self::SmolwebSubmission(_)
            | Self::MicronForm(_)
            | Self::RenameSession(_)
            | Self::Place(_) => AskRejection::Nothing,
        }
    }
}
