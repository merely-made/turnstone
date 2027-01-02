use super::*;
use crate::relationship_navigation::{
    EDITABLE_RELATIONS, EditableAssertion, RelationshipEdit, relation_label,
};
use mere::profile::intern::TermId;

#[derive(Clone, Default)]
pub(super) enum RelationshipEditor {
    #[default]
    Browse,
    ChoosePredicate,
    ChooseTarget(TermId, usize),
    ChooseAssertion(usize),
    EditAssertion(EditableAssertion),
}

fn editor_button(label: &str, editor: RelationshipEditor) -> ChromeView {
    cambium::shell_control(
        label.to_string(),
        label,
        Default::default(),
        move |state: &mut ChromeState, _: PointerClick| {
            state.relationship_editor = editor.clone();
            state.menu_selected = 0;
            ChromeIntent::MenuChanged
        },
    )
}

fn apply_relation(edit: RelationshipEdit, state: &mut ChromeState) -> ChromeIntent {
    state.relationship_editor = RelationshipEditor::Browse;
    state.menu_selected = 0;
    ChromeIntent::EditRelationship(edit)
}

fn relationship_editor_rows(state: &ChromeState, page_size: usize) -> Vec<ChromeView> {
    let Some(source) = state.relationship_source else {
        return Vec::new();
    };
    let mut rows = vec![editor_button(
        "Back to relationships",
        RelationshipEditor::Browse,
    )];
    match &state.relationship_editor {
        RelationshipEditor::Browse => {
            return vec![
                editor_button("Add relation", RelationshipEditor::ChoosePredicate),
                editor_button("Edit assertions", RelationshipEditor::ChooseAssertion(0)),
            ];
        },
        RelationshipEditor::ChoosePredicate => {
            rows.extend(EDITABLE_RELATIONS.into_iter().map(|id| {
                editor_button(relation_label(id), RelationshipEditor::ChooseTarget(id, 0))
            }));
        },
        RelationshipEditor::ChooseTarget(predicate, start) => {
            let predicate = *predicate;
            let candidates: Vec<_> = state
                .documents
                .iter()
                .filter(|(id, _, _)| *id != source.member)
                .collect();
            rows.extend(relationship_picker(
                "relation targets",
                "This document has no other documents in its map",
                &candidates,
                *start,
                page_size,
                |(member, title, _)| {
                    let member = *member;
                    let name = format!("Relate to {member}");
                    relationship_choice(cambium::shell_control(
                        format!("{title}\n{member}"),
                        name,
                        Default::default(),
                        move |state: &mut ChromeState, _: PointerClick| {
                            apply_relation(
                                RelationshipEdit::Add {
                                    source,
                                    member,
                                    incoming: false,
                                    predicate,
                                },
                                state,
                            )
                        },
                    ))
                },
                move |state: &mut ChromeState, start| {
                    state.relationship_editor = RelationshipEditor::ChooseTarget(predicate, start);
                    state.menu_selected = 0;
                    ChromeIntent::MenuChanged
                },
            ));
        },
        RelationshipEditor::ChooseAssertion(start) => {
            rows.extend(relationship_picker(
                "assertions",
                "No editable assertions for this document",
                &state.editable_assertions,
                *start,
                page_size,
                |assertion| {
                    let direction = if assertion.incoming {
                        "Incoming"
                    } else {
                        "Outgoing"
                    };
                    let name = format!("Edit assertion {} for {}", assertion.id, assertion.member);
                    let title = state
                        .documents
                        .iter()
                        .find(|(id, _, _)| *id == assertion.member)
                        .map_or("Document", |(_, title, _)| title);
                    let assertion = assertion.clone();
                    relationship_choice(cambium::shell_control(
                        format!(
                            "{direction} {} · {title}\n{}",
                            relation_label(assertion.predicate),
                            assertion.id
                        ),
                        name,
                        Default::default(),
                        move |state: &mut ChromeState, _: PointerClick| {
                            state.relationship_editor =
                                RelationshipEditor::EditAssertion(assertion.clone());
                            state.menu_selected = 0;
                            ChromeIntent::MenuChanged
                        },
                    ))
                },
                |state: &mut ChromeState, start| {
                    state.relationship_editor = RelationshipEditor::ChooseAssertion(start);
                    state.menu_selected = 0;
                    ChromeIntent::MenuChanged
                },
            ));
        },
        RelationshipEditor::EditAssertion(assertion) => {
            if state.editable_assertions.contains(assertion) {
                let removing = assertion.clone();
                rows.push(cambium::shell_control(
                    "Remove assertion",
                    "Remove assertion",
                    Default::default(),
                    move |state: &mut ChromeState, _: PointerClick| {
                        apply_relation(
                            RelationshipEdit::Remove {
                                source,
                                assertion: removing.clone(),
                            },
                            state,
                        )
                    },
                ));
                rows.extend(
                    EDITABLE_RELATIONS
                        .into_iter()
                        .filter(|id| *id != assertion.predicate)
                        .map(|predicate| {
                            let assertion = assertion.clone();
                            let name = format!("Change to {}", relation_label(predicate));
                            cambium::shell_control(
                                name.clone(),
                                name,
                                Default::default(),
                                move |state: &mut ChromeState, _: PointerClick| {
                                    apply_relation(
                                        RelationshipEdit::Change {
                                            source,
                                            assertion: assertion.clone(),
                                            predicate,
                                        },
                                        state,
                                    )
                                },
                            )
                        }),
                );
            }
        },
    }
    rows
}

fn relationship_picker<T>(
    noun: &str,
    empty: &str,
    items: &[T],
    start: usize,
    page_size: usize,
    row: impl FnMut(&T) -> ChromeView,
    set_start: impl Fn(&mut ChromeState, usize) -> ChromeIntent + Clone + 'static,
) -> Vec<ChromeView> {
    if items.is_empty() {
        return vec![Box::new(el("p", empty.to_string()).attr("role", "status"))];
    }
    let page = cambium::PagedWindow::new(start, page_size, items.len());
    let mut rows = Vec::new();
    if page.is_paged() {
        for (name, enabled, target) in [
            (
                format!("Previous {noun}"),
                page.has_previous(),
                page.start.saturating_sub(page.page_size),
            ),
            (
                format!("More {noun}"),
                page.has_more(),
                page.start + page.page_size,
            ),
        ] {
            let set_start = set_start.clone();
            rows.push(cambium::shell_control(
                name.clone(),
                name,
                cambium::ShellControl {
                    disabled: !enabled,
                    ..Default::default()
                },
                move |state, _| set_start(state, target),
            ));
        }
    }
    rows.extend(items[page.start..page.end].iter().map(row));
    rows
}

fn relationship_choice(button: ChromeView) -> ChromeView {
    Box::new(el("div", button).attr("class", "chrome-relation-choice"))
}

pub(super) fn append_navigation_menu(
    state: &ChromeState,
    win: &WindowChrome,
    geometry: NavigationGeometry,
    children: &mut Vec<ChromeView>,
) {
    let NavigationGeometry {
        zoom,
        title_height,
        navigation_height,
        navigation_top,
        height,
    } = geometry;
    if let Some(menu) = state.menu {
        let caption_at_top = matches!(
            state.shellbar_placement,
            ChromePlacement::Docked(ChromeEdge::Top)
        );
        let bottom_status = if state.shellbar_visible && !caption_at_top {
            status_height(zoom)
        } else {
            0.0
        };
        let menu_space = if state.layout.toolbar_bottom {
            (navigation_top - title_height - 8.0).max(0.0)
        } else {
            (win.h - (height + 4.0) - bottom_status - 8.0).max(0.0)
        };
        let control_height = 22.0 + 6.0 * zoom;
        let detail_height = 38.0 + 6.0 * zoom;
        let picker_page_size = ((menu_space - 24.0 - 3.0 * control_height) / detail_height)
            .floor()
            .clamp(1.0, 6.0) as usize;
        children.push(Box::new(on_click(
            el::<_, ChromeState, ChromeIntent>("div", ())
                .attr("class", "chrome-menu-dismiss")
                .attr(
                    "style",
                    format!(
                        "position:absolute;left:0;top:{title_height}px;width:{}px;height:{}px;",
                        win.w,
                        (win.h - title_height).max(0.0)
                    ),
                ),
            |state: &mut ChromeState, _: PointerClick| {
                state.menu = None;
                state.relationship_editor = RelationshipEditor::Browse;
                ChromeIntent::MenuChanged
            },
        )));
        let mut rows: Vec<ChromeView> = Vec::new();
        match menu {
            ChromeMenu::History(_) => rows.extend(state.history_rows.iter().map(|stop| {
                browser_control(stop.text(), &stop.name(), Some(ChromeIntent::HistoryTo(stop.clone())))
            })),
            ChromeMenu::Activity(id, _) => {
                use crate::panes::ActivityPlacement::*;
                rows.push(browser_button("Open beside", Some(ChromeIntent::Activity(id, Beside))));
                rows.push(browser_button("Open in new window", Some(ChromeIntent::Activity(id, Window))));
            },
            ChromeMenu::Panes => {
                super::personal::pane_rows(state, &mut rows);
                rows.extend(super::tab_history_rows(state));
                let toolbar = super::toolbar::Row::new(state, win);
                rows.extend(super::personal::menu(state,toolbar.personal));
                for item in toolbar.overflow {
                    rows.push(browser_control(item.hint, item.name, item.intent));
                }
                rows.push(browser_button(
                    "Read page",
                    Some(ChromeIntent::WorkspaceMap(false)),
                ));
                rows.push(browser_button(
                    "Show Map",
                    Some(ChromeIntent::WorkspaceMap(true)),
                ));
                rows.push(menu_button(
                    state,
                    "Page connections…".into(),
                    "Browse document connections",
                    ChromeMenu::Connections,
                ));
                if state.address.is_some() && (toolbar.short_trust || toolbar.collapsed) {
                    rows.push(menu_button(
                        state,
                        "Connection report…".into(),
                        "Connection report",
                        ChromeMenu::ConnectionReport,
                    ));
                }
                for (kind, label, visible) in &state.tools {
                    rows.push(selected_button(
                        label,
                        ChromeIntent::Tool(kind.clone()),
                        *visible,
                    ));
                }
                rows.push(selected_button(
                    "Territory",
                    ChromeIntent::Territory,
                    state.territory,
                ));
                rows.push(selected_button(
                    "Activity rail",
                    ChromeIntent::Layout(crate::chrome_layout::ChromeLayout {
                        activity_rail: !state.layout.activity_rail,
                        ..state.layout
                    }),
                    state.layout.activity_rail,
                ));
                rows.push(selected_button(
                    "Tabs",
                    ChromeIntent::Layout(crate::chrome_layout::ChromeLayout {
                        document_rail: !state.layout.document_rail,
                        ..state.layout
                    }),
                    state.layout.document_rail,
                ));
                rows.push(browser_button("Fit graph", Some(ChromeIntent::FitGraph)));
                if let Some(target) = state.map_detail {
                    let default = if target.default { "adaptive" } else { "full" };
                    for (label, choice) in [
                        (format!("Map detail: default ({default})"), None),
                        ("Map detail: full".to_owned(), Some(false)),
                        ("Map detail: adaptive".to_owned(), Some(true)),
                    ] {
                        rows.push(selected_button(
                            label,
                            ChromeIntent::MapDetail(target, choice),
                            target.choice == choice,
                        ));
                    }
                }
                rows.push(browser_control(
                    "Preview lower scope",
                    "Preview lower scope",
                    state
                        .peek_below
                        .clone()
                        .map(|t| ChromeIntent::FocusCard(crate::focus_card::Command::Peek(t))),
                ));
                rows.push(browser_control(
                    "Preview reading layout",
                    "Preview reading layout",
                    state
                        .peek_forme
                        .clone()
                        .map(|t| ChromeIntent::FocusCard(crate::focus_card::Command::Peek(t))),
                ));
                rows.push(browser_control(
                    "Peek selection",
                    "Peek selection",
                    state
                        .peek_selected
                        .clone()
                        .map(|t| ChromeIntent::FocusCard(crate::focus_card::Command::Peek(t))),
                ));
                rows.push(menu_button(
                    state,
                    "Pages in this map…".into(),
                    "Pages in this map",
                    ChromeMenu::Documents,
                ));
                rows.push(browser_button(
                    "All commands…",
                    Some(ChromeIntent::AllPanes),
                ));
                for (label, bottom) in [("Toolbar at top", false), ("Toolbar at bottom", true)] {
                    let layout = crate::chrome_layout::ChromeLayout {
                        toolbar_bottom: bottom,
                        ..state.layout
                    };
                    rows.push(selected_button(
                        label,
                        ChromeIntent::Layout(layout),
                        state.layout.toolbar_bottom == bottom,
                    ));
                }
                for (label, edge) in [
                    ("Tabs at top", crate::chrome_layout::TabEdge::Top),
                    ("Tabs at bottom", crate::chrome_layout::TabEdge::Bottom),
                    ("Tabs at left", crate::chrome_layout::TabEdge::Left),
                    ("Tabs at right", crate::chrome_layout::TabEdge::Right),
                ] {
                    let layout = crate::chrome_layout::ChromeLayout {
                        document_tabs: edge,
                        ..state.layout
                    };
                    rows.push(selected_button(
                        label,
                        ChromeIntent::Layout(layout),
                        state.layout.document_tabs == edge,
                    ));
                }
                if cfg!(not(target_os = "macos")) {
                    for icons in crate::chrome_layout::WindowButtonIcons::ALL {
                        let layout = crate::chrome_layout::ChromeLayout {
                            window_button_icons: icons,
                            ..state.layout
                        };
                        rows.push(selected_button(
                            icons.label(),
                            ChromeIntent::Layout(layout),
                            state.layout.window_button_icons == icons,
                        ));
                    }
                }
            },
            ChromeMenu::Connections
                if !matches!(state.relationship_editor, RelationshipEditor::Browse) =>
            {
                rows.extend(relationship_editor_rows(state, picker_page_size));
            },
            ChromeMenu::Connections => {
                rows.push(browser_button(
                    "Reveal this page in Map",
                    state.focused_node.map(ChromeIntent::RevealMember),
                ));
                rows.push(browser_button(
                    "Explore resource neighborhood",
                    Some(ChromeIntent::ResourceNeighborhood),
                ));
                rows.push(browser_button(
                    crate::connection_answer::ASK,
                    state.relationship_source.map(super::connection_card::question),
                ));
                rows.extend(relationship_editor_rows(state, picker_page_size));
                rows.extend(cambium::shell_paged_list(
                    incipit::navigation::RELATIONSHIPS_NOUN,
                    incipit::navigation::NO_RELATIONSHIPS,
                    &state.connections,
                    state.relationships_start,
                    incipit::navigation::RELATIONSHIPS_PAGE_SIZE,
                    |row| {
                        let target = state
                            .relation_targets
                            .iter()
                            .find(|(key, _)| *key == row.target)
                            .map(|(_, t)| t.clone());
                        cambium::shell_navigation_item(
                            row.title.clone(),
                            incipit::navigation::relationship_detail(row),
                            Default::default(),
                            move |_: &mut ChromeState, _| {
                                target
                                    .clone()
                                    .map(|t| {
                                        ChromeIntent::FocusCard(crate::focus_card::Command::Peek(t))
                                    })
                                    .unwrap_or(ChromeIntent::MenuChanged)
                            },
                        )
                    },
                    |state: &mut ChromeState, start| {
                        state.relationships_start = start;
                        state.menu_selected = 0;
                        ChromeIntent::MenuChanged
                    },
                ));
            },
            ChromeMenu::ConnectionReport => rows.extend(super::connection_report::rows(state)),
            ChromeMenu::Documents => {
                rows.push(browser_button(
                    "Reveal current page in Map",
                    state.focused_node.map(ChromeIntent::RevealMember),
                ));
                rows.extend(cambium::shell_paged_list(
                    "documents",
                    "Enter an address to add to this map",
                    &state.documents,
                    state.documents_start,
                    8,
                    |(member, label, arranged)| {
                        selected_button(
                            format!("{label}{}", if *arranged { " · in Read" } else { "" }),
                            ChromeIntent::ReadMember(*member),
                            state.focused_node == Some(*member),
                        )
                    },
                    |state: &mut ChromeState, start| {
                        state.documents_start = start;
                        state.menu_selected = 0;
                        ChromeIntent::MenuChanged
                    },
                ));
            },
        }
        let cap = if menu == ChromeMenu::Panes { 420.0 } else { 360.0 };
        let width = (win.w - 16.0).clamp(0.0, cap);
        let row_count = if menu == ChromeMenu::Panes {
            rows.len().div_ceil(2)
        } else {
            rows.len()
        };
        let (top, max_height) = if state.layout.toolbar_bottom {
            let estimated = if menu == ChromeMenu::Connections {
                row_count as f32 * (detail_height + 4.0) + 28.0
            } else {
                row_count as f32 * (control_height + 4.0) + 28.0
            }
            .min(menu_space);
            let top = (navigation_top - estimated - 4.0).max(title_height);
            (top, (navigation_top - top - 4.0).max(0.0))
        } else {
            (height + 4.0, menu_space)
        };
        let right = (win.w - width - 8.0).max(0.0);
        let (left, top) = if let ChromeMenu::Activity(_, y) = menu {
            let left = cambium::ShellMetrics::ACTIVITY_RAIL_WIDTH * zoom;
            let bottom = (win.h - bottom_status - 116.0 * zoom).max(title_height);
            (left.min(right), (y as f32).clamp(title_height, bottom))
        } else {
            (if matches!(menu, ChromeMenu::History(_)) { right.min(8.0) } else { right }, top)
        };
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                Box::new(
                    el::<_, ChromeState, ChromeIntent>("div", row)
                        .attr("class", "chrome-menu-entry")
                        .attr(
                            "data-menu-focus",
                            if index == state.menu_selected {
                                "true"
                            } else {
                                "false"
                            },
                        ),
                ) as ChromeView
            })
            .collect::<Vec<_>>();
        let popup = cambium::shell_popup(
            match menu {
                ChromeMenu::History(direction) => direction.heading(),
                ChromeMenu::Activity(..) => "Place activity",
                ChromeMenu::Panes => "Panes and layout",
                ChromeMenu::Connections => "Page connections",
                ChromeMenu::ConnectionReport => "Connection report",
                ChromeMenu::Documents => "Pages in this map",
            },
            rows,
        );
        children.push(Box::new(
                el::<_, ChromeState, ChromeIntent>("div", popup)
                    .attr(
                        "class",
                        if menu == ChromeMenu::Panes {
                            "chrome-menu chrome-panes-menu"
                        } else if menu == ChromeMenu::Connections {
                            "chrome-menu chrome-relations-menu"
                        } else {
                            "chrome-menu"
                        },
                    )
                    .attr(
                        "style",
                        format!(
                            "position:absolute;transform:translate({}px,{top}px);width:{width}px;max-height:{max_height}px;box-sizing:border-box;overflow-y:auto;",
                            left
                        ),
                    ),
            ));
    }
}
