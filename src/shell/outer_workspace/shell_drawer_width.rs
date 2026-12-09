// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Saving the Drawer width a divider drag, key or accessibility step chose
//! (D41), through the same owner the Settings pane writes.

use super::*;
use mere_surface_api::settings::{SettingValue, SettingsProvider};

impl Shell {
    /// Write `width` to the Drawer width setting and publish it, so the next
    /// frame lays the drawer out at it and the Settings row shows it. A width
    /// equal to the shipped one is stored as unset by the provider. Returns
    /// whether it was saved.
    pub(in super::super) fn save_drawer_width(&mut self, width: u32) -> bool {
        let Some(mut owner) = self.live_settings.owner() else {
            return false;
        };
        let reference = workbench::SettingsRef(crate::settings_provider::APPLICATION_REFERENCE.into());
        match owner.apply(
            &reference,
            crate::settings_provider::DRAWER_WIDTH_SETTING,
            SettingValue::Number(f64::from(width)),
        ) {
            Ok(()) => {
                self.live_settings
                    .publish_provider(&owner.provider_snapshot());
                self.poll_live_settings();
                true
            },
            Err(error) => {
                self.live_settings.report_status(Some(format!(
                    "Could not save the Drawer width: {error:?}"
                )));
                false
            },
        }
    }
}
