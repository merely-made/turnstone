use super::SavedProduct;
use graphshell::local_profile::LocalProfile;
use turnstone::application::Application;
use turnstone::panes::{PaneMinimums, minimums::Change};

fn key(project: &Application, profile: &LocalProfile) -> String {
    format!(
        "turnstone.pane-minimums/v1:{}:{}",
        profile.scope(),
        project.workspace_key()
    )
}

fn storage() -> Result<web_sys::Storage, String> {
    crate::window()?
        .local_storage()
        .map_err(|_| "The browser blocked local storage")?
        .ok_or_else(|| "Local storage is unavailable".into())
}

pub(super) fn load(project: &mut Application, profile: &LocalProfile) {
    let key = key(project, profile);
    let record = storage().and_then(|storage| {
        storage
            .get_item(&key)
            .map_err(|_| "The browser blocked reading local preferences".to_string())
    });
    project.load_pane_minimums(record);
}

impl SavedProduct {
    pub(in crate::web_tree) fn save_minimum(&mut self, change: Change) -> Option<PaneMinimums> {
        let profile = self.local_profile.as_ref()?;
        let project = self.project.as_mut()?;
        let key = key(project, profile);
        let result = project.set_pane_minimum(change, |text| {
            if self.following.is_some() {
                return Err("This view is read-only".into());
            }
            storage()?
                .set_item(&key, text)
                .map_err(|_| "The browser could not save local preferences".to_string())
        });
        result.ok().map(|_| project.pane_minimums().clone())
    }
}
