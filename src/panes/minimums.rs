#[cfg(not(target_arch = "wasm32"))]
mod profile;

use super::{PaneMinimum, PaneMinimums, pane_definition};
use crate::application::Application;
use cambium::{ComponentView, PointerClick, button, component, el, setting_row};
use std::str::FromStr;
use surface_api::settings::{
    SettingControl, SettingMovement, SettingMutability, SettingScope, SettingSecurity, SettingSpec,
    SettingValue,
};

impl FromStr for PaneMinimum {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let invalid = "Enter width x height in logical pixels, e.g. 320x180.";
        let (width, height) = value.split_once(['x', '×']).ok_or(invalid)?;
        let dimension = |text: &str| {
            text.trim()
                .parse::<u16>()
                .ok()
                .filter(|v| *v > 0)
                .ok_or(invalid)
        };
        Ok(Self {
            width: dimension(width)?,
            height: dimension(height)?,
        })
    }
}

impl std::fmt::Display for PaneMinimum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub workspace: String,
    pub kind: String,
    pub value: Option<PaneMinimum>,
}

impl cambium::Action for Change {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    workspace: String,
    rows: Vec<Row>,
    status: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    kind: String,
    label: String,
    size: PaneMinimum,
    personal: bool,
}

impl Application {
    pub fn workspace_key(&self) -> String {
        format!("{}:{}:{}", self.id().len(), self.id(), self.workspace())
    }
}

impl Controls {
    pub(crate) fn new(app: &Application, personal: &PaneMinimums, status: Option<String>) -> Self {
        let rows = std::iter::once(app.root())
            .chain(app.tools())
            .filter_map(|kind| {
                let definition = pane_definition(kind)?;
                let size = personal
                    .get(kind)
                    .or_else(|| app.authored_minimums().get(kind))
                    .copied()
                    .unwrap_or_else(|| definition.minimum());
                Some(Row {
                    kind: kind.to_owned(),
                    label: definition.display_name.to_string(),
                    size,
                    personal: personal.contains_key(kind),
                })
            })
            .collect();
        Self {
            workspace: app.workspace_key(),
            rows,
            status,
        }
    }

    fn changed(&self, current: &PaneMinimums, change: Change) -> Result<PaneMinimums, String> {
        if self.workspace != change.workspace
            || !self.rows.iter().any(|row| row.kind == change.kind)
        {
            return Err("Pane no longer available in this workspace".into());
        }
        let mut next = current.clone();
        if let Some(size) = change.value {
            if size.width == 0 || size.height == 0 {
                return Err("Both dimensions must be positive".into());
            }
            next.insert(change.kind, size);
        } else {
            next.remove(&change.kind);
        }
        Ok(next)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sizing {
    personal: PaneMinimums,
    load_error: Option<String>,
    pub resolved: PaneMinimums,
    pub controls: Controls,
}

impl Sizing {
    pub fn load(app: &Application, data: Result<Option<String>, String>) -> Self {
        let loaded = data.and_then(|data| {
            let Some(text) = data else {
                return Ok(PaneMinimums::new());
            };
            let sizes: std::collections::BTreeMap<String, String> =
                serde_json::from_str(&text).map_err(|e| e.to_string())?;
            sizes
                .into_iter()
                .map(|(key, value)| {
                    let size = value.parse::<PaneMinimum>().map_err(str::to_string)?;
                    Ok((key, size))
                })
                .collect()
        });
        let (personal, status) = match loaded {
            Ok(values) => (values, None),
            Err(reason) => (
                PaneMinimums::new(),
                Some(format!("Could not load pane minimums: {reason}")),
            ),
        };
        let controls = Controls::new(app, &personal, status.clone());
        let mut resolved = app.authored_minimums().clone();
        resolved.extend(personal.clone());
        Self {
            personal,
            load_error: status,
            resolved,
            controls,
        }
    }

    pub fn apply(
        &mut self,
        app: &Application,
        change: Change,
        write: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        if let Some(reason) = &self.load_error {
            return Err(reason.clone());
        }
        let result = self.save(app, change, write);
        if let Err(reason) = &result {
            self.controls.status = Some(format!("Could not save pane minimums: {reason}"));
        }
        result
    }

    fn save(
        &mut self,
        app: &Application,
        change: Change,
        write: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        if change.workspace != app.workspace_key() {
            return Err("The active workspace changed".into());
        }
        let next = self.controls.changed(&self.personal, change)?;
        let values = next
            .iter()
            .map(|(key, size)| (key, size.to_string()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let data = serde_json::to_string(&values).map_err(|e| e.to_string())?;
        write(&data)?;
        self.resolved = app.authored_minimums().clone();
        self.resolved.extend(next.clone());
        self.controls = Controls::new(app, &next, None);
        self.personal = next;
        Ok(())
    }
}

#[derive(Default)]
struct Editor {
    open: bool,
    error: Option<String>,
}

fn row(props: &Controls, row: &Row) -> ComponentView<Editor, Change> {
    let spec = SettingSpec {
        id: format!("minimum.{}", row.kind),
        label: row.label.clone(),
        scope: SettingScope::Application,
        movement: SettingMovement::LocalOnly,
        mutability: SettingMutability::Live,
        security: SettingSecurity::Ordinary,
        control: SettingControl::Text,
        value: SettingValue::Text(row.size.to_string()),
    };
    let reset = Change {
        workspace: props.workspace.clone(),
        kind: row.kind.clone(),
        value: None,
    };
    let target = reset.clone();
    let label = row.label.clone();
    let input = setting_row(
        &spec,
        row.label.clone(),
        move |state: &mut Editor, value| {
            let SettingValue::Text(text) = value else {
                return None;
            };
            match text.parse::<PaneMinimum>() {
                Ok(size) => {
                    state.error = None;
                    Some(Change {
                        value: Some(size),
                        ..target.clone()
                    })
                },
                Err(reason) => {
                    state.error = Some(format!("{}: {reason}", label));
                    None
                },
            }
        },
    );
    let clear = row.personal.then(|| {
        let title = format!("Reset {}", row.label);
        button(title, move |state: &mut Editor, _: PointerClick| {
            state.error = None;
            reset.clone()
        })
        .attr("class", "setting-apply")
    });
    Box::new(el("div", (input, clear)))
}

fn body(props: &Controls, state: &Editor) -> ComponentView<Editor, Change> {
    let toggle = button("Pane minimums", |state: &mut Editor, _: PointerClick| {
        state.open = !state.open;
        None::<Change>
    })
    .attr("aria-expanded", state.open.to_string())
    .attr("class", "setting-apply");
    let fields = state.open.then(|| {
        let rows = props.rows.iter().map(|r| row(props, r)).collect::<Vec<_>>();
        let message = state
            .error
            .as_ref()
            .or(props.status.as_ref())
            .cloned()
            .unwrap_or_default();
        el(
            "div",
            (
                el("div", "Width x height in logical pixels"),
                el("div", message).attr("role", "status"),
                rows,
            ),
        )
    });
    Box::new(el("div", (toggle, fields)).attr("class", "pane-minimums"))
}

pub fn view<S: 'static, A: 'static, O: cambium::OptionalAction<A> + 'static>(
    props: Controls,
    apply: impl Fn(&mut S, Change) -> O + 'static,
) -> ComponentView<S, A> {
    Box::new(component(
        props,
        |_| Editor::default(),
        |previous, next, state| {
            if previous.workspace != next.workspace {
                *state = Editor::default();
            }
        },
        body,
        apply,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{STOCK, Selection, kind};

    fn project(width: u16) -> Application {
        let src = STOCK.replace(
            "[workspaces.main.settings]",
            &format!("[workspaces.main.settings]\n\"minimum.turnstone.graph\" = \"{width}x160\""),
        );
        Selection::host(&src).unwrap().prepare("start").unwrap()
    }

    fn change(app: &Application, value: Option<&str>) -> Change {
        Change {
            workspace: app.workspace_key(),
            kind: kind::GRAPH.into(),
            value: value.map(|s| s.parse().unwrap()),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn setting_rows_apply_and_reset_only_the_requested_pane() {
        use cambium::GenetAppRunner;
        use layout_dom_api::LayoutDom;
        use std::{cell::RefCell, rc::Rc};
        fn render(state: &Controls) -> ComponentView<Controls, Change> {
            view(state.clone(), |_, change| change)
        }
        let app = project(280);
        let sizes = Sizing::load(&app, Ok(Some(r#"{"turnstone.graph":"319x160"}"#.into())));
        let dom = Rc::new(RefCell::new(genet_scripted_dom::ScriptedDom::new()));
        let document = dom.borrow().document();
        let mut runner = GenetAppRunner::new_at(dom.clone(), document, render, sizes.controls);
        let mut click = |label: &str| {
            let selector = taproot::Selector::class("setting-apply").containing(label);
            let node = taproot::matching_estimated_fixture(&*dom.borrow(), &selector)[0];
            runner.dispatch_click(node, PointerClick::at((0.0, 0.0)))
        };
        assert!(click("Pane minimums").is_empty());
        assert_eq!(click("Apply"), vec![change(&app, Some("319x160"))]);
        assert_eq!(click("Reset Map"), vec![change(&app, None)]);
    }

    #[test]
    fn host_overrides_are_separate_from_activation_and_can_be_reloaded() {
        let mut app = project(260);
        let template = app.clone();
        let mut record = String::new();
        app.set_pane_minimum(change(&app, Some("417x150")), |text| {
            record = text.to_string();
            Ok(())
        })
        .unwrap();
        assert_eq!(app.pane_minimums()[kind::GRAPH].width, 417);
        assert_eq!(template.pane_minimums()[kind::GRAPH].width, 260);
        let mut reopened = project(271);
        reopened.load_pane_minimums(Ok(Some(record)));
        assert_eq!(reopened.pane_minimums(), app.pane_minimums());
        reopened
            .set_pane_minimum(change(&reopened, None), |_| Ok(()))
            .unwrap();
        assert_eq!(reopened.pane_minimums()[kind::GRAPH].width, 271);
    }

    #[test]
    fn overrides_survive_cold_restore_and_reset_to_the_latest_authored_value() {
        let app = project(280);
        let mut state = Sizing::load(&app, Ok(None));
        assert_eq!(state.resolved[kind::GRAPH].width, 280);
        let mut record = None;
        state
            .apply(&app, change(&app, Some("361 × 150")), |text| {
                record = Some(text.to_owned());
                Ok(())
            })
            .unwrap();
        assert_eq!(app.pane_minimums()[kind::GRAPH].width, 280);
        let updated = project(315);
        let mut restored = Sizing::load(&updated, Ok(record));
        assert_eq!(restored.resolved[kind::GRAPH].width, 361);
        assert_eq!(restored.resolved[kind::GRAPH].height, 150);
        restored
            .apply(&updated, change(&updated, None), |text| {
                assert_eq!(text, "{}");
                Ok(())
            })
            .unwrap();
        assert_eq!(restored.resolved, *updated.pane_minimums());
    }

    #[test]
    fn refusal_keeps_the_last_successful_minimum_and_unknown_keys() {
        let app = project(220);
        let mut state = Sizing::load(&app, Ok(Some(r#"{"future.pane":"23x80"}"#.into())));
        let update = change(&app, Some("480x270"));
        let before = state.resolved.clone();
        assert!(
            state
                .apply(&app, update.clone(), |_| Err("storage full".into()))
                .is_err()
        );
        assert_eq!(state.resolved, before);
        assert!(
            state
                .controls
                .status
                .as_deref()
                .unwrap()
                .contains("storage full")
        );
        state
            .apply(&app, update, |text| {
                assert!(text.contains("future.pane"));
                Ok(())
            })
            .unwrap();
        assert!(state.controls.status.is_none());
    }

    #[test]
    fn invalid_sizes_stale_targets_and_unreadable_preferences_cannot_write() {
        for bad in ["0x160", "10x-5", "300", "1x2x3", "999999x1"] {
            assert!(bad.parse::<PaneMinimum>().is_err());
        }
        let app = project(240);
        let mut state = Sizing::load(&app, Ok(None));
        let mut request = change(&app, None);
        request.workspace.push('x');
        assert!(state.apply(&app, request, |_| panic!()).is_err());
        let mut damaged = Sizing::load(&app, Ok(Some("{".into())));
        assert!(
            damaged
                .apply(&app, change(&app, None), |_| panic!())
                .is_err()
        );
        assert_eq!(damaged.resolved, *app.pane_minimums());
    }
}
