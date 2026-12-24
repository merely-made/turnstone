use super::*;

impl Shell {
    pub(super) fn clear_site_data(&mut self) {
        self.site_data.clear();
        self.cookie_custody.flush();
        self.app.note(crate::observe::AppEvent::SiteDataCleared);
        self.publish_pack_listings();
    }
}
