// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Default for ShellChromeConfig {
    fn default() -> Self {
        Self {
            layout: Default::default(),
            omnibar: OmnibarConfig::default(),
            browser_chords: BrowserChords::default(),
            drawer: crate::panes::DrawerSettings::default(),
            map_label_limit: cartography::canvas::Canvas::DEFAULT_LABEL_BUDGET,
            map_label_all_when_few: true,
            overview_on_stage: false,
            shellbar: ShellbarConfig::default(),
            appearance: AppearanceConfig::default(),
            titlebar_insets: BTreeMap::new(),
            layout_scales: BTreeMap::new(),
            transcript_placement: ChromePlacement::Hidden,
            transcript_retention: TranscriptRetention::default(),
        }
    }
}
