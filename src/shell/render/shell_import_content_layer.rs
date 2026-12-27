use super::*;
use crate::session::site_settings::NewWindows;

impl Shell {
    #[cfg(any(
        all(feature = "weld", target_os = "macos"),
        all(any(feature = "weld", feature = "scry", feature = "servo"), windows)
    ))]
    pub(in super::super) fn import_content_layer(
        &mut self,
        node: uuid::Uuid,
        surface: &crate::surface::Surface,
        result: Result<Option<inker::SurfaceFrame>, String>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Option<CompositeLayer>, String> {
        match result {
            Ok(Some(frame)) => {
                let cached = self.surface_frames.entry(node).or_insert(None);
                if let Err(error) = super::super::surface_frames::update_imported_frame(
                    cached,
                    frame,
                    device,
                    queue,
                    #[cfg(all(feature = "scry", windows))]
                    self.scry_frame_importers.get(&node),
                ) {
                    tracing::warn!(%node, %error, "surface frame import failed");
                    return Err(format!("browser frame import failed: {error}"));
                }
            },
            Ok(None) => {},
            Err(error) => {
                tracing::warn!(%node, %error, "surface resize/capture failed");
                return Err(format!("browser resize/capture failed: {error}"));
            },
        }
        let mut page = self
            .surface_frames
            .get(&node)
            .and_then(|cached| cached.as_ref())
            .map(|frame| CompositeLayer {
                id: surface.id.0,
                changed: true,
                dimensions: frame.dimensions(),
                alpha: frame.presentation_alpha(),
                kind: surface.kind,
                view: frame.view(),
                raster: None,
                raster_scale: 1.0,
                placement: ExternalTexturePlacement::new(surface.rect.dest())
                    .with_alpha(netrender::SourceAlpha::Premultiplied),
            });
        #[cfg(feature = "weld")]
        {
            if let (Some(layer), Some(host), Some(popup)) = (
                page.as_mut(),
                self.host.as_ref(),
                self.content_sessions
                    .hosted
                    .get(&node)
                    .and_then(|state| state.popup.as_ref()),
            ) {
                popup.composite(host, layer);
            }
        }
        Ok(page)
    }

    #[cfg(any(
        all(feature = "weld", target_os = "macos"),
        all(any(feature = "weld", feature = "scry", feature = "servo"), windows)
    ))]
    pub(in super::super) fn fail_surface_frames(
        &mut self,
        failures: Vec<(uuid::Uuid, String)>,
    ) -> bool {
        if failures.is_empty() {
            return false;
        }
        for (node, error) in failures {
            self.retire_failed_page(node, &error);
        }
        self.request_redraw();
        true
    }

    pub(in super::super) fn request_page_capture(
        &mut self,
        node: uuid::Uuid,
    ) -> Result<inker::PageCaptureRequestId, String> {
        let session = *self.app.session_id.as_uuid();
        let pending = self
            .page_captures
            .begin(session, node)
            .map_err(|error| format!("capture target refused: {error:?}"))?;
        let result = self
            .content_sessions
            .surface_mut(&node)
            .and_then(|producer| producer.as_web_surface())
            .ok_or_else(|| "capture target has no hosted web surface".to_string())
            .and_then(|surface| {
                surface
                    .request_page_capture(inker::PageCaptureRequest::viewport(pending.request))
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = result {
            let _ = self.page_captures.finish(session, node, pending.request);
            return Err(error);
        }
        Ok(pending.request)
    }

    pub(in super::super) fn drain_surface_web_events(&mut self) {
        const MAX_EVENTS_PER_SURFACE: usize = 256;
        self.refuse_stopped_pages();
        let mut pending = Vec::new();
        let shared = self
            .content_sessions
            .pool
            .iter()
            .filter_map(|(key, content)| {
                let node = key.session();
                Some((node, *key, content.cue_surface()?.capabilities().clone()))
            })
            .collect::<Vec<_>>();
        for (node, key, report) in shared {
            self.app.content.note_cue_report(node, report);
            if let Err(error) = self
                .content_sessions
                .pool
                .advance_cue_browser(&key, self.epoch.elapsed())
            {
                tracing::warn!(%node, %error, "shared browser advance refused");
            }
            for _ in 0..MAX_EVENTS_PER_SURFACE {
                let Some(envelope) = self.content_sessions.pool.poll_cue_event(&key) else {
                    break;
                };
                use inker::webcue::Event;
                let event = match envelope.event {
                    Event::NavigationStarted { address } => {
                        Some(inker::WebSurfaceEvent::Navigation(
                            inker::NavigationEvent::Started { url: address },
                        ))
                    },
                    Event::AddressChanged(url) => {
                        Some(inker::WebSurfaceEvent::AddressChanged { url })
                    },
                    Event::TitleChanged(title) => {
                        Some(inker::WebSurfaceEvent::TitleChanged { title })
                    },
                    Event::NavigationFinished {
                        address,
                        success: true,
                    } => Some(inker::WebSurfaceEvent::Navigation(
                        inker::NavigationEvent::Finished {
                            url: address,
                            title: None,
                        },
                    )),
                    Event::NavigationFinished {
                        address,
                        success: false,
                    } => Some(inker::WebSurfaceEvent::Navigation(
                        inker::NavigationEvent::Failed {
                            url: address,
                            reason: "shared browser reported navigation failure".into(),
                        },
                    )),
                    Event::CursorChanged(cursor) => {
                        if let Some(shape) = super::super::cue_content::cursor_shape(&cursor) {
                            self.content_sessions.cue_cursors.insert(node, shape);
                        }
                        None
                    },
                    Event::Message(message) => {
                        serde_json::from_str::<inker::WebSurfaceEvent>(&message)
                            .ok()
                            .or_else(|| {
                                serde_json::from_str::<inker::WebMessage>(&message)
                                    .ok()
                                    .map(inker::WebSurfaceEvent::WebMessage)
                            })
                    },
                    Event::Completed {
                        result: Ok(inker::webcue::Reply::Zoom(zoom)),
                        ..
                    } => {
                        self.app
                            .content
                            .note_page_zoom(node, super::super::effects::app_page_zoom_facts(zoom));
                        None
                    },
                    Event::Completed {
                        request,
                        result: Err(error),
                    } => {
                        self.app
                            .content
                            .refuse_surface_traversal_request(node, request);
                        tracing::warn!(%node, ?request, %error, "shared browser command refused");
                        None
                    },
                    _ => None,
                };
                if let Some(event) = event {
                    pending.push((node, event));
                }
            }
        }
        for (key, content) in self.content_sessions.pool.surfaces_mut() {
            let node = key.session();
            if content.cue_surface().is_some() {
                continue;
            }
            if let Some(web) = content
                .surface_producer_mut()
                .and_then(|p| p.as_web_surface())
            {
                for _ in 0..MAX_EVENTS_PER_SURFACE {
                    let Some(event) = web.poll_web_event() else {
                        break;
                    };
                    pending.push((node, event));
                }
            }
        }
        let pending: Vec<_> = pending
            .into_iter()
            .map(|(node, event)| (node, self.content_sessions.admission(node), event))
            .collect();
        for (node, admission, event) in pending {
            if admission.is_some() && self.content_sessions.admission(node) == admission {
                self.consume_surface_web_event(node, event);
            }
        }
        self.expire_user_agent_requests();
        self.apply_pending_surface_cursor();
    }

    pub(super) fn consume_surface_web_event(
        &mut self,
        node: uuid::Uuid,
        event: inker::WebSurfaceEvent,
    ) {
        match event {
            inker::WebSurfaceEvent::Navigation(inker::NavigationEvent::Started { url }) => {
                if self.stop_listed_page(node, &url) {
                    return;
                }
                if let Some(state) = self.content_sessions.hosted.get_mut(&node) {
                    state.navigation_started();
                }
                self.resync_surface_accessibility(node);
                self.retire_page_drag_for_document(node);
                self.page_captures.advance_document(node);
                #[cfg(all(windows, feature = "scry"))]
                self.forget_page_media(node);
                self.withdraw_user_agent_requests(node, "navigation-started");
                self.app.content.note_surface_started(node);
                self.surface_find_requests.remove(&node);
                let effects = self.app.invalidate_document_find_for(node);
                self.run_effects(effects);
                self.request_redraw();
            },
            inker::WebSurfaceEvent::Navigation(inker::NavigationEvent::Committed { url })
            | inker::WebSurfaceEvent::AddressChanged { url } => {
                if self.stop_listed_page(node, &url) {
                    return;
                }
                if let Some(state) = self.content_sessions.hosted.get_mut(&node) {
                    state.shown |= !url.starts_with("about:");
                }
                self.act(Action::ContentNavigationCommitted { member: node, url });
            },
            inker::WebSurfaceEvent::Navigation(inker::NavigationEvent::Finished {
                title, ..
            }) => {
                self.app.content.note_surface_settled(node);
                if let Some(title) = title {
                    self.act(Action::ContentTitleChanged {
                        member: node,
                        title,
                    });
                } else {
                    self.request_redraw();
                }
            },
            inker::WebSurfaceEvent::TitleChanged { title } => {
                self.act(Action::ContentTitleChanged {
                    member: node,
                    title,
                });
            },
            inker::WebSurfaceEvent::LoadProgress { value } => {
                self.app.content.note_surface_progress(node, value);
                self.request_redraw();
            },
            inker::WebSurfaceEvent::PageCaptureCompleted { id, result } => {
                let session = *self.app.session_id.as_uuid();
                match self.page_captures.finish(session, node, id) {
                    Ok(pending) => match result {
                        Ok(output) => {
                            let inker::PageCaptureImageArtifact::Png(bytes) = output.image;
                            self.complete_document_crop(
                                id.get(), node, Ok((bytes.as_ref(), output.viewport, output.applied_page_scale)),
                            );
                            tracing::info!(%node, request_id = id.get(), generation = pending.target.document_generation,
                                bytes = bytes.len(), "page capture correlated");
                        },
                        Err(error) => {
                            self.complete_document_crop(id.get(), node, Err(error.to_string()));
                            tracing::warn!(%node, request_id = id.get(), %error, "page capture failed")
                        },
                    },
                    Err(refusal) => {
                        self.complete_document_crop(
                            id.get(),
                            node,
                            Err("Capture belongs to a replaced page".into()),
                        );
                        tracing::warn!(%node, request_id = id.get(), ?refusal, "page capture completion refused")
                    },
                }
            },
            inker::WebSurfaceEvent::DocumentFindFailed { query, reason } => {
                if self
                    .surface_find_requests
                    .get(&node)
                    .is_some_and(|(_, text)| *text == query.text)
                    && let Some((request, query)) = self.surface_find_requests.remove(&node)
                {
                    let effects =
                        self.app
                            .apply_update(crate::action::Update::DocumentFindChanged {
                                node,
                                request,
                                query,
                                result: Err(reason),
                            });
                    self.run_effects(effects);
                }
            },
            inker::WebSurfaceEvent::Download(event) => self.hosted_download(node, event),
            inker::WebSurfaceEvent::DocumentFindChanged(state) => {
                let Some((request, query)) = self.surface_find_requests.get(&node).cloned() else {
                    return;
                };
                if state.query.text != query {
                    return;
                }
                if state.complete {
                    self.surface_find_requests.remove(&node);
                }
                let effects = self
                    .app
                    .apply_update(crate::action::Update::DocumentFindChanged {
                        node,
                        request,
                        query,
                        result: Ok(super::super::effects::app_find_model(state)),
                    });
                self.run_effects(effects);
            },
            inker::WebSurfaceEvent::ContextMenuRequested { x, y, link_url, .. } => {
                if x.is_finite() && y.is_finite() {
                    self.offer_hosted_link(node, Some((x, y)), link_url);
                }
            },
            inker::WebSurfaceEvent::NewWindowRequested { url } => {
                self.app
                    .note(crate::observe::AppEvent::AuxiliaryNavigableRequested {
                        node,
                        url: url.clone(),
                    });
                self.run_effects(Vec::new());
                match self.app.new_windows(node) {
                    NewWindows::Ask => self.offer_hosted_link(node, None, Some(url)),
                    NewWindows::Open if super::super::hosted::web_link(&url) => {
                        let source = self.app.surface_document(node);
                        self.act(Action::FollowContentLink {
                            source,
                            url,
                            new_surface: true,
                            asker: self.app.asker_in(source, None),
                        });
                    },
                    NewWindows::Open | NewWindows::Block => {},
                }
            },
            inker::WebSurfaceEvent::CookiesCompleted { id, result } => {
                self.hosted_cookies_arrived(node, id, result);
            },
            inker::WebSurfaceEvent::PageDragStarted {
                data_transfer,
                position,
            } => {
                let types = data_transfer
                    .items
                    .iter()
                    .map(|item| match item {
                        inker::DataTransferItem::String { mime_type, .. } => mime_type.clone(),
                        inker::DataTransferItem::File { mime_type, .. } if mime_type.is_empty() => {
                            "file".into()
                        },
                        inker::DataTransferItem::File { mime_type, .. } => {
                            format!("file:{mime_type}")
                        },
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                self.app
                    .note(crate::observe::AppEvent::PageDragRequested { node, types });
                self.queue_page_drag(node, position, data_transfer);
                self.run_effects(Vec::new());
            },
            inker::WebSurfaceEvent::PermissionRequested(request) => {
                let disposition = self.web_policy.receive_permission(
                    node,
                    request.clone(),
                    std::time::Instant::now(),
                );
                self.project_policy_summary(node);
                match disposition {
                    crate::web_policy::PermissionDisposition::Answer(answer) => {
                        if let Err(error) = self.answer_surface_permission(node, request.id, answer)
                        {
                            tracing::warn!(%node, request_id = request.id.get(), %error, "stored permission decision could not be applied");
                        }
                    },
                    crate::web_policy::PermissionDisposition::Pending => {
                        let effects =
                            self.app
                                .apply_update(crate::action::Update::PermissionRequested {
                                    node,
                                    id: request.id,
                                    origin: request.origin,
                                    descriptors: request.descriptors,
                                });
                        self.run_effects(effects);
                        self.sync_ime_allowed();
                    },
                }
            },
            inker::WebSurfaceEvent::AuthenticationRequested(challenge) => {
                let disposition = self.web_policy.receive_authentication(
                    node,
                    challenge.clone(),
                    std::time::Instant::now(),
                );
                self.project_policy_summary(node);
                match disposition {
                    crate::web_policy::AuthenticationDisposition::Answer(answer) => {
                        if let Err(error) =
                            self.answer_surface_authentication(node, challenge.id, &answer)
                        {
                            tracing::warn!(%node, request_id = challenge.id.get(), %error, "credential-provider answer could not be applied");
                        }
                    },
                    crate::web_policy::AuthenticationDisposition::Pending => {
                        let effects =
                            self.app
                                .apply_update(crate::action::Update::AuthenticationRequested {
                                    node,
                                    id: challenge.id,
                                    host: challenge.protection_space.host,
                                    port: challenge.protection_space.port,
                                    realm: challenge.protection_space.realm,
                                    scheme: challenge.protection_space.scheme,
                                    is_proxy: challenge.protection_space.is_proxy,
                                });
                        self.run_effects(effects);
                        self.sync_ime_allowed();
                    },
                }
            },
            inker::WebSurfaceEvent::Navigation(inker::NavigationEvent::Failed { url, reason }) => {
                self.app.content.note_surface_stopped(node);
                tracing::warn!(%node, %url, %reason, "surface navigation failed");
                self.request_redraw();
            },
            inker::WebSurfaceEvent::ProcessCrashed { reason } => {
                tracing::warn!(%node, %reason, "surface content process crashed");
                self.retire_failed_page(
                    node,
                    "Page process stopped. Reload this page to reopen it.",
                );
            },
            inker::WebSurfaceEvent::BackendDiagnostic { severity, message } => {
                tracing::debug!(%node, %severity, %message, "surface backend diagnostic");
            },
            other => {
                tracing::debug!(%node, event = ?other, "surface event awaits host projection");
            },
        }
    }
}
