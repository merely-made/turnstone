use super::{is_utility_drawer_kind, kind};
use crate::application::Application;

pub const ACTIVITY_ICONS: &str = include_str!("activity.css");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailCommand {
    Pane(&'static str),
    Search,
    Tabs,
    Fit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailGroup {
    Stage,
    Tools,
    Footer,
}

#[derive(Clone, Copy, Debug)]
pub struct RailEntry {
    pub group: RailGroup,
    pub mark: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub command: RailCommand,
}

pub fn activity_entries(project: &Application) -> Vec<RailEntry> {
    use RailCommand::*;
    use RailGroup::*;
    let mut entries = Vec::new();
    for id in std::iter::once(project.root()).chain(project.tools()) {
        let (id, mark, label) = match id {
            kind::GRAPH => (kind::GRAPH, "◇", "Map"),
            kind::WORKBENCH => (kind::WORKBENCH, "▤", "Read"),
            kind::ROSTER => (kind::ROSTER, "⊞", "Roster"),
            kind::OVERMAP => (kind::OVERMAP, "❖", "Overmap"),
            kind::COMMS => (kind::COMMS, "◎", "Places"),
            kind::INSPECTOR => (kind::INSPECTOR, "ⓘ", "Inspect"),
            kind::ARRANGE => (kind::ARRANGE, "⊟", "Arrange"),
            kind::TRAIL => (kind::TRAIL, "↶", "Memory"),
            kind::SETTINGS => (kind::SETTINGS, "⚙", "Settings"),
            _ => continue,
        };
        if entries
            .iter()
            .any(|entry: &RailEntry| entry.command == Pane(id))
        {
            continue;
        }
        entries.push(RailEntry {
            group: if id == kind::SETTINGS {
                Footer
            } else if is_utility_drawer_kind(id) {
                Tools
            } else {
                Stage
            },
            mark,
            label,
            name: if id == kind::COMMS {
                "Places / Co-op"
            } else {
                label
            },
            command: Pane(id),
        });
    }
    entries.extend([
        RailEntry {
            group: Tools,
            mark: "⌕",
            label: "Search",
            name: "Search this map",
            command: Search,
        },
        RailEntry {
            group: Tools,
            mark: "▥",
            label: "Tabs",
            name: "Tabs",
            command: Tabs,
        },
        RailEntry {
            group: Footer,
            mark: "⌖",
            label: "Fit",
            name: "Fit graph",
            command: Fit,
        },
    ]);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::STOCK;

    #[test]
    fn rail_uses_the_admitted_project_order_and_placement() {
        let app =
            Application::load(STOCK, [kind::GRAPH, kind::INSPECTOR, kind::WORKBENCH]).unwrap();
        let buttons = activity_entries(&app);
        let panes: Vec<_> = buttons
            .iter()
            .filter_map(|button| match button.command {
                RailCommand::Pane(id) => Some((button.group, id)),
                _ => None,
            })
            .collect();
        assert_eq!(
            panes,
            [
                (RailGroup::Stage, kind::GRAPH),
                (RailGroup::Stage, kind::WORKBENCH),
                (RailGroup::Tools, kind::INSPECTOR)
            ]
        );
    }
}
