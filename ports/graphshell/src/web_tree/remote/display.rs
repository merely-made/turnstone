use super::*;

pub(in crate::web_tree) fn board_semantics(
    remote: &TreeRemote,
    width: u32,
    height: u32,
) -> cambium_rootstock::ProducerSemantics {
    use cambium_rootstock::{ProducerNode, ProducerRole, ProducerSemantics};
    #[cfg(feature = "remote-cards-receipt")]
    let start = now_ms();
    let children = if remote.mounted().is_some() {
        remote
            .board
            .semantic_cards(width, height, remote.board_fit((width, height)))
            .into_iter()
            .map(|(key, name, rect)| ProducerNode {
                domain_ref: None,
                key,
                role: ProducerRole::ListItem,
                name,
                rect,
                actions: Vec::new(),
            })
            .collect()
    } else {
        Vec::new()
    };
    #[cfg(feature = "remote-cards-receipt")]
    cards_receipt::record(|sample| {
        sample.semantic_ms += now_ms() - start;
        sample.semantic_cards += children.len();
    });
    ProducerSemantics {
        role: Some(ProducerRole::List),
        name: Some(match &remote.reservoir {
            Some(session) => format!(
                "Resident graph · {} · {} records",
                session.model().title,
                children.len(),
            ),
            None => format!("Remote board · {} cards", children.len()),
        }),
        children,
    }
}

pub(in crate::web_tree) fn active_line(page: &TreePage) -> String {
    match page.session {
        Session::Local => format!(
            "Local Mere · {} objects",
            page.shared.canvas.borrow().graph().node_count()
        ),
        Session::Remote => page.shared.remote.borrow().label(),
    }
}

fn switch(label: &'static str, session: Session, page: &TreePage) -> Child {
    Box::new(
        button(label, move |page: &mut TreePage, _| page.show(session)).attr(
            "aria-pressed",
            if page.session == session {
                "true"
            } else {
                "false"
            },
        ),
    )
}

fn command(label: &'static str, action: fn(&mut TreePage)) -> Child {
    Box::new(button(label, move |page: &mut TreePage, _| action(page)))
}

fn draft_form(page: &TreePage, draft: &ActionDraftSemantics) -> Child {
    let mut children: Vec<Child> = vec![
        Box::new(el("h3", draft.label.clone())),
        Box::new(el("p", draft.explanation.clone()).attr("class", "tools-caption")),
    ];
    for (index, field) in draft.fields.iter().enumerate() {
        if index >= page.draft.fields.len() {
            break;
        }
        let options: Vec<String> = std::iter::once(CHOOSE.to_string())
            .chain(field.choices.iter().map(|choice| choice.label.clone()))
            .collect();
        children.push(Box::new(el(
            "label",
            (
                el("span", field.label.clone()).attr("class", "tools-caption"),
                lens(
                    move |state: &mut SelectState| {
                        let options: Vec<&str> = options.iter().map(String::as_str).collect();
                        select(state, &options)
                    },
                    move |page: &mut TreePage| &mut page.draft.fields[index],
                ),
            ),
        )));
    }
    if let Some(error) = &draft.error {
        children.push(Box::new(
            el("p", error.clone())
                .attr("class", "tools-status")
                .attr("role", "alert"),
        ));
    }
    children.push(Box::new(
        button("Submit", |page: &mut TreePage, _| page.submit())
            .attr("aria-description", draft.submit_label.clone()),
    ));
    children.push(command("Cancel", TreePage::cancel));
    Box::new(
        el("form", children)
            .attr("class", "tools-draft")
            .attr("aria-label", draft.label.clone()),
    )
}

pub(in crate::web_tree) fn section(page: &TreePage) -> Child {
    let remote = page.shared.remote.borrow();
    let mut children: Vec<Child> = vec![
        Box::new(
            el(
                "div",
                vec![
                    switch("Local Mere", Session::Local, page),
                    switch("Remote mount", Session::Remote, page),
                ],
            )
            .attr("class", "tools-switch")
            .attr("role", "group")
            .attr("aria-label", "Session"),
        ),
        Box::new(status_note("tools-active", active_line(page))),
    ];
    if remote.mounted().is_some() {
        children.push(Box::new(
            el("p", crate::web_speed::board_line(remote.board.speed()))
                .attr("class", "tools-status")
                .attr("aria-label", "Remote board speed"),
        ));
    }
    children.extend(cards::view(page, &remote));
    let actions = remote.actions();
    let actions: Vec<Child> = actions
        .into_iter()
        .enumerate()
        .map(|(index, action)| {
            let invoke = move |page: &mut TreePage, _| page.invoke(index);
            if let Some(symbol) = graphshell_host::view::guest_action_symbol(action.icon.as_ref()) {
                let image = el("img", ())
                    .attr("class", "action-symbol")
                    .attr("src", format!("action-symbol:{}", symbol.id()))
                    .attr("alt", "")
                    .attr("aria-hidden", "true");
                Box::new(
                    button_with((image, action.label), invoke)
                        .attr("aria-description", action.explanation),
                ) as Child
            } else {
                Box::new(button(action.label, invoke).attr("aria-description", action.explanation))
                    as Child
            }
        })
        .collect();
    if !actions.is_empty() {
        children.push(Box::new(
            el("div", actions)
                .attr("class", "tools-actions")
                .attr("role", "group")
                .attr("aria-label", "Remote actions"),
        ));
    }
    if let Some(draft) = remote.form().draft.as_ref().map(|draft| draft.semantics())
        && !draft.fields.is_empty()
    {
        children.push(draft_form(page, &draft));
    }
    if remote.live.is_some() {
        let mut link = vec![
            command("Disconnect", TreePage::disconnect),
            command("Reconnect", TreePage::reconnect),
        ];
        if remote.reservoir.is_none() {
            link.push(command("Nudge host", TreePage::nudge));
        }
        children.push(Box::new(
            el("div", link)
                .attr("class", "tools-link")
                .attr("role", "group")
                .attr("aria-label", "Link"),
        ));
    }
    children.push(Box::new(status_note(
        "tools-status",
        if remote.reservoir.is_some() {
            remote.status().to_owned()
        } else {
            remote.form().status.clone()
        },
    )));
    drop(remote);
    Box::new(
        el(
            "section",
            disclosure(&page.sections.remote, children, |page: &mut TreePage| {
                page.sections.remote.toggle()
            }),
        )
        .attr("class", "tools-section")
        .attr("aria-label", "Remote session"),
    )
}

pub(in crate::web_tree) fn run_command(page: &mut TreePage, command: &str) -> bool {
    match command {
        "session-local" => page.show(Session::Local),
        "session-remote" => page.show(Session::Remote),
        "remote-disconnect" => page.disconnect(),
        "remote-reconnect" => page.reconnect(),
        "remote-nudge" => page.nudge(),
        "invoke-action" if page.session == Session::Remote => page.invoke(0),
        _ => return false,
    }
    true
}
