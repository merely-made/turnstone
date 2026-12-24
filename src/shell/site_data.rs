use super::*;
use crate::filter_lists::Command;
use crate::observe::AppEvent;
use crate::settings_pane::LiveSettingsHandle;
use crate::site_data::SiteData;

pub(super) fn open(app: &mut App, live: &LiveSettingsHandle, wake: &armillary::Wake) -> SiteData {
    let settings = live.snapshot();
    let limit = settings.page_cache_mb();
    let data = SiteData::open(&app.data_root, limit, settings.filter_lists(), wake.clone());
    app.follow_filter(data.filter());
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
        let Some(owner) = self.live_settings.owner() else {
            return;
        };
        if let Err(error) = owner.change_filter_lists(command) {
            let notice = format!("Could not change the filter lists: {error:?}");
            self.live_settings.report_status(Some(notice));
            return;
        }
        let settings = owner.provider_snapshot();
        self.live_settings.publish_provider(&settings);
        self.poll_live_settings();
        self.app.note(AppEvent::FilterLists("changed"));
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
