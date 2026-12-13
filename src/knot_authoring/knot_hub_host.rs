// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl KnotHub {
    /// Host the Knot endpoint in this process, over the in-memory carrier.
    ///
    /// The default path. A spawned endpoint cannot exist in a browser tab or
    /// an iOS app, so hosting is what lets the editor reach the targets the
    /// product is aimed at; `connect` remains for the case where an endpoint
    /// really is a separate program.
    ///
    /// Everything past construction is identical, because the carrier seam is
    /// where the two differ and `run_hub` never sees it.
    pub(super) fn start_host(
        source: HostedKnot,
        effects: Option<HostedEffects>,
        evidence: Option<HostedEvidence>,
        effect_checkpoints: Option<knot::KnotEffectCheckpointIndex>,
        max_source_bytes: u64,
        wake: Wake,
    ) -> Result<(Arc<Self>, Option<crate::publish_service::PublishSource>), String> {
        let directory = match &source {
            HostedKnot::Directory { root } => Some(root.clone()),
        };
        let evidence_root = evidence.as_ref().map(|evidence| evidence.root.clone());
        let endpoint_snapshots = effect_checkpoints.clone();
        let (commands, receiver) = mpsc::channel();
        let review_wake = wake.clone();
        let (ready_send, ready_receive) =
            mpsc::sync_channel::<Result<Option<crate::publish_service::PublishSource>, String>>(1);
        std::thread::Builder::new()
            .name("turnstone-knot-authoring".into())
            .spawn(move || {
                let profile = CapabilityProfile::new([
                    PresentationCapability::EditableText,
                    PresentationCapability::PortableCard,
                ]);
                let effect_root = match &source {
                    HostedKnot::Directory { root } => root.clone(),
                };
                let grant = knot::KnotWriteGrant::new(max_source_bytes);
                let opened = match source {
                    HostedKnot::Directory { root } => {
                        knot::KnotEndpoint::open_writable(&root, grant)
                            .map_err(|error| format!("could not open the Knot directory: {error}"))
                            .map(|endpoint| {
                                (endpoint, None::<crate::publish_service::PublishSource>)
                            })
                    },
                };
                let retained = opened
                    .and_then(|(mut endpoint, publish_source)| {
                        if let Some(index) = endpoint_snapshots {
                            endpoint.observe_effects_for_checkpoints(index);
                        }
                        if let Some(hosted) = effects {
                            let max_bytes = usize::try_from(max_source_bytes).map_err(|_| {
                                "Knot include byte limit does not fit this platform".to_owned()
                            })?;
                            endpoint.grant_effects(knot::effect_fetchers::rooted_effect_authority(
                                hosted.policy,
                                Some(&effect_root),
                                max_bytes,
                            )?);
                        }
                        if let Some(hosted) = evidence {
                            endpoint.grant_clip_evidence(knot::BlobClipEvidenceStore::open(
                                hosted.root,
                                hosted.max_artifact_bytes,
                            )?);
                        }
                        Ok((endpoint, publish_source))
                    })
                    .and_then(|(endpoint, publish_source)| {
                        // Resume is the endpoint's own answer; the carrier has
                        // no business inventing one.
                        let carrier = graphshell_endpoint::local::LocalCarrier::new(
                            endpoint,
                            |endpoint: &mut knot::KnotEndpoint, request| {
                                graphshell_endpoint::ResumableProjectionSource::resume(
                                    endpoint, request,
                                )
                                .map_err(|error| error.to_string())
                            },
                        );
                        RetainedEndpointSession::over(Box::new(carrier), profile)
                            .map(|retained| (retained, publish_source))
                    });
                match retained {
                    Ok((retained, publish_source)) => {
                        let _ = ready_send.send(Ok(publish_source));
                        run_hub(retained, receiver, wake, false);
                    },
                    Err(error) => {
                        let _ = ready_send.send(Err(error));
                    },
                }
            })
            .map_err(|error| format!("could not start Knot authoring worker: {error}"))?;
        let publish_source = ready_receive
            .recv()
            .map_err(|_| "Knot authoring worker stopped during startup".to_string())??;
        Ok((
            Arc::new(Self {
                commands: commands.into(),
                next_registration: AtomicU64::new(1),
                directory,
                evidence_root,
                effect_checkpoints,
                review_wake,
                checkpoint_hooks: Mutex::new(None),
            }),
            publish_source,
        ))
    }

    /// Visit a document another mere holds, over an admitted place session.
    ///
    /// The same shape as [`Self::host`], with the carrier at the far end of a
    /// dialed stream instead of an in-process endpoint, and the same
    /// [`run_hub`] behind it: the document surface edits a visited document
    /// with no knowledge that it is visiting.
    ///
    /// The dial runs ON this thread, not before it. The retained session and
    /// its carrier never cross a thread boundary, so the thread that opens
    /// the stream is the thread that reads it until the visit ends.
    #[cfg(feature = "peers")]
    pub(super) fn visit(
        dial: crate::place::lanes::HolderDial,
        wake: Wake,
    ) -> Result<Arc<Self>, String> {
        let (commands, receiver) = mpsc::channel();
        let review_wake = wake.clone();
        let (ready_send, ready_receive) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("turnstone-knot-visiting".into())
            .spawn(move || {
                let profile = CapabilityProfile::new([
                    PresentationCapability::EditableText,
                    PresentationCapability::PortableCard,
                ]);
                let retained = dial.open().and_then(|(carrier, holder)| {
                    tracing::info!(holder = %crate::place::hex32(&holder.to_bytes()), "visiting a place-held document");
                    RetainedEndpointSession::over(Box::new(carrier), profile)
                });
                match retained {
                    Ok(retained) => {
                        let _ = ready_send.send(Ok(()));
                        run_hub(retained, receiver, wake, true);
                    },
                    Err(error) => {
                        let _ = ready_send.send(Err(error));
                    },
                }
            })
            .map_err(|error| format!("could not start the Knot visiting worker: {error}"))?;
        ready_receive
            .recv()
            .map_err(|_| "the Knot visiting worker stopped while dialing".to_string())??;
        Ok(Arc::new(Self {
            commands: commands.into(),
            next_registration: AtomicU64::new(1),
            directory: None,
            evidence_root: None,
            effect_checkpoints: None,
            review_wake,
            checkpoint_hooks: Mutex::new(None),
        }))
    }

    #[cfg(feature = "endpoint-process")]
    pub(super) fn start_connect(
        program: PathBuf,
        args: Vec<OsString>,
        wake: Wake,
    ) -> Result<Arc<Self>, String> {
        let (directory, evidence_root) = super::lazy_hub::child_directory_config(&args);
        let (commands, receiver) = mpsc::channel();
        let review_wake = wake.clone();
        let (ready_send, ready_receive) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("turnstone-knot-authoring".into())
            .spawn(move || {
                let profile = CapabilityProfile::new([
                    PresentationCapability::EditableText,
                    PresentationCapability::PortableCard,
                ]);
                let retained = graphshell_host::sessions::spawn_endpoint_session(
                    program.as_os_str(),
                    &args,
                    profile,
                );
                match retained {
                    Ok(retained) => {
                        let _ = ready_send.send(Ok(()));
                        run_hub(retained, receiver, wake, false);
                    },
                    Err(error) => {
                        let _ = ready_send.send(Err(error));
                    },
                }
            })
            .map_err(|error| format!("could not start Knot authoring worker: {error}"))?;
        ready_receive
            .recv()
            .map_err(|_| "Knot authoring worker stopped during startup".to_string())??;
        Ok(Arc::new(Self {
            commands: commands.into(),
            next_registration: AtomicU64::new(1),
            directory,
            evidence_root,
            effect_checkpoints: None,
            review_wake,
            checkpoint_hooks: Mutex::new(None),
        }))
    }

    /// Connect Turnstone to the resident Knot route. The resident process is
    /// the only owner of persona files, evidence custody, and p2p sync.
    pub(super) fn start_resident(wake: Wake) -> Result<Arc<Self>, String> {
        let (commands, receiver) = mpsc::channel();
        let review_wake = wake.clone();
        let (ready_send, ready_receive) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("turnstone-knot-authoring".into())
            .spawn(move || {
                let profile = CapabilityProfile::new([
                    PresentationCapability::EditableText,
                    PresentationCapability::PortableCard,
                ]);
                let retained = (|| {
                    let route = ostiary::app_admission::AppRouteId::new("knot")
                        .map_err(|error| format!("invalid resident Knot route: {error}"))?;
                    let carrier = graphshell_door::projection::AppRouteCarrier::open_declared(
                        ostiary::app_admission::AppId::new(crate::identity::CUSTODY_APP),
                        route,
                        crate::identity::app_declaration(),
                    )
                    .map_err(|error| format!("could not open resident Knot route: {error}"))?;
                    RetainedEndpointSession::over(Box::new(carrier), profile)
                        .map_err(|error| error.to_string())
                })();
                match retained {
                    Ok(retained) => {
                        let _ = ready_send.send(Ok(()));
                        run_hub(retained, receiver, wake, false);
                    },
                    Err(error) => {
                        let _ = ready_send.send(Err(error));
                    },
                }
            })
            .map_err(|error| format!("could not start Knot authoring worker: {error}"))?;
        ready_receive
            .recv()
            .map_err(|_| "Knot authoring worker stopped during startup".to_string())??;
        Ok(Arc::new(Self {
            commands: commands.into(),
            next_registration: AtomicU64::new(1),
            directory: None,
            evidence_root: None,
            effect_checkpoints: None,
            review_wake,
            checkpoint_hooks: Mutex::new(None),
        }))
    }

    pub(super) fn open(&self, address: &str) -> Result<OpenedDocument, String> {
        let registration = self.next_registration.fetch_add(1, Ordering::Relaxed);
        let (events_send, events) = mpsc::channel();
        let (reply_send, reply) = mpsc::sync_channel(1);
        let address = self
            .directory
            .as_ref()
            .and_then(|_| super::address_matches::directory_file_disclosure(address))
            .unwrap_or_else(|| address.to_owned());
        self.commands
            .send(HubCommand::Open {
                registration,
                address,
                events: events_send,
                reply: reply_send,
            })
            .map_err(|error| format!("Knot authoring worker is unavailable: {error}"))?;
        let (confirmed_registration, binding) = reply
            .recv()
            .map_err(|_| "Knot authoring worker stopped while opening".to_string())??;
        debug_assert_eq!(registration, confirmed_registration);
        Ok(OpenedDocument {
            registration,
            binding,
            events,
        })
    }
}

#[cfg(not(feature = "endpoint-process"))]
impl KnotHub {
    pub(super) fn start_connect(
        _: PathBuf,
        _: Vec<OsString>,
        _: Wake,
    ) -> Result<Arc<Self>, String> {
        Err("Process endpoints require the endpoint-process feature".into())
    }
}
