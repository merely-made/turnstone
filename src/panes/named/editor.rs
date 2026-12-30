use super::{Command, Controls};
use cambium::{ComponentView, PointerClick, button, component, el, setting_row};
use surface_api::settings::{
    SettingControl, SettingMovement, SettingMutability, SettingScope, SettingSecurity, SettingSpec,
    SettingValue,
};

#[derive(Default)]
struct Panel {
    open: bool,
    choosing: bool,
}

type Child = ComponentView<Panel, Command>;

fn action(label: impl Into<String>, command: Command) -> Child {
    Box::new(
        button(label.into(), move |panel: &mut Panel, _: PointerClick| {
            panel.choosing = false;
            command.clone()
        })
        .attr("class", "setting-apply"),
    )
}

fn create() -> Child {
    let spec = SettingSpec {
        id: "arrangement.name".into(),
        label: "New arrangement".into(),
        scope: SettingScope::Application,
        movement: SettingMovement::LocalOnly,
        mutability: SettingMutability::Live,
        security: SettingSecurity::Ordinary,
        control: SettingControl::Text,
        value: SettingValue::Text(String::new()),
    };
    Box::new(setting_row(
        &spec,
        "New arrangement",
        |_: &mut Panel, value| match value {
            SettingValue::Text(name) => Some(Command::Create(name)),
            _ => None,
        },
    ))
}

fn opening(controls: &Controls, selected: &super::Opening, choosing: bool) -> Child {
    let label = format!("Opens on: {}", selected.label(&controls.choices));
    let toggle = button(label, |panel: &mut Panel, _: PointerClick| {
        panel.choosing = !panel.choosing;
        None::<Command>
    })
    .attr("aria-expanded", choosing.to_string())
    .attr("class", "setting-apply");
    let choices = choosing.then(|| {
        let buttons: Vec<Child> = controls
            .choices
            .iter()
            .map(|(choice, label)| {
                let pressed = choice == selected;
                let value = choice.clone();
                Box::new(
                    button(*label, move |panel: &mut Panel, _: PointerClick| {
                        panel.choosing = false;
                        Command::OpensOn(value.clone())
                    })
                    .attr("aria-pressed", pressed.to_string())
                    .attr("class", "setting-apply"),
                ) as Child
            })
            .collect();
        el("div", buttons)
            .attr("role", "group")
            .attr("aria-label", "Opening activity")
            .attr("style", "display:flex;flex-wrap:wrap;gap:4px")
    });
    let warning = selected
        .warning(&controls.choices)
        .map(|text| el("div", text));
    Box::new(el("div", (toggle, warning, choices)))
}

fn fields(controls: &Controls, choosing: bool) -> Vec<Child> {
    let mut rows: Vec<Child> = Vec::new();
    if let Some(message) = &controls.notice {
        rows.push(Box::new(el("div", message.clone()).attr("role", "status")));
    }
    if controls.busy || controls.broken {
        return rows;
    }
    if let Some(draft) = &controls.draft {
        rows.push(Box::new(el("div", format!("Editing {}", draft.name))));
        rows.push(opening(controls, &draft.opening, choosing));
        rows.push(action("Capture current layout", Command::Capture));
        if draft.undo {
            rows.push(action("Undo change", Command::Undo));
        }
        if draft.redo {
            rows.push(action("Redo change", Command::Redo));
        }
        if draft.changed {
            rows.push(action("Apply named arrangement", Command::Apply));
        }
        rows.push(action("Discard draft", Command::Discard));
    } else {
        rows.push(create());
        for (name, warning) in &controls.names {
            rows.push(Box::new(el(
                "div",
                (
                    warning.as_ref().map(|text| el("div", text.clone())),
                    action(format!("Open {name}"), Command::Open(name.clone())),
                    action(format!("Edit {name}"), Command::Edit(name.clone())),
                ),
            )));
        }
    }
    rows
}

fn body(controls: &Controls, panel: &Panel) -> Child {
    let toggle = button(
        "Named arrangements",
        |panel: &mut Panel, _: PointerClick| {
            panel.open = !panel.open;
            panel.choosing = false;
            None::<Command>
        },
    )
    .attr("aria-expanded", panel.open.to_string())
    .attr("class", "setting-apply");
    Box::new(el(
        "div",
        (
            toggle,
            panel
                .open
                .then(|| el("div", fields(controls, panel.choosing))),
        ),
    ))
}

pub fn view<S: 'static, A: 'static, O: cambium::OptionalAction<A> + 'static>(
    controls: Controls,
    apply: impl Fn(&mut S, Command) -> O + 'static,
) -> ComponentView<S, A> {
    Box::new(component(
        controls,
        |_| Panel::default(),
        |_, _, _| {},
        body,
        apply,
    ))
}
