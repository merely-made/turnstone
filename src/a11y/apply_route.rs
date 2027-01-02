use super::*;

pub(crate) fn apply_route(
    app: &mut App,
    route: Option<&A11yRoute>,
    target: accesskit::NodeId,
) -> Vec<crate::action::Effect> {
    match route {
        Some(A11yRoute::OpenOmnibar) => {
            app.update(crate::action::Action::OmnibarOpen { command: false })
        },
        Some(A11yRoute::Action(action)) => app.update(action.clone()),
        Some(A11yRoute::HistoryControl { index, action }) => {
            if history_page::control(app, *index).is_some_and(|(_, current)| current == *action) {
                app.update(crate::action::Action::HistoryPage(action.clone()))
            } else {
                app.note(crate::observe::AppEvent::InteractionMissed {
                    what: "a11y-action",
                    target: "the history page changed".to_string(),
                });
                Vec::new()
            }
        },
        Some(A11yRoute::OmnibarRow {
            index,
            suggestion,
            kept,
        }) if app.omnibar.open
            && app.omnibar.suggestions.get(*index) == Some(suggestion)
            && kept.is_none_or(|kept| {
                app.omnibar.text().trim().starts_with('>')
                    && matches!(suggestion, crate::ui::Suggestion::Act { label, .. }
                        if app.command_keep_states().of(label) == Some(kept))
            }) =>
        {
            let action = if kept.is_some() {
                crate::action::Action::OmnibarToggleKeepRow(*index)
            } else {
                crate::action::Action::OmnibarCommitRow(*index)
            };
            app.update(action)
        },
        Some(A11yRoute::DocumentPart { pane, id }) => {
            if app.graph_views.parts.invoke(*pane, *id) {
                vec![crate::action::Effect::Redraw]
            } else {
                vec![]
            }
        },
        Some(A11yRoute::SelectMember { pane, member }) => {
            if app.graph_pane_select_member(*pane, *member) {
                vec![crate::action::Effect::Redraw]
            } else {
                app.note(crate::observe::AppEvent::InteractionMissed {
                    what: "a11y-action",
                    target: member.to_string(),
                });
                Vec::new()
            }
        },
        Some(
            A11yRoute::Contributed { .. }
            | A11yRoute::RetainedChrome { .. }
            | A11yRoute::Frame(_)
            | A11yRoute::WindowCaption(_),
        ) => {
            app.note(crate::observe::AppEvent::InteractionMissed {
                what: "a11y-action",
                target: "contributed route reached app-only lowering".to_string(),
            });
            Vec::new()
        },
        Some(A11yRoute::OmnibarRow { .. }) | None => {
            app.note(crate::observe::AppEvent::InteractionMissed {
                what: "a11y-action",
                target: format!("{target:?}"),
            });
            Vec::new()
        },
    }
}
