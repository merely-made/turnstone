use cambium::{AnyView, GenetCtx, GenetElement, OptionalAction, PointerClick, button, el};
use pandect::HistorySessions;

use super::{
    DrawnTrail, EffectiveHistoryConfig, HistoryPageAction, HistoryPageModel, RecurringRow,
    UnfinishedRow, UnfinishedTarget,
};

type HpView<S, A> = Box<dyn AnyView<S, A, GenetCtx, GenetElement>>;

struct Builder<F> {
    focused: Option<usize>,
    next_index: usize,
    dispatch: F,
}

impl<F> Builder<F> {
    fn next_focus(&mut self) -> bool {
        let idx = self.next_index;
        self.next_index += 1;
        self.focused == Some(idx)
    }
}

fn action_button<S, A, OA, F>(
    builder: &mut Builder<F>,
    label: impl Into<String>,
    class: &str,
    pressed: Option<bool>,
    tag: Option<(&'static str, String)>,
    action: HistoryPageAction,
) -> HpView<S, A>
where
    S: 'static,
    A: 'static,
    OA: OptionalAction<A> + 'static,
    F: Fn(&mut S, HistoryPageAction) -> OA + Clone + 'static,
{
    let is_focused = builder.next_focus();
    let dispatch = builder.dispatch.clone();
    let mut btn = button(label.into(), move |state: &mut S, _: PointerClick| {
        dispatch(state, action.clone())
    })
    .attr("class", class);
    if is_focused {
        btn = btn.attr("data-history-focus", "true");
    }
    if let Some(on) = pressed {
        btn = btn.attr("aria-pressed", if on { "true" } else { "false" });
    }
    if let Some((attr, val)) = tag {
        btn = btn.attr(attr, val);
    }
    Box::new(btn)
}

pub(crate) fn view<S, A, OA, F>(
    model: &HistoryPageModel,
    config: &EffectiveHistoryConfig,
    focused_control: Option<usize>,
    loading: bool,
    dispatch: F,
) -> HpView<S, A>
where
    S: 'static,
    A: 'static,
    OA: OptionalAction<A> + 'static,
    F: Fn(&mut S, HistoryPageAction) -> OA + Clone + 'static,
{
    if config.all_sections_off() {
        return Box::new(
            el::<_, S, A>("div", ())
                .attr("class", "history-page history-page-blank")
                .attr("role", "region")
                .attr("aria-label", "History page"),
        );
    }

    let mut builder = Builder {
        focused: focused_control,
        next_index: 0,
        dispatch,
    };

    let all_active = config.sessions == HistorySessions::All;
    let all_btn = action_button(
        &mut builder,
        "All sessions",
        "setting-apply pack-switch history-scope-btn",
        Some(all_active),
        Some(("data-history-scope", "all".into())),
        HistoryPageAction::SetSessions(HistorySessions::All),
    );
    let current_btn = action_button(
        &mut builder,
        "This session",
        "setting-apply pack-switch history-scope-btn",
        Some(!all_active),
        Some(("data-history-scope", "current".into())),
        HistoryPageAction::SetSessions(HistorySessions::Current),
    );
    let scope_group = el::<_, S, A>("div", vec![all_btn, current_btn])
        .attr("class", "history-scope-group")
        .attr("role", "group")
        .attr("aria-label", "Sessions shown");

    let mut header_items: Vec<HpView<S, A>> = vec![Box::new(scope_group)];
    if let Some(notice) = model.unreadable_notice() {
        header_items.push(Box::new(
            el::<_, S, A>("div", notice)
                .attr("class", "status-line history-unreadable")
                .attr("role", "status"),
        ));
    } else if loading && !model.has_shown_rows(config) {
        header_items.push(Box::new(
            el::<_, S, A>("div", "Reading history…")
                .attr("class", "status-line")
                .attr("role", "status"),
        ));
    }

    let mut sections: Vec<HpView<S, A>> = vec![Box::new(
        el::<_, S, A>("div", header_items).attr("class", "history-header"),
    )];

    if config.last_trail {
        sections.push(render_trail_section(&mut builder, model.last_trail.as_ref()));
    }
    if config.unfinished {
        sections.push(render_unfinished_section(&mut builder, &model.unfinished));
    }
    if config.keep_coming_back {
        sections.push(render_recurring_section(
            &mut builder,
            &model.keep_coming_back,
        ));
    }

    Box::new(
        el::<_, S, A>("div", sections)
            .attr(
                "class",
                if config.address_bar {
                    "history-page history-page-with-address"
                } else {
                    "history-page"
                },
            )
            .attr("role", "region")
            .attr("aria-label", "History page"),
    )
}

fn render_trail_section<S, A, OA, F>(
    builder: &mut Builder<F>,
    trail: Option<&DrawnTrail>,
) -> HpView<S, A>
where
    S: 'static,
    A: 'static,
    OA: OptionalAction<A> + 'static,
    F: Fn(&mut S, HistoryPageAction) -> OA + Clone + 'static,
{
    let mut children: Vec<HpView<S, A>> = Vec::new();
    let mut title_bar: Vec<HpView<S, A>> = vec![Box::new(
        el::<_, S, A>("div", "Last trail").attr("class", "list-section-title"),
    )];
    if let Some(trail) = trail
        && let Some((session, name)) = &trail.foreign_session
    {
        title_bar.push(Box::new(
            el::<_, S, A>("div", name.clone()).attr("class", "history-row-meta"),
        ));
        title_bar.push(action_button(
            builder,
            "Open that session",
            "setting-apply history-secondary-btn",
            None,
            Some(("data-history-open-session", session.as_uuid().to_string())),
            HistoryPageAction::OpenSession(*session),
        ));
    }
    children.push(Box::new(
        el::<_, S, A>("div", title_bar).attr("class", "history-section-head"),
    ));

    match trail {
        Some(trail) if !trail.columns.is_empty() => {
            if trail.hidden_earlier > 0 {
                let text = if trail.hidden_earlier == 1 {
                    "1 earlier page hidden".to_owned()
                } else {
                    format!("{} earlier pages hidden", trail.hidden_earlier)
                };
                children.push(Box::new(
                    el::<_, S, A>("div", text).attr("class", "history-trail-hidden"),
                ));
            }
            let mut cols: Vec<HpView<S, A>> = Vec::with_capacity(trail.columns.len());
            for (col_idx, col) in trail.columns.iter().enumerate() {
                let mut cards: Vec<HpView<S, A>> = Vec::with_capacity(col.len());
                for node in col {
                    let prefix = if col_idx > 0 { "→ " } else { "" };
                    let badge = if node.is_current { " · Current" } else { "" };
                    let label = format!("{prefix}{} ({}{badge})", node.title, node.site);
                    let class = if node.is_current {
                        "setting-apply history-trail-node history-trail-current"
                    } else {
                        "setting-apply history-trail-node"
                    };
                    cards.push(action_button(
                        builder,
                        label,
                        class,
                        None,
                        Some(("data-history-trail-url", node.url.clone())),
                        HistoryPageAction::OpenAddress(node.url.clone()),
                    ));
                }
                cols.push(Box::new(
                    el::<_, S, A>("div", cards).attr("class", "history-trail-col"),
                ));
            }
            children.push(Box::new(
                el::<_, S, A>("div", cols)
                    .attr("class", "graph-canvas-swatch history-trail-graph")
                    .attr("aria-hidden", "true"),
            ));

            let sr_items: Vec<HpView<S, A>> = trail
                .visit_order
                .iter()
                .map(|entry| -> HpView<S, A> {
                    let summary = entry.accessible_label();
                    Box::new(
                        el::<_, S, A>("div", summary.clone())
                            .attr("class", "history-sr-item")
                            .attr("role", "listitem")
                            .attr("aria-label", summary),
                    )
                })
                .collect();
            children.push(Box::new(
                el::<_, S, A>("div", sr_items)
                    .attr("class", "history-sr-list")
                    .attr("role", "list")
                    .attr("aria-label", "Last trail visits"),
            ));
        },
        _ => {
            children.push(Box::new(
                el::<_, S, A>("div", "Pages you visit form a trail here.")
                    .attr("class", "pane-empty"),
            ));
        },
    }

    Box::new(
        el::<_, S, A>("div", children)
            .attr("class", "history-section")
            .attr("data-history-section", "last-trail"),
    )
}

fn render_unfinished_section<S, A, OA, F>(
    builder: &mut Builder<F>,
    rows: &[UnfinishedRow],
) -> HpView<S, A>
where
    S: 'static,
    A: 'static,
    OA: OptionalAction<A> + 'static,
    F: Fn(&mut S, HistoryPageAction) -> OA + Clone + 'static,
{
    let mut children: Vec<HpView<S, A>> = vec![Box::new(
        el::<_, S, A>("div", "Unfinished").attr("class", "list-section-title"),
    )];
    if rows.is_empty() {
        children.push(Box::new(
            el::<_, S, A>(
                "div",
                "Pages you leave partway in the reader or built-in HTML view appear here.",
            )
            .attr("class", "pane-empty"),
        ));
    } else {
        let mut list: Vec<HpView<S, A>> = Vec::with_capacity(rows.len());
        for row in rows {
            let meta = match &row.foreign_session {
                Some(session_name) => format!("{} · {}% · {session_name}", row.site, row.percent),
                None => format!("{} · {}%", row.site, row.percent),
            };
            let label = format!("{} — {meta}", row.title);
            let mut row_items: Vec<HpView<S, A>> = vec![
                action_button(
                    builder,
                    label,
                    "setting-apply history-row-open",
                    None,
                    Some(("data-history-unfinished", row.url.clone())),
                    HistoryPageAction::OpenUnfinished(UnfinishedTarget {
                        session: row.session,
                        member: row.member,
                        url: row.url.clone(),
                        anchor: row.anchor.clone(),
                        scroll_y: row.scroll_y,
                    }),
                ),
                action_button(
                    builder,
                    "Done",
                    "setting-apply history-secondary-btn history-done-btn",
                    None,
                    Some(("data-history-done", row.url.clone())),
                    HistoryPageAction::MarkDone {
                        session: row.session,
                        member: row.member,
                    },
                ),
            ];
            if row.foreign_session.is_some() {
                row_items.push(action_button(
                    builder,
                    "Open that session",
                    "setting-apply history-secondary-btn",
                    None,
                    Some((
                        "data-history-open-session",
                        row.session.as_uuid().to_string(),
                    )),
                    HistoryPageAction::OpenSession(row.session),
                ));
            }
            list.push(Box::new(
                el::<_, S, A>("div", row_items)
                    .attr("class", "history-row")
                    .attr("role", "listitem"),
            ));
        }
        children.push(Box::new(
            el::<_, S, A>("div", list)
                .attr("class", "history-list")
                .attr("role", "list")
                .attr("aria-label", "Unfinished pages"),
        ));
    }
    Box::new(
        el::<_, S, A>("div", children)
            .attr("class", "history-section")
            .attr("data-history-section", "unfinished"),
    )
}

fn render_recurring_section<S, A, OA, F>(
    builder: &mut Builder<F>,
    rows: &[RecurringRow],
) -> HpView<S, A>
where
    S: 'static,
    A: 'static,
    OA: OptionalAction<A> + 'static,
    F: Fn(&mut S, HistoryPageAction) -> OA + Clone + 'static,
{
    let mut children: Vec<HpView<S, A>> = vec![Box::new(
        el::<_, S, A>("div", "Keep coming back to").attr("class", "list-section-title"),
    )];
    if rows.is_empty() {
        children.push(Box::new(
            el::<_, S, A>("div", "Pages you return to appear here.").attr("class", "pane-empty"),
        ));
    } else {
        let mut list: Vec<HpView<S, A>> = Vec::with_capacity(rows.len());
        for row in rows {
            let meta = match &row.foreign_session {
                Some((_, session_name)) => format!("{} · {session_name}", row.site),
                None => row.site.clone(),
            };
            let label = format!("{} — {meta}", row.title);
            let mut row_items: Vec<HpView<S, A>> = vec![action_button(
                builder,
                label,
                "setting-apply history-row-open",
                None,
                Some(("data-history-row", row.url.clone())),
                HistoryPageAction::OpenAddress(row.url.clone()),
            )];
            if let Some((session, _)) = &row.foreign_session {
                row_items.push(action_button(
                    builder,
                    "Open that session",
                    "setting-apply history-secondary-btn",
                    None,
                    Some(("data-history-open-session", session.as_uuid().to_string())),
                    HistoryPageAction::OpenSession(*session),
                ));
            }
            list.push(Box::new(
                el::<_, S, A>("div", row_items)
                    .attr("class", "history-row")
                    .attr("role", "listitem"),
            ));
        }
        children.push(Box::new(
            el::<_, S, A>("div", list)
                .attr("class", "history-list")
                .attr("role", "list")
                .attr("aria-label", "Keep coming back to"),
        ));
    }
    Box::new(
        el::<_, S, A>("div", children)
            .attr("class", "history-section")
            .attr("data-history-section", "keep-coming-back"),
    )
}
