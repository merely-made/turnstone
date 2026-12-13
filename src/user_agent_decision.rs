// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! What a web permission or authentication request is, for the Ask that shows it.
//!
//! The shell owns the pending backend callbacks and profile policy service.
//! The Ask store ([`crate::ask::AskStore`]) holds each pending request; this
//! module holds only the request identity, public origin or protection-space
//! description, and the shape of a short-lived credential draft. Secret
//! text uses [`crate::action::SensitiveString`], whose debug representation is
//! always redacted, and is never projected through observation.

use inker::{PermissionDescriptor, UserAgentRequestId};
use uuid::Uuid;

use crate::action::SensitiveString;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UserAgentRequestKey {
    pub node: Uuid,
    pub id: UserAgentRequestId,
}

impl UserAgentRequestKey {
    pub const fn new(node: Uuid, id: UserAgentRequestId) -> Self {
        Self { node, id }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionChoice {
    AllowOnce,
    AlwaysAllow,
    Deny,
    /// Close the prompt without retaining either grant or denial. Used by the
    /// Escape key and timeout/navigation withdrawal paths, never as the named
    /// deny choice.
    Dismiss,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AuthenticationField {
    #[default]
    Username,
    Password,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingUserAgentDecision {
    Permission {
        request: UserAgentRequestKey,
        origin: String,
        descriptors: Vec<PermissionDescriptor>,
    },
    Authentication {
        request: UserAgentRequestKey,
        host: String,
        port: u16,
        realm: Option<String>,
        scheme: String,
        is_proxy: Option<bool>,
    },
}

impl PendingUserAgentDecision {
    pub const fn request(&self) -> UserAgentRequestKey {
        match self {
            Self::Permission { request, .. } | Self::Authentication { request, .. } => *request,
        }
    }

    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Permission { .. } => "permission",
            Self::Authentication { .. } => "authentication",
        }
    }

    pub fn prompt(&self) -> String {
        match self {
            Self::Permission {
                origin,
                descriptors,
                ..
            } => format!(
                "{origin} wants {}",
                descriptors
                    .iter()
                    .map(permission_label)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Authentication {
                host,
                port,
                realm,
                scheme,
                is_proxy,
                ..
            } => {
                let authority = if is_proxy.is_some() && matches!(*port, 80 | 443) {
                    host.clone()
                } else {
                    format!("{host}:{port}")
                };
                let realm = realm
                    .as_deref()
                    .filter(|realm| !realm.trim().is_empty())
                    .map(|realm| format!(" for {realm}"))
                    .unwrap_or_default();
                let proxy = match is_proxy {
                    Some(true) => "proxy ",
                    Some(false) => "",
                    None => "server or proxy ",
                };
                format!("Sign in to {proxy}{authority}{realm} with {scheme}")
            },
        }
    }
}

fn permission_label(descriptor: &PermissionDescriptor) -> String {
    match descriptor {
        PermissionDescriptor::Camera => "camera".into(),
        PermissionDescriptor::Microphone => "microphone".into(),
        PermissionDescriptor::Geolocation => "location".into(),
        PermissionDescriptor::Notifications => "notifications".into(),
        PermissionDescriptor::ClipboardRead => "clipboard reading".into(),
        PermissionDescriptor::Midi { sysex: false } => "MIDI".into(),
        PermissionDescriptor::Midi { sysex: true } => "MIDI system-exclusive access".into(),
        PermissionDescriptor::PointerLock => "pointer lock".into(),
        PermissionDescriptor::KeyboardLock => "keyboard lock".into(),
        PermissionDescriptor::IdleDetection => "idle detection".into(),
        PermissionDescriptor::LocalFonts => "local fonts".into(),
        PermissionDescriptor::StorageAccess => "storage access".into(),
        PermissionDescriptor::ProtectedMediaIdentifier => "protected-media identity".into(),
        PermissionDescriptor::DisplayCapture {
            audio: true,
            video: true,
        } => "screen and audio capture".into(),
        PermissionDescriptor::DisplayCapture {
            audio: true,
            video: false,
        } => "audio capture".into(),
        PermissionDescriptor::DisplayCapture {
            audio: false,
            video: true,
        } => "screen capture".into(),
        PermissionDescriptor::DisplayCapture {
            audio: false,
            video: false,
        } => "display capture".into(),
        PermissionDescriptor::Other(name) => name.clone(),
        _ => "an engine-defined permission".into(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthenticationDraft {
    pub field: AuthenticationField,
    pub username: SensitiveString,
    pub password: SensitiveString,
    pub remember_for_process: bool,
}

impl AuthenticationDraft {
    pub fn password_mask(&self) -> String {
        "\u{2022}".repeat(self.password.as_str().chars().count())
    }

    pub(crate) fn active_mut(&mut self) -> &mut SensitiveString {
        match self.field {
            AuthenticationField::Username => &mut self.username,
            AuthenticationField::Password => &mut self.password,
        }
    }
}
