use super::Application;
use crate::panes::{PaneMinimum, PaneMinimums};
use incipit::application::Refusal;
use platen::FormeLimits;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceView {
    pub shown_kib: usize,
    pub coloured_kib: usize,
    pub wrap: bool,
}

impl Default for SourceView {
    fn default() -> Self {
        Self {
            shown_kib: 4096,
            coloured_kib: 1024,
            wrap: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverviewLimits {
    pub buttons: usize,
    pub links: usize,
}

impl Default for OverviewLimits {
    fn default() -> Self {
        Self {
            buttons: 64,
            links: 4096,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saving {
    pub busy_percent: usize,
}

impl Default for Saving {
    fn default() -> Self {
        Self { busy_percent: 20 }
    }
}

impl Saving {
    pub fn rest_after(&self, took: Duration) -> Duration {
        took.mul_f64(100.0 / self.busy_percent as f64 - 1.0)
    }
}

pub(super) struct Placement {
    limits: FormeLimits,
    minimums: PaneMinimums,
    source: SourceView,
    overview: OverviewLimits,
    saving: Saving,
}

impl Placement {
    pub fn parse(settings: &BTreeMap<String, String>) -> Result<Self, Refusal> {
        let mut limits = FormeLimits::default();
        let mut minimums = PaneMinimums::default();
        let mut source = SourceView::default();
        let mut overview = OverviewLimits::default();
        let mut saving = Saving::default();
        for (name, value) in settings {
            let bad = || Refusal::Invalid(format!("workspace setting {name}={value}"));
            let limit = match name.as_str() {
                "forme.members" => &mut limits.members,
                "forme.remembered_ids" => &mut limits.remembered_ids,
                "forme.depth" => &mut limits.depth,
                "source.shown_kib" => &mut source.shown_kib,
                "source.coloured_kib" => &mut source.coloured_kib,
                "overview.buttons" => &mut overview.buttons,
                "overview.links" => &mut overview.links,
                "saving.busy_percent" => &mut saving.busy_percent,
                "source.wrap" => {
                    source.wrap = value.parse().map_err(|_| bad())?;
                    continue;
                },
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
        let Saving { busy_percent } = saving;
        if busy_percent > 100 {
            return Err(Refusal::Invalid(format!(
                "workspace setting saving.busy_percent={busy_percent}"
            )));
        }
        Ok(Self {
            limits,
            minimums,
            source,
            overview,
            saving,
        })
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
        let SourceView {
            shown_kib,
            coloured_kib,
            wrap,
        } = self.source;
        text.push_str(&format!(
            "; page source: {shown_kib} KiB shown, {coloured_kib} KiB coloured, {}",
            if wrap { "wrapped" } else { "not wrapped" }
        ));
        let OverviewLimits { buttons, links } = self.overview;
        text.push_str(&format!(
            "; Overview: {buttons} page buttons, {links} links drawn"
        ));
        let Saving { busy_percent } = self.saving;
        text.push_str(&format!("; saving: at most {busy_percent}% of the time"));
        text
    }
}

impl Application {
    pub fn forme_limits(&self) -> FormeLimits {
        self.activation.placement.limits
    }

    pub fn source_view(&self) -> SourceView {
        self.activation.placement.source
    }

    pub fn overview_limits(&self) -> OverviewLimits {
        self.activation.placement.overview
    }

    pub fn saving(&self) -> Saving {
        self.activation.placement.saving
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
        assert_eq!(stock.source_view(), SourceView::default());
        assert_eq!(stock.overview_limits(), OverviewLimits::default());
        assert_eq!(stock.saving(), Saving::default());
    }

    #[test]
    fn how_much_the_overview_shows_belongs_to_the_selected_project() {
        let app = with(
            r#""overview.buttons" = "12"
"overview.links" = "300""#,
        )
        .unwrap();
        let limits = OverviewLimits {
            buttons: 12,
            links: 300,
        };
        assert_eq!(app.overview_limits(), limits);
    }

    #[test]
    fn how_busy_saving_may_be_belongs_to_the_selected_project() {
        let took = Duration::from_millis(100);
        for (percent, rest) in [("20", 400), ("50", 100), ("100", 0)] {
            let app = with(&format!(r#""saving.busy_percent" = "{percent}""#)).unwrap();
            assert_eq!(app.saving().rest_after(took).as_millis(), rest);
        }
    }

    #[test]
    fn how_page_source_is_shown_belongs_to_the_selected_project() {
        let app = with(
            r#""source.shown_kib" = "64"
"source.coloured_kib" = "16"
"source.wrap" = "false""#,
        )
        .unwrap();
        assert_eq!(
            app.source_view(),
            SourceView {
                shown_kib: 64,
                coloured_kib: 16,
                wrap: false,
            }
        );
    }

    #[test]
    fn malformed_or_inconsistent_limits_are_refused_before_launch() {
        for value in [
            r#""minimum.turnstone.graph" = "20x0""#,
            r#""forme.members" = "0""#,
            r#""forme.depth" = "-1""#,
            r#""forme.depth" = "128""#,
            r#""forme.remembered_ids" = "4""#,
            r#""source.shown_kib" = "0""#,
            r#""source.coloured_kib" = "-1""#,
            r#""source.wrap" = "sometimes""#,
            r#""overview.buttons" = "0""#,
            r#""overview.links" = "all""#,
            r#""saving.busy_percent" = "0""#,
            r#""saving.busy_percent" = "101""#,
        ] {
            assert!(with(value).is_err(), "{value}");
        }
    }
}
