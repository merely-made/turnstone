use super::{Command, Controls};
use cambium::{ComponentView, PointerClick, button, component, el, setting_row};
use surface_api::settings::{
    SettingControl, SettingMovement, SettingMutability, SettingScope, SettingSecurity, SettingSpec,
    SettingValue,
};

type Child = ComponentView<bool, Command>;

fn action(label: impl Into<String>, command: Command) -> Child {
    Box::new(
        button(label.into(), move |_: &mut bool, _: PointerClick| {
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
        |_: &mut bool, value| match value {
            SettingValue::Text(name) => Some(Command::Create(name)),
            _ => None,
        },
    ))
}

fn fields(controls: &Controls) -> Vec<Child> {
    let mut rows: Vec<Child> = Vec::new();
    if let Some(message) = &controls.notice {
        rows.push(Box::new(el("div", message.clone()).attr("role", "status")));
    }
    if controls.busy || controls.broken {
        return rows;
    }
    if let Some(draft) = &controls.draft {
        rows.push(Box::new(el("div", format!("Editing {}", draft.name))));
        rows.push(action("Capture current layout", Command::Capture));
        if draft.undo {
            rows.push(action("Undo capture", Command::Undo));
        }
        if draft.redo {
            rows.push(action("Redo capture", Command::Redo));
        }
        if draft.changed {
            rows.push(action("Apply named arrangement", Command::Apply));
        }
        rows.push(action("Discard draft", Command::Discard));
    } else {
        rows.push(create());
        for name in &controls.names {
            rows.push(Box::new(el(
                "div",
                (
                    action(format!("Open {name}"), Command::Open(name.clone())),
                    action(format!("Edit {name}"), Command::Edit(name.clone())),
                ),
            )));
        }
    }
    rows
}

fn body(controls: &Controls, open: &bool) -> Child {
    let toggle = button("Named arrangements", |open: &mut bool, _: PointerClick| {
        *open = !*open;
        None::<Command>
    })
    .attr("aria-expanded", open.to_string())
    .attr("class", "setting-apply");
    Box::new(el(
        "div",
        (toggle, open.then(|| el("div", fields(controls)))),
    ))
}

pub fn view<S: 'static, A: 'static, O: cambium::OptionalAction<A> + 'static>(
    controls: Controls,
    apply: impl Fn(&mut S, Command) -> O + 'static,
) -> ComponentView<S, A> {
    Box::new(component(controls, |_| false, |_, _, _| {}, body, apply))
}
