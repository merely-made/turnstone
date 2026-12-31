use surface_api::settings::SettingsError;

use super::*;
use crate::filter_lists::Command;
use crate::observe::AppEvent;
use crate::settings_pane::LiveSettingsHandle;
use crate::settings_provider::SharedApplicationSettingsOwner;
use crate::site_data::SiteData;

pub(super) fn open(app: &mut App, live: &LiveSettingsHandle, wake: &armillary::Wake) -> SiteData {
    let settings = live.snapshot();
    let data = SiteData::open(
        &app.data_root,
        settings.page_cache_mb(),
        settings.filter_lists(),
        settings.network(),
        wake.clone(),
    );
    app.follow_filter(data.filter());
    app.follow_network(data.network().clone());
    data
}

impl Shell {
    pub(super) fn clear_site_data(&mut self) {
        self.site_data.clear();
        self.cookie_custody.flush();
        self.app.note(AppEvent::SiteDataCleared);
        self.publish_pack_listings();
    }

    pub(super) fn change_filter_lists(&mut self, command: &Command) {
        if *command == Command::CheckNow {
            self.site_data.check_lists();
            self.app.note(AppEvent::FilterLists("checked"));
            return;
        }
        let change = |owner: &SharedApplicationSettingsOwner| owner.change_filter_lists(command);
        if self.change_settings("filter lists", change) {
            self.app.note(AppEvent::FilterLists("changed"));
        }
    }

    pub(super) fn change_network(&mut self, command: &crate::network::Command) {
        let change = |owner: &SharedApplicationSettingsOwner| owner.change_network(command);
        if self.change_settings("network settings", change) {
            self.app.note(AppEvent::Network("changed"));
        }
    }

    fn change_settings(
        &mut self,
        what: &str,
        change: impl FnOnce(&SharedApplicationSettingsOwner) -> Result<(), SettingsError>,
    ) -> bool {
        let Some(owner) = self.live_settings.owner() else {
            return false;
        };
        if let Err(error) = change(&owner) {
            let notice = format!("Could not change the {what}: {error:?}");
            self.live_settings.report_status(Some(notice));
            return false;
        }
        let settings = owner.provider_snapshot();
        self.live_settings.publish_provider(&settings);
        self.poll_live_settings();
        true
    }

    pub(super) fn follow_settings(&mut self, settings: &crate::settings_pane::ChromeSettings) {
        self.site_data.set_limit_mb(settings.page_cache_mb());
        self.site_data.follow_lists(settings.filter_lists());
        if self.site_data.follow_network(settings.network()) {
            self.start_peer_services();
            let effects = self.app.network_changed();
            self.run_effects(effects);
        }
        if self.app.history_page.open {
            let cfg = self.app.effective_history_config();
            if !cfg.address_bar && self.app.omnibar.open && self.app.omnibar.new_tile {
                self.app.omnibar = crate::ui::OmnibarState::default();
            }
            let mut fx = Vec::new();
            self.app.request_history_refresh(true, &mut fx);
            self.run_effects(fx);
        }
    }

    pub(super) fn follow_filter_lists(&mut self) {
        if let Some(listing) = self.site_data.list_news() {
            self.live_settings.publish_filter_lists(listing);
            let effects = self.app.refuse_listed_pages();
            self.run_effects(effects);
            self.request_redraw();
        }
    }
}
