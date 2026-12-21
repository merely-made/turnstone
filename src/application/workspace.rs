use super::Application;
use crate::panes::{PaneMinimum, PaneMinimums};
use incipit::application::Refusal;
use platen::FormeLimits;
use std::collections::BTreeMap;

pub(super) struct Placement {
    limits: FormeLimits,
    minimums: PaneMinimums,
}

impl Placement {
    pub fn parse(settings: &BTreeMap<String, String>) -> Result<Self, Refusal> {
        let mut limits = FormeLimits::default();
        let mut minimums = PaneMinimums::default();
        for (name, value) in settings {
            let bad = || Refusal::Invalid(format!("workspace setting {name}={value}"));
            let limit = match name.as_str() {
                "forme.members" => &mut limits.members,
                "forme.remembered_ids" => &mut limits.remembered_ids,
                "forme.depth" => &mut limits.depth,
                _ => {
                    if let Some(kind) = name.strip_prefix("minimum.") {
                        if kind.is_empty() {
                            return Err(bad());
                        }
                        let size: PaneMinimum = value.parse().map_err(|_| bad())?;
                        minimums.insert(kind.to_string(), size);
                    }
                    continue;
                },
            };
            *limit = value.parse().map_err(|_| bad())?;
            if *limit == 0 {
                return Err(bad());
            }
        }
        limits.validate_config().map_err(Refusal::Invalid)?;
        Ok(Self { limits, minimums })
    }

    pub fn describe(&self) -> String {
        let FormeLimits {
            members,
            remembered_ids,
            depth,
        } = self.limits;
        let mut text =
            format!("Forme: {members} showings, {remembered_ids} remembered IDs, depth {depth}");
        for (kind, size) in &self.minimums {
            text.push_str(&format!("; {kind} minimum {}x{}", size.width, size.height));
        }
        text
    }
}

impl Application {
    pub fn forme_limits(&self) -> FormeLimits {
        self.activation.placement.limits
    }

    pub(crate) fn authored_minimums(&self) -> &PaneMinimums {
        &self.activation.placement.minimums
    }

    pub fn pane_minimums(&self) -> &PaneMinimums {
        self.sizing
            .as_ref()
            .map_or_else(|| self.authored_minimums(), |sizes| &sizes.resolved)
    }

    pub fn load_pane_minimums(&mut self, stored: Result<Option<String>, String>) {
        self.sizing = Some(std::sync::Arc::new(crate::panes::minimums::Sizing::load(
            self, stored,
        )));
    }

    pub fn minimum_controls(&self) -> crate::panes::minimums::Controls {
        self.sizing.as_ref().map_or_else(
            || crate::panes::minimums::Controls::new(self, &PaneMinimums::new(), None),
            |sizes| sizes.controls.clone(),
        )
    }

    pub fn set_pane_minimum(
        &mut self,
        change: crate::panes::minimums::Change,
        write: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut sizes = self
            .sizing
            .take()
            .map(std::sync::Arc::unwrap_or_clone)
            .unwrap_or_else(|| crate::panes::minimums::Sizing::load(self, Ok(None)));
        let result = sizes.apply(self, change, write);
        self.sizing = Some(std::sync::Arc::new(sizes));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{STOCK, Selection, kind};

    fn with(settings: &str) -> Result<Application, Refusal> {
        let definition = STOCK.replace(
            "[workspaces.main.settings]",
            &format!("[workspaces.main.settings]\n{settings}"),
        );
        Selection::host(&definition)?.prepare("start")
    }

    #[test]
    fn sizing_and_limits_belong_to_the_selected_project() {
        let app = with(
            r#""minimum.turnstone.graph" = "352x149"
"forme.members" = "8"
"forme.depth" = "4"
"forme.remembered_ids" = "20""#,
        )
        .unwrap();
        assert_eq!(app.forme_limits().members, 8);
        assert_eq!(app.forme_limits().depth, 4);
        assert_eq!(app.forme_limits().remembered_ids, 20);
        assert_eq!(app.pane_minimums()[kind::GRAPH].width, 352);
        let stock = Application::stock().unwrap();
        assert!(stock.pane_minimums().is_empty());
        assert_eq!(stock.forme_limits(), FormeLimits::default());
    }

    #[test]
    fn malformed_or_inconsistent_limits_are_refused_before_launch() {
        for value in [
            r#""minimum.turnstone.graph" = "20x0""#,
            r#""forme.members" = "0""#,
            r#""forme.depth" = "-1""#,
            r#""forme.depth" = "128""#,
            r#""forme.remembered_ids" = "4""#,
        ] {
            assert!(with(value).is_err(), "{value}");
        }
    }
}
