use super::*;

pub fn palette_actions() -> Vec<(String, Action)> {
    let mut actions = vec![
        (
            "Open workflows",
            Action::Activity(
                crate::controls::places::WORKFLOWS.into(),
                crate::panes::ActivityPlacement::Base,
            ),
        ),
        (
            "Personal panes",
            Action::Activity(
                crate::controls::places::PICKER.into(),
                crate::panes::ActivityPlacement::Base,
            ),
        ),
        shared(Action::NavBack),
        shared(Action::NavForward),
        ("Back history",Action::HistoryMenu(false)),
        ("Forward history",Action::HistoryMenu(true)),
        ("Customize buttons and panes",Action::CustomizeControls(String::new())),
        ("Previous page in this tab", Action::TabHistory(false)),
        ("Next page in this tab", Action::TabHistory(true)),
        shared(Action::Reload),
        shared(Action::Stop),
        (
            "Subscribe to feed: every minute",
            Action::SubscribeFocusedFeed {
                period: servitor::Period::Minute,
            },
        ),
        (
            "Subscribe to feed: hourly",
            Action::SubscribeFocusedFeed {
                period: servitor::Period::Hour,
            },
        ),
        (
            "Subscribe to feed: daily",
            Action::SubscribeFocusedFeed {
                period: servitor::Period::Day,
            },
        ),
        ("Unsubscribe from feed", Action::UnsubscribeFocusedFeed),
        ("Refresh feeds", Action::RefreshFeeds),
        ("Mark feed entry read", Action::MarkFocusedFeedEntryRead),
        ("Reseed layout", Action::ReseedLayout),
        shared(Action::ResetToSeed),
        shared(Action::SetSeed),
        shared(Action::RestoreRecipeSeed),
        shared(Action::ToggleForegroundPin),
        shared(Action::DismissRetained),
        shared(Action::GrowTiles),
        shared(Action::ShrinkTiles),
        shared(Action::ToggleTerritory),
        shared(Action::FitView),
        shared(Action::FoldSelection),
        shared(Action::ExpandFold),
        ("Expand all folds", Action::ExpandAllFolds),
        ("Undo fold", Action::UndoFold),
        ("Redo fold", Action::RedoFold),
        ("Layout: Force-directed", Action::SetLayoutStrategy(None)),
        ("Toggle isometric view", Action::ToggleIsometric),
        ("Toggle height-by-degree", Action::ToggleHeightByDegree),
        ("Toggle size-by-recency", Action::ToggleSizeByRecency),
        shared(Action::TogglePhysics),
        ("Orbit left", Action::OrbitBy(-0.15)),
        ("Orbit right", Action::OrbitBy(0.15)),
        ("Toggle live content", Action::ToggleNodeContent),
        ("Import clip package", Action::ChooseClipPackageFile),
        ("Share newest signed clip", Action::ShareSignedClip),
        ("Share a signed folder", Action::ShareSignedFolder),
        ("Share newest signed clip with people", Action::People(PeopleCommand::ShareClip)),
        ("Share a signed folder with people", Action::People(PeopleCommand::ShareFolder)),
        ("Share a live graph invitation", Action::People(PeopleCommand::ShareInvitation)),
        ("Join live graph", Action::People(PeopleCommand::JoinGraph)),
        ("Save my key card", Action::People(PeopleCommand::SaveMyCard)),
        ("Add someone's key card", Action::People(PeopleCommand::AddCard)),
        shared(Action::SaveSession),
        (
            "Open document",
            Action::ChooseKnotDocumentFile { read_only: false },
        ),
        (
            "Open document read-only",
            Action::ChooseKnotDocumentFile { read_only: true },
        ),
        ("Search saved sources", Action::SearchSavedSources),
        ("Ask saved sources", Action::OpenAnswers),
        ("New research note", Action::NewResearchNote),
        #[cfg(feature = "authoring")]
        shared(Action::ClipToNotebook { choose: false }),
        #[cfg(feature = "authoring")]
        shared(Action::ClipToNotebook { choose: true }),
        #[cfg(feature = "authoring")]
        shared(Action::ClipAndLink),
        ("Open research note", Action::OpenResearchNote),
        #[cfg(feature = "audio")]
        (
            "Open Hocket",
            Action::SummonContributedPane {
                kind: PaneKindId::new(crate::panes::kind::HOCKET),
                source: crate::panes::PaneSource::Fixed(crate::panes::SourceRef::Application),
            },
        ),
        (
            "Open Personae",
            Action::SummonContributedPane {
                kind: PaneKindId::new(crate::personae_surface::PANE_KIND),
                source: crate::personae_surface::source(),
            },
        ),
        (
            "Open zoom dial",
            Action::SummonContributedPane {
                kind: PaneKindId::new(crate::zoom_dial::PANE_KIND),
                source: crate::zoom_dial::source(),
            },
        ),
        (
            "Open Meres and joint tools",
            Action::SummonContributedPane {
                kind: PaneKindId::new(crate::personal_meres::PANE_KIND),
                source: crate::personal_meres::source(),
            },
        ),
        (
            "Open resident graph",
            Action::OpenResidentGraphPrompt,
        ),
        #[cfg(feature = "sky")]
        (
            "Open Sky reference",
            Action::SummonContributedPane {
                kind: PaneKindId::new(crate::sky_surface::PANE_KIND),
                source: crate::sky_surface::boston_eclipse_reference_source(),
            },
        ),
    ];
    actions.extend(
        crate::panes::builtin_palette_entries()
            .into_iter()
            .map(|(label, kind)| {
                let action = Action::SummonPane(kind);
                (shared_label(&action).unwrap_or(label), action)
            }),
    );
    actions.extend([
        ("Edit themes", Action::OpenThemeWorkshop),
        ("Evidence brief workshop", Action::OpenAlembicWorkshop),
        ("New window", Action::NewWindow),
        ("Float pane", Action::FloatActivePane),
        ("Dock pane", Action::DockActivePane),
        ("Tear out pane", Action::TearOutActivePane),
        ("Return pane to primary", Action::ReturnActivePaneToPrimary),
        ("Fork from node", Action::ForkFocusedNode),
        (
            crate::app::collections::NEW,
            Action::Collection(crate::app::collections::Command::Ask(
                crate::app::collections::Question::Name,
            )),
        ),
        ("Open in tile", Action::OpenInWorkbench),
        ("Read page", Action::SetWorkspaceMap(false)),
        ("Switch to Map", Action::FocusMap),
        ("Show page in Map", Action::SetWorkspaceMap(true)),
        ("New tile", Action::NewTile),
        ("Next tile", Action::NextTile),
        ("Previous tile", Action::PreviousTile),
        ("Duplicate view", Action::DuplicateView),
        ("View source", Action::ViewSource),
        ("Close tile", Action::CloseWorkbenchTile),
        ("Reopen closed tile", Action::ReopenClosedReading),
        shared(Action::DeleteFocusedNode),
        ("Empty recycle bin", Action::EmptyRecycleBin),
        ("Clear website data", Action::ClearSiteData),
        (
            "Choose filter lists",
            Action::FilterLists(crate::filter_lists::Command::Show),
        ),
        (
            "Check filter lists now",
            Action::FilterLists(crate::filter_lists::Command::CheckNow),
        ),
        (
            "Network settings",
            Action::Network(crate::network::Command::Show),
        ),
        (
            "Go offline",
            Action::Network(crate::network::Command::Offline(true)),
        ),
        (
            "Go online",
            Action::Network(crate::network::Command::Offline(false)),
        ),
        ("Close pane", Action::CloseActivePane),
        ("Maximize pane", Action::ToggleMaximizePane),
        ("New session", Action::NewSession),
        ("Rename session", Action::BeginRenameSession),
        ("Close session", Action::CloseSession),
        ("Leave place", Action::LeavePlace),
        ("Reconnect place", Action::ReconnectPlace),
        ("Rejoin place", Action::RejoinPlace),
        ("Place status", Action::ShowPlaceStatus),
    ]);

    let mut rows: Vec<(String, Action)> = actions
        .into_iter()
        .map(|(label, action)| (label.to_string(), action))
        .collect();

    let anchor = rows
        .iter()
        .position(|(_, action)| matches!(action, Action::SetLayoutStrategy(None)))
        .unwrap_or(rows.len());
    for (offset, (id, display_name)) in cartography::canvas::CANVAS_LAYOUT_STRATEGIES.iter().enumerate() {
        rows.insert(
            anchor + offset,
            (
                format!("Layout: {display_name}"),
                Action::SetLayoutStrategy(Some(id)),
            ),
        );
    }

    let after_layout = rows
        .iter()
        .position(|(_, action)| matches!(action, Action::SetLayoutStrategy(None)))
        .map(|i| i + 1)
        .unwrap_or(rows.len());
    let mut physics: Vec<(String, Action)> = Vec::new();
    for (id, label) in cartography::canvas::CANVAS_PHYSICS_LAWS {
        physics.push((format!("Physics: {label}"), Action::SetPhysicsLaw(id)));
    }
    for (id, label) in cartography::canvas::CANVAS_PHYSICS_OVERLAYS {
        physics.push((
            format!("Overlay on: {label}"),
            Action::SetPhysicsOverlay(id, true),
        ));
        physics.push((
            format!("Overlay off: {label}"),
            Action::SetPhysicsOverlay(id, false),
        ));
    }
    for profile in cartography::canvas::CANVAS_PHYSICS_PROFILES {
        physics.push((
            format!("Profile: {}", profile.label),
            Action::ApplyPhysicsProfile(profile.id),
        ));
    }
    for (id, label) in cartography::canvas::CANVAS_PHYSICS_KIND_SOURCES {
        physics.push((format!("Kinds: {label}"), Action::SetPhysicsKindSource(id)));
    }
    for (id, label) in cartography::canvas::CANVAS_PHYSICS_MASS_SOURCES {
        physics.push((format!("Mass: {label}"), Action::SetPhysicsMassSource(id)));
    }
    for (id, label) in cartography::canvas::CANVAS_PHYSICS_DEPTH_SOURCES {
        physics.push((format!("Depth: {label}"), Action::SetPhysicsDepthSource(id)));
    }
    for role in cartography::canvas::Role::ALL {
        physics.push((
            format!("Role: {}", role.label()),
            Action::SetPhysicsRole(role.id()),
        ));
    }
    for (id, label) in cartography::canvas::CANVAS_PHYSICS_KIND_SOURCES {
        physics.push((
            format!("Role groups: {label}"),
            Action::SetPhysicsRoleGroups(id),
        ));
    }
    physics.push(("Physics: Use single law".into(), Action::UseSingleLaw));
    for (id, label) in cartography::canvas::physics_controls::SPEED_PRESETS {
        physics.push((format!("Speed: {label}"), Action::SetPhysicsSpeed(id)));
    }
    for (offset, row) in physics.into_iter().enumerate() {
        rows.insert(after_layout + offset, row);
    }

    rows
}
