// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Value-facing settings publication shared with the shell.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use pandect::ApplicationSettings;

use crate::engine_pack::{PackEdit, PackSettings};
use crate::settings_provider::{ApplicationSettingsProvider, SharedApplicationSettingsOwner};

use super::ChromeSettings;

/// A cloneable live projection owned by the shell. The provider publishes only
/// after it has persisted a successful write, so consumers cannot observe a
/// value that failed to reach the application owner.
#[derive(Clone)]
pub struct LiveSettingsHandle(Rc<RefCell<LiveSettingsState>>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OwnerAttachError {
    DifferentDataRoot {
        existing: PathBuf,
        requested: PathBuf,
    },
}

struct LiveSettingsState {
    snapshot: ChromeSettings,
    catalog_applied: bool,
    actions: std::collections::VecDeque<crate::action::Action>,
    /// The chrome placement last read from the provider's data root. A
    /// placement row that changes it queues the shell's own layout action.
    chrome_layout: Option<crate::chrome_layout::ChromeLayout>,
    notice: Option<String>,
    pack_settings: PackSettings,
    pack_edits: Vec<PackEdit>,
    command_packs: crate::command_packs::PackListing,
    mod_projects: crate::mod_projects::ProjectListing,
    /// The refusals and failed reloads of the command packs and of the mod
    /// projects, as read-only lines beside their rows (D36).
    pack_status: Vec<String>,
    mod_status: Vec<String>,
    owner: Option<SharedApplicationSettingsOwner>,
}

impl LiveSettingsHandle {
    pub fn new(settings: &ApplicationSettings) -> Self {
        Self(Rc::new(RefCell::new(LiveSettingsState {
            snapshot: ChromeSettings::from(settings),
            catalog_applied: false,
            actions: Default::default(),
            chrome_layout: None,
            notice: None,
            pack_settings: PackSettings::default(),
            pack_edits: Vec::new(),
            command_packs: Default::default(),
            mod_projects: Default::default(),
            pack_status: Vec::new(),
            mod_status: Vec::new(),
            owner: None,
        })))
    }

    /// Build a shell-facing handle around the actual provider owner.
    pub(crate) fn from_provider(provider: ApplicationSettingsProvider) -> Self {
        let handle = Self::new(provider.settings());
        let owner = SharedApplicationSettingsOwner::new(provider);
        handle.0.borrow_mut().owner = Some(owner.clone());
        let snapshot = owner.provider_snapshot();
        handle.publish_provider(&snapshot);
        handle
    }

    /// Attach once to the provider-backed owner. Reuse it for another pane
    /// only when both panes address the same data root.
    pub(crate) fn owner_for(
        &self,
        provider: &ApplicationSettingsProvider,
    ) -> Result<SharedApplicationSettingsOwner, OwnerAttachError> {
        let requested = provider.data_root().to_path_buf();
        let mut state = self.0.borrow_mut();
        match &state.owner {
            Some(owner) if owner.data_root() == requested => Ok(owner.clone()),
            Some(owner) => Err(OwnerAttachError::DifferentDataRoot {
                existing: owner.data_root(),
                requested,
            }),
            None => {
                let owner = SharedApplicationSettingsOwner::new(provider.clone());
                state.owner = Some(owner.clone());
                Ok(owner)
            },
        }
    }

    pub(crate) fn owner(&self) -> Option<SharedApplicationSettingsOwner> {
        self.0.borrow().owner.clone()
    }

    #[cfg(test)]
    pub(crate) fn replace_owner_for_test(
        &self,
        provider: ApplicationSettingsProvider,
    ) -> SharedApplicationSettingsOwner {
        let owner = SharedApplicationSettingsOwner::new(provider);
        self.0.borrow_mut().owner = Some(owner.clone());
        let snapshot = owner.provider_snapshot();
        self.publish_provider(&snapshot);
        owner
    }

    pub fn snapshot(&self) -> ChromeSettings {
        self.0.borrow().snapshot.clone()
    }

    pub(crate) fn report_status(&self, status: Option<String>) {
        self.0.borrow_mut().notice = status;
    }

    pub(super) fn notice(&self) -> Option<String> {
        self.0.borrow().notice.clone()
    }

    pub(crate) fn request_action(&self, action: crate::action::Action) {
        self.0.borrow_mut().actions.push_back(action);
    }

    pub(crate) fn take_actions(&self) -> Vec<crate::action::Action> {
        self.0.borrow_mut().actions.drain(..).collect()
    }

    pub(crate) fn publish_pack_settings(&self, next: PackSettings) -> bool {
        let mut state = self.0.borrow_mut();
        if state.pack_settings == next {
            return false;
        }
        state.pack_settings = next;
        true
    }

    pub(crate) fn publish_command_packs(&self, next: crate::command_packs::PackListing) -> bool {
        let mut state = self.0.borrow_mut();
        if state.command_packs == next {
            return false;
        }
        state.command_packs = next;
        true
    }

    pub(crate) fn publish_mod_projects(&self, next: crate::mod_projects::ProjectListing) -> bool {
        let mut state = self.0.borrow_mut();
        if state.mod_projects == next {
            return false;
        }
        state.mod_projects = next;
        true
    }

    /// Publish the status lines the Command packs and Mod projects sections
    /// show. True when either list changed.
    pub(crate) fn publish_pack_status(&self, packs: Vec<String>, mods: Vec<String>) -> bool {
        let mut state = self.0.borrow_mut();
        if state.pack_status == packs && state.mod_status == mods {
            return false;
        }
        state.pack_status = packs;
        state.mod_status = mods;
        true
    }

    pub(crate) fn pack_status(&self) -> Vec<String> {
        self.0.borrow().pack_status.clone()
    }

    pub(crate) fn mod_status(&self) -> Vec<String> {
        self.0.borrow().mod_status.clone()
    }

    pub(crate) fn mod_projects(&self) -> crate::mod_projects::ProjectListing {
        self.0.borrow().mod_projects.clone()
    }

    pub(crate) fn command_packs(&self) -> crate::command_packs::PackListing {
        self.0.borrow().command_packs.clone()
    }

    pub(crate) fn pack_settings(&self) -> PackSettings {
        self.0.borrow().pack_settings.clone()
    }

    pub(super) fn request_pack_edit(&self, edit: PackEdit) {
        self.0.borrow_mut().pack_edits.push(edit);
    }

    pub(crate) fn take_pack_edits(&self) -> Vec<PackEdit> {
        std::mem::take(&mut self.0.borrow_mut().pack_edits)
    }

    pub(crate) fn publish_provider(&self, provider: &ApplicationSettingsProvider) {
        let mut state = self.0.borrow_mut();
        let mut next = ChromeSettings::from_provider(provider);
        // Library refresh and unrelated setting writes must keep the applied
        // definition, even when an editor saved new bytes under the same id.
        if state.catalog_applied {
            next.theme_id = state.snapshot.theme_id.clone();
            next.theme_mode = state.snapshot.theme_mode.clone();
            next.presentation = state.snapshot.presentation.clone();
            next.light_presentation = state.snapshot.light_presentation.clone();
            next.typography = state.snapshot.typography.clone();
            next.interface_font_properties = state.snapshot.interface_font_properties.clone();
        }
        state.snapshot = next;
        state.catalog_applied = true;
        // The first reading only records. The shell loaded the same file at
        // launch, and the snapshot above must not carry placement: the shell
        // reapplies that snapshot, which would undo the Rail's own toggle.
        if let Some(layout) = provider.chrome_layout() {
            if state.chrome_layout.is_some_and(|known| known != layout) {
                state
                    .actions
                    .push_back(crate::action::Action::SetChromeLayout(layout));
            }
            state.chrome_layout = Some(layout);
        }
    }

    pub(crate) fn apply_provider(&self, provider: &ApplicationSettingsProvider) {
        let mut state = self.0.borrow_mut();
        state.snapshot = ChromeSettings::from_provider(provider);
        state.catalog_applied = true;
    }
}
