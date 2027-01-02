//! Personal views use stable UUIDs, never names or indexes into a picker.
use super::*;
use std::borrow::Cow;
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
pub const DIAL: &str = crate::application::kind::zoom_dial::PANE_KIND;
pub const WORKFLOWS: &str = "turnstone.workflows";
pub const PICKER: &str = "turnstone.personal";
const PREFIX: &str = "turnstone.panel.";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Builtin(&'static str),
    Personal(Uuid),
}
impl From<&'static str> for Role {
    fn from(value: &'static str) -> Self {
        Self::Builtin(value)
    }
}
impl Role {
    pub fn key(self) -> Cow<'static, str> {
        match self {
            Self::Builtin(v) => Cow::Borrowed(v),
            Self::Personal(id) => Cow::Owned(format!("{PREFIX}{id}")),
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            #[cfg(target_arch = "wasm32")]
            DIAL => Self::Builtin(DIAL),
            WORKFLOWS => Self::Builtin(WORKFLOWS),
            PICKER => Self::Builtin(PICKER),
            _ => Self::Personal(s.strip_prefix(PREFIX)?.parse().ok()?),
        })
    }
    pub fn from_uuid(s: &str) -> Option<Self> {
        Some(Self::Personal(s.parse().ok()?))
    }
    pub fn label(self) -> &'static str {
        match self {
            #[cfg(target_arch = "wasm32")]
            Self::Builtin(DIAL) => "Zoom dial",
            Self::Builtin(WORKFLOWS) => "Workflows",
            Self::Builtin(_) => "Personal panes",
            Self::Personal(_) => "Personal pane",
        }
    }
    pub fn command(self, place: &str) -> String {
        format!("pane-{place}:{}", self.key())
    }
}
pub fn editor(id: &str) -> bool {
    id == crate::panes::kind::SETTINGS || Role::parse(id).is_some()
}
impl Library {
    pub fn views(&self) -> Vec<(Role, String)> {
        let mut views = vec![(Role::Builtin(WORKFLOWS), "Workflows".into())];
        views.extend(
            self.panels
                .iter()
                .map(|p| (&p.id, &p.name))
                .chain(self.queries.iter().map(|p| (&p.id, &p.name)))
                .filter_map(|(id, name)| Some((Role::from_uuid(id)?, name.clone()))),
        );
        #[cfg(target_arch = "wasm32")]
        views.push((Role::Builtin(DIAL), Role::Builtin(DIAL).label().into()));
        views
    }
    pub fn title(&self, role: Role) -> Option<String> {
        if role == Role::Builtin(PICKER) {
            return Some(role.label().into());
        }
        self.views()
            .into_iter()
            .find(|(id, _)| *id == role)
            .map(|(_, s)| s)
    }
    pub fn pinned(&self) -> impl Iterator<Item = (Role, String)> + '_ {
        self.views()
            .into_iter()
            .filter(|(role, _)| self.rail.contains(role.key().as_ref()))
    }
    pub fn view_command(&self, id: &str) -> Option<(Role, crate::panes::ActivityPlacement)> {
        use crate::panes::ActivityPlacement::*;
        let (place, key) = id.split_once(':')?;
        let role = Role::parse(key)?;
        self.title(role)?;
        Some((
            role,
            match place {
                "pane-open" => Base,
                "pane-beside" => Beside,
                "pane-window" => Window,
                _ => return None,
            },
        ))
    }
}
pub fn admitted(app: &crate::application::Application) -> bool {
    crate::panes::activity_entries(app)
        .iter()
        .any(|entry| entry.command == crate::panes::RailCommand::Pane(crate::panes::kind::SETTINGS))
}
impl Library {
    pub fn published(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (role, name) in self
            .views()
            .into_iter()
            .chain([(Role::Builtin(PICKER), "Personal panes".into())])
        {
            for (verb, caption) in [
                ("open", "Open"),
                ("beside", "Open beside"),
                ("window", "Open in new window"),
            ] {
                out.insert(role.command(verb), format!("{caption} {name}"));
            }
        }
        for program in &self.workflows {
            out.insert(program.command(), self.workflow_label(program));
        }
        out
    }
}
