use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use pandect::ApplicationSettings;

use crate::engine_pack::{PackEdit, PackSettings};
use crate::settings_provider::{ApplicationSettingsProvider, SharedApplicationSettingsOwner};

use super::ChromeSettings;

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
    personal: crate::controls::personal::Personal,
    snapshot: ChromeSettings,
    catalog_applied: bool,
    actions: std::collections::VecDeque<crate::action::Action>,
    notice: Option<String>,
    pack_settings: PackSettings,
    pack_edits: Vec<PackEdit>,
    command_packs: crate::command_packs::PackListing,
    let_in: crate::let_in::Listing,
    mod_projects: crate::mod_projects::ProjectListing,
    site_data: crate::site_data::Held,
    filter_lists: Option<Rc<crate::filter_lists::Listing>>,
    network: Rc<crate::network::Listing>,
    sites: Rc<crate::sites::Listing>,
    owner: Option<SharedApplicationSettingsOwner>,
}

impl LiveSettingsHandle {
    pub(crate) fn attach_controls(&self,app:&crate::app::App) {
        let chords=&app.shell_chrome_config().browser_chords;
        app.personal.connect(app.packs.clone(),crate::shell_services::BrowserCommand::all()
            .flat_map(|c|crate::shell_services::KeyChord::parse_list(&chords.text(c)).unwrap_or_default()).collect());
        self.0.borrow_mut().personal=app.personal.clone();
    }
    pub(super) fn personal(&self)->crate::controls::personal::Personal{
        self.0.borrow().personal.clone()
    }
    pub fn new(settings: &ApplicationSettings) -> Self {
        Self(Rc::new(RefCell::new(LiveSettingsState {
            personal: Default::default(),
            snapshot: ChromeSettings::from(settings),
            catalog_applied: false,
            actions: Default::default(),
            notice: None,
            pack_settings: PackSettings::default(),
            pack_edits: Vec::new(),
            command_packs: Default::default(),
            let_in: Default::default(),
            mod_projects: Default::default(),
            site_data: Default::default(),
            filter_lists: None,
            network: Default::default(),
            sites: Default::default(),
            owner: None,
        })))
    }

    pub(crate) fn from_provider(provider: ApplicationSettingsProvider) -> Self {
        let handle = Self::new(provider.settings());
        let owner = SharedApplicationSettingsOwner::new(provider);
        handle.0.borrow_mut().owner = Some(owner.clone());
        let snapshot = owner.provider_snapshot();
        handle.publish_provider(&snapshot);
        handle
    }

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

    /// Takes what the system says now, and tells whether that is new.
    pub(crate) fn follow_system(&self, system: cambium::preferences::Preferences) -> bool {
        let mut state = self.0.borrow_mut();
        let is_new = state.snapshot.preferences.system != system;
        if is_new {
            state.snapshot = state.snapshot.clone().in_system(system);
        }
        is_new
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

    pub(crate) fn publish_let_in(&self, next: crate::let_in::Listing) -> bool {
        let mut state = self.0.borrow_mut();
        let changed = state.let_in != next;
        state.let_in = next;
        changed
    }

    pub(crate) fn let_in(&self) -> crate::let_in::Listing {
        self.0.borrow().let_in.clone()
    }

    pub(crate) fn publish_site_data(&self, next: crate::site_data::Held) -> bool {
        std::mem::replace(&mut self.0.borrow_mut().site_data, next) != next
    }

    pub(crate) fn site_data(&self) -> crate::site_data::Held {
        self.0.borrow().site_data
    }

    pub(crate) fn publish_filter_lists(&self, next: crate::filter_lists::Listing) {
        self.0.borrow_mut().filter_lists = Some(Rc::new(next));
    }

    pub(crate) fn filter_lists(&self) -> Option<Rc<crate::filter_lists::Listing>> {
        self.0.borrow().filter_lists.clone()
    }

    pub(crate) fn publish_network(&self, next: crate::network::Listing) -> bool {
        let mut state = self.0.borrow_mut();
        if *state.network == next {
            return false;
        }
        state.network = Rc::new(next);
        true
    }

    pub(crate) fn network(&self) -> Rc<crate::network::Listing> {
        self.0.borrow().network.clone()
    }

    pub(crate) fn publish_sites(&self, next: crate::sites::Listing) {
        self.0.borrow_mut().sites = Rc::new(next);
    }

    pub(crate) fn sites(&self) -> Rc<crate::sites::Listing> {
        self.0.borrow().sites.clone()
    }

    pub(crate) fn publish_mod_projects(&self, next: crate::mod_projects::ProjectListing) -> bool {
        let mut state = self.0.borrow_mut();
        if state.mod_projects == next {
            return false;
        }
        state.mod_projects = next;
        true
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
        let system = state.snapshot.preferences.system;
        let mut next = ChromeSettings::from_provider(provider, system);
        if state.catalog_applied {
            next.theme_id = state.snapshot.theme_id.clone();
            next.theme_mode = state.snapshot.theme_mode.clone();
            next.theme = state.snapshot.theme.clone();
            next.document_palettes = state.snapshot.document_palettes.clone();
            next.interface_font_properties = state.snapshot.interface_font_properties.clone();
        }
        state.snapshot = next;
        state.catalog_applied = true;
    }

    pub(crate) fn apply_provider(&self, provider: &ApplicationSettingsProvider) {
        let mut state = self.0.borrow_mut();
        let system = state.snapshot.preferences.system;
        state.snapshot = ChromeSettings::from_provider(provider, system);
        state.catalog_applied = true;
    }
}
