// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::Action;
use crate::ask::{AskAction, AskBand, DecisionControl};
use crate::user_agent_decision::AuthenticationField;

/// The sign-in fields and the choice buttons of a web decision, as the rows
/// the band stacks under the prompt. A click on a control gives the Ask the
/// keys and then does what the control does; Tab and Enter reach the same
/// controls from the keyboard.
pub(super) fn decision_rows(band: &AskBand) -> Vec<WbView> {
    let mut rows: Vec<WbView> = Vec::new();
    let anchor = band.anchor;
    let request = band.request;
    for field in &band.fields {
        let name = field.field;
        let mut parts: Vec<WbView> = vec![
            Box::new(
                el::<_, WorkbenchState, ()>("span", format!("{}:", field.label))
                    .attr("class", "ask-count"),
            ),
            Box::new(
                el::<_, WorkbenchState, ()>("span", field.text.clone()).attr("class", "ask-text"),
            ),
        ];
        if field.active && band.focused {
            parts.push(Box::new(
                el::<_, WorkbenchState, ()>("span", ()).attr("class", "ask-caret"),
            ));
        }
        let row = el::<_, WorkbenchState, ()>("div", parts)
            .attr(
                "class",
                if field.active {
                    "ask-row ask-line ask-field-active"
                } else {
                    "ask-row ask-line"
                },
            )
            .attr("role", "textbox")
            .attr("aria-label", field.label)
            .attr("data-ask-field", field_name(name));
        rows.push(Box::new(cambium::on_click(
            row,
            move |state: &mut WorkbenchState, _: PointerClick| {
                state
                    .read_actions
                    .push(Action::Ask(AskAction::Focus(anchor)));
                state
                    .read_actions
                    .push(Action::FocusAuthenticationField(name));
            },
        )));
    }
    if band.buttons.is_empty() {
        return rows;
    }
    let mut buttons: Vec<WbView> = Vec::new();
    for button in &band.buttons {
        let (control, enabled) = (button.control, button.enabled);
        let remember = control == DecisionControl::Remember;
        let mut class = String::from("ask-button");
        if button.selected {
            class.push_str(" ask-selected");
        }
        if !enabled {
            class.push_str(" ask-disabled");
        }
        let view = el::<_, WorkbenchState, ()>("div", button.label.clone())
            .attr("class", class)
            .attr("role", if remember { "checkbox" } else { "button" })
            .attr("aria-label", button.label.clone())
            .attr("aria-disabled", if enabled { "false" } else { "true" });
        buttons.push(Box::new(cambium::on_click(
            view,
            move |state: &mut WorkbenchState, _: PointerClick| {
                if !enabled {
                    return;
                }
                state
                    .read_actions
                    .push(Action::Ask(AskAction::Focus(anchor)));
                let Some(request) = request else { return };
                state.read_actions.push(match control {
                    DecisionControl::Choice(choice) => Action::ChoosePermission { request, choice },
                    DecisionControl::Remember => Action::ToggleAuthenticationMemory,
                    DecisionControl::SignIn => Action::SubmitAuthentication { request },
                    DecisionControl::Cancel => Action::CancelAuthentication { request },
                    DecisionControl::Field(field) => Action::FocusAuthenticationField(field),
                });
            },
        )));
    }
    rows.push(Box::new(
        el::<_, WorkbenchState, ()>("div", buttons).attr("class", "ask-row ask-buttons"),
    ));
    rows
}

fn field_name(field: AuthenticationField) -> &'static str {
    match field {
        AuthenticationField::Username => "username",
        AuthenticationField::Password => "password",
    }
}
