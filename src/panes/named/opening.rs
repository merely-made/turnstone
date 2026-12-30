use super::{Application, Deserialize, Placement, Serialize, Workspace, WorkspaceRecord};
use crate::panes::{PaneKindId, RailCommand, activity_entries, legacy_pane_content};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opening {
    Current,
    Activity(String),
}

impl Opening {
    pub(super) fn choices(app: &Application) -> Vec<(Self, &'static str)> {
        std::iter::once((Self::Current, "Current activity"))
            .chain(activity_entries(app).into_iter().filter_map(|entry| {
                let RailCommand::Pane(role) = entry.command else {
                    return None;
                };
                Some((Self::Activity(role.to_owned()), entry.label))
            }))
            .collect()
    }

    pub(super) fn label(&self, choices: &[(Self, &str)]) -> String {
        if let Some((_, label)) = choices.iter().find(|(choice, _)| choice == self) {
            return (*label).to_owned();
        }
        match self {
            Self::Current => "Current activity".to_owned(),
            Self::Activity(role) => legacy_pane_content(&PaneKindId::new(role))
                .map_or_else(|| role.clone(), |pane| pane.label().to_owned()),
        }
    }

    pub(super) fn warning(&self, choices: &[(Self, &str)]) -> Option<String> {
        (!choices.iter().any(|(choice, _)| choice == self)).then(|| {
            format!(
                "{} is unavailable in this application. Opens on the current activity instead.",
                self.label(choices)
            )
        })
    }
}

impl Placement {
    // Read a legacy choice from the old snapshot *before* replacing it on
    // Capture. Opening an untouched legacy record restores it verbatim.
    pub(super) fn opening(&self) -> Opening {
        self.opens_on.clone().unwrap_or_else(|| {
            WorkspaceRecord::decode(self.panes.clone())
                .ok()
                .and_then(|frame| frame.layout.base_activity())
                .map_or(Opening::Current, |role| {
                    Opening::Activity(role.as_str().to_owned())
                })
        })
    }
}

impl Workspace<'_> {
    pub(super) fn choose_opening(
        &self,
        layout: &Placement,
        frame: &mut WorkspaceRecord,
    ) -> Result<Option<String>, String> {
        let Some(choice) = &layout.opens_on else {
            return Ok(None);
        };
        let choices = Opening::choices(self.app);
        let warning = choice.warning(&choices);
        if let Opening::Activity(role) = choice
            && warning.is_none()
        {
            frame.open_base(role, self.graph, None)?;
        } else if let Some(role) = self.frame.layout.base_activity()
            && choices
                .iter()
                .any(|(choice, _)| matches!(choice, Opening::Activity(id) if id == role.as_str()))
        {
            frame.open_base(role.as_str(), self.graph, Some(self.frame))?;
        }
        Ok(warning)
    }
}
