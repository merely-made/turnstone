// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Shell {
    pub(super) fn install_document_controller(
        &mut self,
        node: uuid::Uuid,
        url: &str,
        OpenedContentController {
            mut controller,
            source,
        }: OpenedContentController,
        route: pelt_core::PeltRoute,
        fetch_subresources: bool,
    ) -> Update {
        if let Some(source) = source {
            let effects = self.app.apply_update(source);
            self.run_effects(effects);
        }
        let session = controller.session_mut();
        tracing::info!(%node, %url, engine = %route.decision.engine_id, "content session live");
        // Mirror the spawn-time facts into app truth (the
        // adapter conversion): the engine id plus the
        // structural read through the trait accessor —
        // None stays None (a lane without introspection
        // is reported, not synthesized).
        let report = session.inspect();
        let lineage = report.as_ref().and_then(|report| {
            report
                .lineage
                .as_ref()
                .map(|lineage| crate::content::ExtractionLineageFacts {
                    tool: lineage.tool.clone(),
                    version: lineage.version.clone(),
                    selector: lineage.selector.clone(),
                    score: lineage.score,
                    block_count: lineage.block_count,
                })
        });
        let facts = crate::content::ContentFacts {
            engine: route.decision.engine_id.clone(),
            lane: crate::content::ContentLane::Document,
            capabilities: app_document_capabilities(session.document_capabilities()),
            structure: report.map(|r| crate::content::StructureFacts {
                title: r.title,
                headings: r.headings.len(),
                links: r.links.len(),
                outline: r
                    .outline
                    .into_iter()
                    .map(|e| crate::content::OutlineFact {
                        depth: e.depth,
                        role: e.role,
                        name: e.name,
                    })
                    .collect(),
            }),
            lineage,
        };
        project_reader_lineage_facet(&mut self.app, node, facts.lineage.as_ref());
        // The one seed point for a retained session's
        // requested page scale: first spawn, restart replay
        // and the engine-switch respawn all arrive here.
        // The effective level it answers with is kept; a
        // refusal is reported and dropped, and what the
        // node asked for stays persisted either way.
        replay_retained_page_scale(&mut self.app, node, session);
        let subresources = fetch_subresources.then(|| session.subresources());
        self.clear_reader_appearances(node);
        // A document replacing a live surface takes the
        // node's one content entry, so what the shell
        // kept beside the surface retires with it.
        if self.content_sessions.has_surface(&node) {
            self.withdraw_user_agent_requests(node, "surface-replaced");
            self.interrupt_hosted_downloads(node);
            self.retire_surface_semantics(node);
            self.surface_find_requests.remove(&node);
            self.retire_surface_extras(node);
        }
        self.content_sessions.insert(
            node,
            pelt_core::PeltContent::from_controller(controller, route),
        );
        for url in subresources.into_iter().flatten() {
            if self.pending_fetches.note_subresource(&url, node) {
                self.fetch_handle
                    .command(fetch::FetchCommand::Subresource(url));
            }
        }
        Update::ContentSpawned {
            node,
            facts: Some(facts),
        }
    }

    pub(super) fn effect_spawn_content(&mut self, effect: Effect) {
        match effect {
            Effect::SpawnContent { node, url } => {
                let content_type = self
                    .app
                    .content
                    .fetched(node, &url)
                    .and_then(|document| document.content_type.as_deref());
                if inker::engine::is_retired_knot_format(&url, content_type) {
                    let effects = self.app.apply_update(Update::ContentFailed {
                        node,
                        error: inker::engine::RETIRED_KNOT_FORMAT.into(),
                    });
                    self.run_effects(effects);
                    return;
                }
                // Resolve private saved-source addresses before the ordinary
                // host visit, retained-clip, or fetch paths can claim them.
                let saved_source_namespace = url::Url::parse(&url).ok().is_some_and(|parsed| {
                    parsed.scheme() == "mere" && parsed.host_str() == Some("saved-source")
                }) || url.starts_with("mere://saved-source");
                let saved_target = if saved_source_namespace {
                    match crate::saved_sources::parse_address(&url) {
                        Ok(Some(target)) => Some(target),
                        Ok(None) => {
                            let effects = self.app.apply_update(Update::ContentFailed {
                                node,
                                error: "Invalid saved source address".into(),
                            });
                            self.run_effects(effects);
                            return;
                        },
                        Err(error) => {
                            let effects =
                                self.app.apply_update(Update::ContentFailed { node, error });
                            self.run_effects(effects);
                            return;
                        },
                    }
                } else {
                    None
                };
                if saved_target.is_some()
                    && self.private_reader_waiting()
                    && self.reader_recovery.defer(&mut self.app, node, &url)
                {
                    return;
                }
                let saved_source_document = if let Some(target) = saved_target.as_ref() {
                    match self.app.held_saved_source_document(node, &url, target) {
                        Ok(Some(document)) => Some(document),
                        Ok(None) => {
                            let effects = self.app.request_saved_source_read(
                                node,
                                url.clone(),
                                target.clone(),
                            );
                            self.run_effects(effects);
                            return;
                        },
                        Err(error) => {
                            let effects =
                                self.app.apply_update(Update::ContentFailed { node, error });
                            self.run_effects(effects);
                            return;
                        },
                    }
                } else {
                    None
                };
                // A kept copy (D57) is built from the text held this session. With
                // none held the resident that kept it is asked again and the tile
                // waits (D61); the page itself is never fetched.
                let kept_copy = match crate::kept_copies::parse_address(&url) {
                    Ok(Some(target)) => match self.kept_copy_document(node, &url, &target) {
                        Some(document) => Some(document),
                        None => return,
                    },
                    Ok(None) => None,
                    Err(error) => {
                        let effects = self.app.apply_update(Update::ContentFailed { node, error });
                        self.run_effects(effects);
                        return;
                    },
                };
                let is_kept_copy = kept_copy.is_some();
                // A document another mere holds is dialed before it is
                // opened. The visit is one place-worker round trip; the
                // spawn waits for it and then runs unchanged, so the
                // authoring engine never learns that anything was dialed.
                if saved_target.is_none()
                    && !is_kept_copy
                    && self.request_visit_if_held_elsewhere(node, &url)
                {
                    return;
                }
                let clip = if let Some(document) = saved_source_document.or(kept_copy) {
                    Some(document)
                } else {
                    match crate::retained_clip::request(&url) {
                        Ok(Some(crate::retained_clip::ClipRequest::Read(id))) => {
                            if self.private_reader_waiting()
                                && self.reader_recovery.defer(&mut self.app, node, &url)
                            {
                                return;
                            }
                            let ready = self
                                .ready_clip_reads
                                .remove(&node)
                                .filter(|(ready_url, _)| ready_url == &url);
                            if let Some((_, document)) = ready {
                                Some(document)
                            } else {
                                self.pending_clip_reads.remove(&node);
                                if let Err(error) = self.request_clip_read(node, &url, id) {
                                    let effects = self
                                        .app
                                        .apply_update(Update::ContentFailed { node, error });
                                    self.run_effects(effects);
                                }
                                return;
                            }
                        },
                        Ok(None) => None,
                        _ => {
                            let follow_up = self.app.apply_update(Update::ContentFailed {
                                node,
                                error: "Invalid retained clip address".into(),
                            });
                            self.run_effects(follow_up);
                            return;
                        },
                    }
                };
                let fetched = self.app.content.fetched(node, &url);
                // The saved-source admission above binds this private view to the current graph.
                let replay = saved_target
                    .as_ref()
                    .and_then(|_| self.app.saved_readers.get(&node))
                    .and_then(|reader| reader.content.as_ref())
                    .and_then(|content| content.edition.clone());
                let live_peer = fetch::peer::is_address(&url);
                let peer_assets = replay
                    .as_ref()
                    .map(|edition| edition.assets.clone())
                    .or_else(|| {
                        let document = fetched?;
                        self.app
                            .content
                            .peer_assets
                            .get(&node)
                            .filter(|assets| {
                                document.effective_url.as_deref()
                                    == Some(assets.document_url.as_str())
                            })
                            .cloned()
                    });
                let pinned = if super::super::practice_audio::local_recording(&url).is_some() {
                    Some(super::super::practice_audio::ENGINE_ID.to_string())
                } else if live_peer || replay.is_some() {
                    Some(inker::routing::ENGINE_GENET_LIVERY.to_owned())
                } else if saved_target.is_some() {
                    Some(crate::saved_sources::ENGINE_ID.to_string())
                } else if is_kept_copy {
                    Some(crate::kept_copies::ENGINE_ID.to_string())
                } else {
                    clip.as_ref()
                        .map(|_| crate::retained_clip::ENGINE_ID.to_string())
                        .or_else(|| self.app.page_or_origin_viewer(node, &url))
                        .or_else(|| {
                            crate::nomadnet::is_micron_address(&url)
                                .then(|| crate::nomadnet::ENGINE_ID.to_string())
                        })
                        .or_else(|| {
                            (self
                                .content_engines
                                .contains(crate::knot_authoring::ENGINE_ID)
                                && crate::knot_authoring::is_knot_address(&url))
                            .then(|| crate::knot_authoring::ENGINE_ID.to_string())
                        })
                };
                let pinned = pinned.filter(|id| {
                    self.smolweb_pack.parser_availability(id)
                        != Some(crate::content::EngineAvailability::Disabled)
                });
                // An installed parser mod takes the page's media type unless a
                // stronger pin already chose, and a built-in's type only when the
                // user turned it on (mod projects D38, D39). Decided at spawn, so
                // an install needs no restart.
                let mod_pin = if pinned.is_none() {
                    self.app
                        .mods
                        .as_deref()
                        .zip(fetched.and_then(|document| document.content_type.as_deref()))
                        .and_then(|(mods, content_type)| {
                            crate::mod_parser::route(mods, Some(content_type))
                        })
                        .map(|_| crate::mod_parser::ENGINE_ID.to_string())
                } else {
                    None
                };
                let pinned = pinned.or(mod_pin.clone());
                let request = inker::EngineRouteRequest {
                    workspace_id: inker::WorkspaceRouteId::new("turnstone"),
                    view: None,
                    node: None,
                    address: url.clone(),
                    content_type: fetched.and_then(|document| document.content_type.clone()),
                    // The settings row: a sidecar viewer override pins the
                    // route, so a respawn lands on the chosen lane.
                    pinned_engine: pinned,
                };
                let decision = super::super::routing::route_for_enabled_engines(
                    &self.route_policy,
                    &request,
                    &self.app.engine_enablement,
                );
                let route_source = if mod_pin.is_none()
                    && request.pinned_engine.as_deref() == Some(decision.engine_id.as_str())
                {
                    pelt_core::PeltRouteSource::UserOverride
                } else {
                    pelt_core::PeltRouteSource::Automatic
                };
                #[cfg(feature = "scripted-webgl")]
                if let Some(scripted) = &self.scripted_webgl
                    && super::super::scripted_webgl::is_scripted_engine(&decision.engine_id)
                {
                    let Some(host) = &self.host else {
                        self.pending_surface_spawns.push((node, url));
                        return;
                    };
                    if let Err(error) = scripted.set_device(&host.renderer().wgpu_device.core) {
                        let effects = self.app.apply_update(Update::ContentFailed {
                            node,
                            error: error.into(),
                        });
                        self.run_effects(effects);
                        return;
                    }
                }
                // An internal address with no handler of its own shows the
                // node view the host builds from the graph.
                let mut node_view = None;
                match dispatch_content_spawn(
                    &decision.engine_id,
                    self.host.is_some(),
                    &mut self.pending_surface_spawns,
                    node,
                    &url,
                ) {
                    ContentSpawnDispatch::PendingBrowser => return,
                    ContentSpawnDispatch::Browser => {
                        let update =
                            self.spawn_browser_surface(node, &url, &decision, route_source);
                        let effects = self.app.apply_update(update);
                        self.run_effects(effects);
                        return;
                    },
                    ContentSpawnDispatch::HostHandled => match self.app.node_view(node, &url) {
                        Some(document) => node_view = Some(document),
                        None => {
                            let effects = self.app.apply_update(Update::ContentNoView { node });
                            self.run_effects(effects);
                            return;
                        },
                    },
                    ContentSpawnDispatch::Session => {},
                }
                // Network document sessions consume the actor's body. If
                // the toggle arrived before that body, leave the app in
                // Requested and let PageFetched re-issue this spawn. The
                // engine must not perform a second top-level request.
                let fetched = self.app.content.fetched_for_spawn(node, &url).cloned();
                if crate::browse::is_fetchable(&url) && fetched.is_none() {
                    // Restoring an open peer page restores its current-version intent.
                    // Offline, the kept edition can be opened separately from the trail.
                    if live_peer && self.network_offline {
                        let effects = self.app.apply_update(Update::ContentFailed {
                            node,
                            error: "The current edition is offline. Open a kept edition from saved sources.".into(),
                        });
                        self.run_effects(effects);
                        return;
                    }
                    if !self.pending_fetches.page_in_flight(&url, node, &url) {
                        let fetch = self.app.fetch_page_effect(node, url.clone(), url.clone());
                        for command in browse::fetch_commands_for(&fetch, &mut self.pending_fetches)
                        {
                            self.command_fetch(command);
                        }
                    }
                    return;
                }
                let mut prepared = match prepare_content_controller(
                    &self.app,
                    node,
                    &url,
                    &decision.engine_id,
                    fetched,
                    clip.or(node_view),
                    (self.width.max(1), self.height.max(1)),
                ) {
                    Ok(Some(prepared)) => prepared,
                    Ok(None) => return,
                    Err(error) => {
                        let effects = self.app.apply_update(Update::ContentFailed { node, error });
                        self.run_effects(effects);
                        return;
                    },
                };
                if live_peer && peer_assets.is_none() {
                    let effects = self.app.apply_update(Update::ContentFailed {
                        node,
                        error: "The verified IPFS edition is unavailable".into(),
                    });
                    self.run_effects(effects);
                    return;
                }
                let held_edition = peer_assets.is_some();
                let engines = if let Some(assets) = peer_assets {
                    prepared.config.request.address = assets.document_url.clone();
                    if let Some(replay) = replay {
                        prepared.config.request.body = Some(replay.body.clone());
                        prepared.config.request.content_type = Some("text/html".into());
                    }
                    crate::peer_edition::engines(assets)
                } else {
                    std::sync::Arc::clone(&self.content_engines)
                };
                let route = pelt_core::PeltRoute {
                    decision: decision.clone(),
                    source: route_source,
                    state: pelt_core::PeltRouteState::Document,
                };
                let opened = open_prepared_content_controller(
                    &self.app,
                    prepared,
                    engines,
                    std::sync::Arc::clone(&self.pelt_surface_engines),
                    super::super::ShellClock(self.epoch),
                );
                let update = match opened {
                    Ok(Some(opened)) => {
                        self.install_document_controller(node, &url, opened, route, !held_edition)
                    },
                    Ok(None) => return,
                    Err(err) => {
                        tracing::warn!(%node, %url, engine = %decision.engine_id, %err, "content spawn failed");
                        Update::ContentFailed {
                            node,
                            error: format!("{} ({})", err, decision.engine_id),
                        }
                    },
                };
                let effects = self.app.apply_update(update);
                self.run_effects(effects);
            },
            Effect::UpdateContent { node, url } => {
                let Some(document) = self.app.content.fetched(node, &url).cloned() else {
                    return;
                };
                let engine = self
                    .app
                    .content
                    .facts(node)
                    .map(|facts| facts.engine.clone())
                    .unwrap_or_else(|| inker::routing::ENGINE_NEMATIC_GEMTEXT.to_string());
                if engine == crate::nomadnet::ENGINE_ID
                    || engine == crate::mod_parser::ENGINE_ID
                    || fetch::peer::is_address(&url)
                {
                    // Generic smolweb body replacement selects by URL scheme.
                    // Re-enter the explicit Micron parser for this native address.
                    self.run_effects(vec![Effect::SpawnContent { node, url }]);
                    return;
                }
                let Some(session) = self.content_sessions.session_mut(&node) else {
                    self.run_effects(vec![Effect::SpawnContent { node, url }]);
                    return;
                };
                let Some(smolweb) = session
                    .as_any()
                    .downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
                else {
                    tracing::debug!(%node, %url, "live engine does not support incremental body replacement");
                    return;
                };
                if crate::engine_pack::parser_label(&engine).is_some() {
                    let mut input = inker::EngineInput::new(&url, &document.body);
                    input.content_type = document.content_type.clone();
                    match self.smolweb_pack.lower(&engine, &input) {
                        Ok(document) => smolweb.replace_document(document),
                        Err(error) => {
                            tracing::warn!(%node, %error, "Smolweb pack document update failed");
                            return;
                        },
                    }
                } else {
                    replace_fetched_smolweb_body(smolweb, &url, &document);
                }
                let facts = crate::content::ContentFacts {
                    engine,
                    lane: crate::content::ContentLane::Document,
                    capabilities: app_document_capabilities(session.document_capabilities()),
                    structure: session
                        .inspect()
                        .map(|report| crate::content::StructureFacts {
                            title: report.title,
                            headings: report.headings.len(),
                            links: report.links.len(),
                            outline: report
                                .outline
                                .into_iter()
                                .map(|entry| crate::content::OutlineFact {
                                    depth: entry.depth,
                                    role: entry.role,
                                    name: entry.name,
                                })
                                .collect(),
                        }),
                    lineage: session.inspect().and_then(|report| {
                        report
                            .lineage
                            .map(|lineage| crate::content::ExtractionLineageFacts {
                                tool: lineage.tool,
                                version: lineage.version,
                                selector: lineage.selector,
                                score: lineage.score,
                                block_count: lineage.block_count,
                            })
                    }),
                };
                for subresource in session.subresources() {
                    if self.pending_fetches.note_subresource(&subresource, node) {
                        self.fetch_handle
                            .command(fetch::FetchCommand::Subresource(subresource));
                    }
                }
                if let Some(host) = self.host.as_ref() {
                    host.core()
                        .invalidate_surface(crate::surface::SurfaceId::content(node).0);
                }
                let effects = self.app.apply_update(Update::ContentSpawned {
                    node,
                    facts: Some(facts),
                });
                self.run_effects(effects);
            },
            _ => unreachable!("dispatch group disagrees with exhaustive routing"),
        }
    }
}
