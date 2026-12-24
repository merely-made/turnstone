use super::*;

impl Shell {
    pub(super) fn publish_pack_listings(&mut self) {
        let packs = self.app.packs.as_ref().map(|packs| packs.listing());
        let mods = self.app.mods.as_ref().map(|mods| mods.listing());
        let host = self.app.mods.clone();
        let kinds_changed = match (&host, &mods) {
            (Some(host), Some(listing)) => self.sync_viewer_kinds(host, listing),
            _ => false,
        };
        let packs_changed = packs.is_some_and(|l| self.live_settings.publish_command_packs(l));
        let mods_changed = mods.is_some_and(|l| self.live_settings.publish_mod_projects(l));
        let let_in_changed =
            self.live_settings.publish_let_in(crate::let_in::listing(&self.app));
        let held_changed = self.live_settings.publish_site_data(self.site_data.held());
        let sites_changed = self.publish_sites();
        let pages_changed = held_changed || sites_changed;
        if packs_changed || let_in_changed || mods_changed || kinds_changed || pages_changed {
            self.request_redraw();
        }
    }

    fn sync_viewer_kinds(
        &mut self,
        host: &std::sync::Arc<crate::mod_projects::ModProjectHost>,
        listing: &crate::mod_projects::ProjectListing,
    ) -> bool {
        let viewers: Vec<(String, String)> = listing
            .rows
            .iter()
            .filter(|row| row.kind == "viewer")
            .map(|row| (row.id.clone(), row.title.clone()))
            .collect();
        let synced = crate::mod_viewer::sync_kinds(
            &mut self.surface_providers,
            &viewers,
            host,
            &self.mod_viewer,
        );
        for kind in synced.removed.iter().chain(&synced.added) {
            for pane in self.app.panes_of_kind(kind) {
                self.renderers.evict(pane);
            }
            self.renderers.contributed.drop_kind(kind);
        }
        synced.changed
    }
}
