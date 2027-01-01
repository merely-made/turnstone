use super::*;

pub(super) fn append_window_navigation(
    state: &ChromeState,
    win: &WindowChrome,
    slot: usize,
    children: &mut Vec<ChromeView>,
) {
    let zoom = state.zoom;

    let navigation_height = navigation_height(state.zoom);
    let status_height = status_height(state.zoom);
    let caption_at_top = matches!(
        state.shellbar_placement,
        ChromePlacement::Docked(ChromeEdge::Top)
    );
    let title_height = navigation_height.max(win.titlebar_insets.height);
    let merged = win.primary && state.shellbar_visible && !state.layout.toolbar_bottom;
    let navigation_top = if state.layout.toolbar_bottom {
        (win.h - navigation_height).max(title_height)
    } else {
        0.0
    };

    if win.primary && state.shellbar_visible {
        let row = toolbar::Row::new(state, win);
        let wide = cambium::ShellDensity::for_width(row.width, zoom) == cambium::ShellDensity::Wide;
        let height = if merged { title_height } else { navigation_height };
        let leading_controls = super::personal::navigation(state);
        let field: Option<ChromeView> = if row.collapsed {
            Some(super::address_pill::compact_address(state))
        } else if state.inline_address {
            Some(Box::new(on_click(
                el::<_, ChromeState, ChromeIntent>(
                    "div",
                    caret_field_children::<ChromeState, ChromeIntent>(
                        &state.omnibar_input,
                        &state.omnibar_selection,
                    ),
                )
                .attr("class", "browser-status omni-input")
                .attr(INLINE_ADDRESS_ATTR, "true")
                .attr("role", "combobox")
                .attr("aria-label", "Address or search this map")
                .attr("aria-expanded", "true"),
                |_: &mut ChromeState, _: PointerClick| ChromeIntent::MenuChanged,
            )))
        } else {
            state
                .address
                .as_deref()
                .map(|address| {
                    let pill = address_pill(address, state.trust, row.short_trust);
                    if row.short_trust {
                        pill
                    } else {
                        super::address_pill::with_report(state, pill)
                    }
                })
        };
        let crumbs = state
            .scope_crumbs
            .iter()
            .filter(|crumb| wide || crumb.current)
            .cloned()
            .collect();
        let field = if state.inline_address && state.trust.is_some_and(|mark| mark.warns()) {
            Some(Box::new(el("div", (
                el("span", "!").attr("class", "address-trust-warn")
                    .attr("aria-label", "Not encrypted").attr("title", "Not encrypted"),
                field,
            )).attr("class", "address-edit-warning")) as ChromeView)
        } else {
            field
        };
        let location =
            cambium::scope_navigation::scope_location(crumbs, field, scope_chrome_intent);
        let mut controls = super::personal::buttons(state,row.personal);
        controls.extend(row.commands.into_iter().map(|item| item.button(state)));
        children.push(Box::new(el::<_, ChromeState, ChromeIntent>("div",
            cambium::shell_toolbar("Map navigation", leading_controls, location, controls))
            .attr("class", if state.fetching { "browser-strip browser-loading" } else { "browser-strip" })
            .attr("data-dock", if merged { "top" } else { "bottom" })
            .attr("style", format!("transform:translate({}px,{navigation_top}px);width:{}px;height:{height}px;--app-region:{};",
                row.left, row.width, if merged { "drag" } else { "no-drag" }))));

        let top_status = matches!(
            state.shellbar_placement,
            ChromePlacement::Docked(ChromeEdge::Top)
        );
        let rail_top = title_height + if top_status { status_height } else { 0.0 };
        let rail_bottom = if top_status { 0.0 } else { status_height }
            + if state.layout.toolbar_bottom {
                navigation_height
            } else {
                0.0
            };
        let rail_height = (win.h - rail_top - rail_bottom).max(0.0);
        let rail_width = if state.layout.activity_rail {
            cambium::ShellMetrics::ACTIVITY_RAIL_WIDTH * zoom
        } else {
            0.0
        };
        if state.layout.activity_rail {
            use crate::panes::{ActivityPlacement, RailCommand, RailGroup, activity_entries};
            let mut projections = Vec::new();
            let mut tools = Vec::new();
            let mut utilities = Vec::new();
            for entry in activity_entries(&state.project) {
                let (intent, pressed) = match entry.command {
                    RailCommand::Pane(id) => (
                        ChromeIntent::Activity(id.into(), ActivityPlacement::Base),
                        Some(
                            state
                                .base_activity
                                .as_ref()
                                .is_some_and(|pane| pane.as_str() == id),
                        ),
                    ),
                    RailCommand::Search => (ChromeIntent::Address, None),
                    RailCommand::Fit => (ChromeIntent::FitGraph, None),
                    RailCommand::Tabs => (
                        ChromeIntent::Layout(crate::chrome_layout::ChromeLayout {
                            document_rail: !state.layout.document_rail,
                            ..state.layout
                        }),
                        Some(state.layout.document_rail),
                    ),
                };
                let group = match entry.group {
                    RailGroup::Stage => &mut projections,
                    RailGroup::Tools => &mut tools,
                    RailGroup::Footer => &mut utilities,
                };
                group.push(activity_button(
                    entry.mark,
                    entry.label,
                    entry.name,
                    intent,
                    pressed,
                ));
            }
            if crate::controls::places::admitted(&state.project) {
                for (role, name) in state.personal.pinned() {
                    let selected = state
                        .base_activity
                        .as_ref()
                        .is_some_and(|id| id.as_str() == role.key());
                    tools.push(activity_button(
                        "▤",
                        &name,
                        &name,
                        ChromeIntent::Activity(role, ActivityPlacement::Base),
                        Some(selected),
                    ));
                }
            }
            children.push(Box::new(el("div", cambium::shell_activity_rail(projections, tools, utilities))
            .attr("class", "turnstone-activity-rail")
            .attr("style", format!("position:absolute;left:0px;top:{rail_top}px;width:{rail_width}px;height:{rail_height}px;--shell-rail-width:{rail_width}px;--shell-activity-size:{}px;--shell-activity-mark-size:{}px;--shell-activity-caption-size:{}px;", 46.0*zoom,18.0*zoom,10.0*zoom))));
        }
        if state.layout.document_rail {
            let groups = if state.reading_stacks.is_empty() {
                vec![(
                    "Tiles".into(),
                    vec![browser_button("No tiles", None)],
                )]
            } else {
                state
                    .reading_stacks
                    .iter()
                    .enumerate()
                    .map(|(i, stack)| {
                        (
                            format!("Tile {}", i + 1),
                            stack
                                .iter()
                                .map(|(member, title, active)| {
                                    selected_button(
                                        title,
                                        ChromeIntent::ActivateView(*member),
                                        *active,
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect()
            };
            let width = cambium::ShellMetrics::DOCUMENT_NAV_WIDTH * zoom;
            children.push(Box::new(el("div", cambium::shell_document_rail(groups))
                .attr("class", "turnstone-reading-tabs")
                .attr("style", format!("position:absolute;left:{rail_width}px;top:{rail_top}px;width:{width}px;height:{rail_height}px;--shell-document-width:{width}px;"))));
        }

        if let Some(cue) = state.activity_cue {
            let s = win.scale;
            children.push(Box::new(el("div",())
                .attr("class","forme-drop-cue")
                .attr("aria-hidden","true")
                .attr("style",format!("position:absolute;left:{}px;top:{}px;width:{}px;height:{}px;pointer-events:none;box-sizing:border-box;border:2px dashed var(--tabard-color-accent);background:rgba(85,145,205,0.14);",cue.x/s,cue.y/s,cue.w/s,cue.h/s))));
        }
        append_navigation_menu(
            state,
            win,
            NavigationGeometry {
                zoom,
                title_height,
                navigation_height,
                navigation_top,
                height,
            },
            children,
        );

        if context_cards_visible(state) {
            let width = (360.0 * zoom).min((win.w - 24.0).max(0.0));
            let cards = state
                .connection
                .view(width)
                .into_iter()
                .chain(state.focus_cards.iter()
                .map(|card| {
                    let related = card
                        .related
                        .iter()
                        .filter(|_| card.swatch.is_none() && card.forme.is_none())
                        .map(|(target, title, detail)| {
                            let target = target.clone();
                            cambium::shell_navigation_item(
                                title.clone(),
                                detail.clone(),
                                Default::default(),
                                move |_: &mut ChromeState, _| {
                                    ChromeIntent::FocusCard(crate::focus_card::Command::Peek(
                                        target.clone(),
                                    ))
                                },
                            )
                        })
                        .collect();
                    let target = card.target.clone();
                    let body: ChromeView = if let Some(swatch) = &card.forme {
                        let targets = card.related.clone();
                        cambium::forme_swatch(swatch, move |_: &mut ChromeState, member| {
                            targets
                                .iter()
                                .find(|(t, _, _)| t.member == Some(member))
                                .map(|(t, _, _)| {
                                    ChromeIntent::FocusCard(crate::focus_card::Command::Read(
                                        t.clone(),
                                    ))
                                })
                                .unwrap_or(ChromeIntent::MenuChanged)
                        })
                    } else if let Some(swatch) = &card.swatch {
                        let targets = card.related.clone();
                        Box::new(cambium::graph_canvas_swatch(
                            swatch,
                            move |_: &mut ChromeState, member| {
                                targets
                                    .iter()
                                    .find(|(t, _, _)| t.member == Some(member))
                                    .map(|(t, _, _)| {
                                        ChromeIntent::FocusCard(crate::focus_card::Command::Peek(
                                            t.clone(),
                                        ))
                                    })
                                    .unwrap_or(ChromeIntent::MenuChanged)
                            },
                            |_: &mut ChromeState, _| {},
                            |_: &mut ChromeState| ChromeIntent::MenuChanged,
                        ))
                    } else {
                        Box::new(el(
                            "div",
                            card.info
                                .excerpt
                                .clone()
                                .map(|text| el("p", text).attr("class", "focus-card-excerpt")),
                        ))
                    };
                    cambium::focus_card_with_body(
                        card.info.clone(),
                        card.kept,
                        body,
                        related,
                        move |_: &mut ChromeState, command| {
                            use crate::focus_card::Command as F;
                            use cambium::FocusCardCommand as C;
                            ChromeIntent::FocusCard(match command {
                                C::KeepOpen => F::Keep(target.clone()),
                                C::Close => F::Close(target.clone()),
                                C::Primary => F::Read(target.clone()),
                                C::Secondary => F::Map(target.clone()),
                            })
                        },
                    )
                }))
                .collect::<Vec<_>>();
            children.push(Box::new(on_click(el::<_,ChromeState,ChromeIntent>("div",cards)
                .attr("class","focus-card-deck chrome-focus-cards")
                .attr("style",format!("position:absolute;transform:translate({}px,{}px);width:{width}px;max-height:{}px;overflow-y:auto;",(win.w-width-12.0).max(0.0),title_height+12.0,(win.h-title_height-status_height-24.0).max(0.0))), |_: &mut ChromeState,_|ChromeIntent::MenuChanged)));
        }
    }
}
