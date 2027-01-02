use super::*;

impl KnotDocumentSession {
    pub(super) fn invoke_effect(&mut self, kind: KnotEffectKind) {
        let available = match kind {
            KnotEffectKind::Resolve => self.runner.state().resolve_available,
            KnotEffectKind::Run => self.runner.state().run_available,
        };
        if !available
            || matches!(
                self.runner.state().status,
                AuthoringStatus::Saving
                    | AuthoringStatus::Resolving
                    | AuthoringStatus::Running
                    | AuthoringStatus::Reloading
                    | AuthoringStatus::Revoked
                    | AuthoringStatus::Unavailable
            )
            || self.runner.state().editor.is_dirty()
        {
            return;
        }
        if self
            .hub
            .commands
            .send(HubCommand::Effect {
                registration: self.registration,
                kind,
                confirmed: true,
            })
            .is_ok()
        {
            self.runner.update(|state| {
                state.last_intent = None;
                state.status = match kind {
                    KnotEffectKind::Resolve => AuthoringStatus::Resolving,
                    KnotEffectKind::Run => AuthoringStatus::Running,
                };
                state.detail.clear();
            });
        } else {
            self.runner.update(|state| {
                state.status = AuthoringStatus::Rejected;
                state.detail = "Knot worker stopped".into();
            });
        }
    }

    pub(super) fn drain_events(&mut self) {
        self.drain_hub_events();
        self.poll_checkpoint_clock();
    }

    pub(super) fn drain_hub_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            if self.runner.state().draft.active() {
                let same = matches!(&event, HubEvent::Remote(binding)
                    if binding.target == self.runner.state().projection_target
                        && binding.editable.base_token == self.base_token);
                if !same {
                    self.runner.update(|s| s.draft.revoke());
                }
            }
            if matches!(
                &event,
                HubEvent::Stale
                    | HubEvent::Rejected(_)
                    | HubEvent::Unavailable(_)
                    | HubEvent::Revoked(_)
            ) {
                self.finish_checkpoint_save(false);
            }
            if let HubEvent::Remote(binding)
            | HubEvent::Reloaded(binding)
            | HubEvent::Saved { binding, .. } = &event
            {
                self.clip_available =
                    matches!(binding.clip_action.payload_schema.as_str(), KNOT_CLIP_INSERT_SCHEMA_V2 | chirograph::KNOT_CLIP_INSERT_SCHEMA_V3);
            }
            match event {
                HubEvent::Remote(binding) => {
                    self.revision_refreshes += 1;
                    let target = binding.target;
                    self.projection_input = Some(knot_projection_input_binding(&binding.editable));
                    if binding.editable.base_token == self.base_token {
                        let resolve_available = binding.resolve_action.is_some();
                        let run_available = binding.run_action.is_some();
                        let derived = binding.editable.derived;
                        if !self.runner.state().editor.is_dirty() {
                            self.runner.update(|state| {
                                state.projection_target = target;
                                state.resolve_available = resolve_available;
                                state.run_available = run_available;
                                state.derived = derived;
                                state.status = AuthoringStatus::Current;
                                state.detail.clear();
                            });
                        } else {
                            self.runner.update(|state| {
                                state.projection_target = target;
                                state.resolve_available = resolve_available;
                                state.run_available = run_available;
                            });
                        }
                        continue;
                    }
                    if self.runner.state().editor.is_dirty() {
                        self.runner.update(|state| {
                            state.projection_target = target;
                            state.status = AuthoringStatus::Stale;
                            state.detail = "the endpoint has a newer document".into();
                        });
                    } else {
                        self.base_token = binding.editable.base_token;
                        let source = binding.editable.source;
                        let derived = binding.editable.derived;
                        let resolve_available = binding.resolve_action.is_some();
                        let run_available = binding.run_action.is_some();
                        let address = self.address.clone();
                        self.runner.update(|state| {
                            state.projection_target = target;
                            state.editor = KnotEditor::scratch(address, source);
                            if let Some(checkpoint) = &self.checkpoint {
                                state.checkpoint_status =
                                    checkpoint.initialize(&mut state.editor).err();
                            }
                            state.derived = derived;
                            state.resolve_available = resolve_available;
                            state.run_available = run_available;
                            state.status = AuthoringStatus::Current;
                            state.detail.clear();
                        });
                    }
                },
                HubEvent::Intent(receipt) => self.runner.update(|state| {
                    state.last_intent = Some(receipt);
                }),
                HubEvent::Reloaded(binding) => {
                    let target = binding.target;
                    self.projection_input = Some(knot_projection_input_binding(&binding.editable));
                    self.base_token = binding.editable.base_token;
                    let source = binding.editable.source;
                    let derived = binding.editable.derived;
                    let resolve_available = binding.resolve_action.is_some();
                    let run_available = binding.run_action.is_some();
                    let address = self.address.clone();
                    self.runner.update(|state| {
                        state.projection_target = target;
                        state.editor = KnotEditor::scratch(address, source);
                        if let Some(checkpoint) = &self.checkpoint {
                            state.checkpoint_status =
                                checkpoint.initialize(&mut state.editor).err();
                        }
                        state.derived = derived;
                        state.resolve_available = resolve_available;
                        state.run_available = run_available;
                        state.status = AuthoringStatus::Current;
                        state.detail.clear();
                    });
                },
                HubEvent::Saved { source, binding } => {
                    self.finish_checkpoint_save(true);
                    let target = binding.target;
                    self.projection_input = Some(knot_projection_input_binding(&binding.editable));
                    self.base_token = binding.editable.base_token;
                    let derived = binding.editable.derived;
                    let resolve_available = binding.resolve_action.is_some();
                    let run_available = binding.run_action.is_some();
                    self.runner.update(|state| {
                        state.projection_target = target;
                        state.editor.accept_saved_source(&source);
                        state.derived = derived;
                        state.resolve_available = resolve_available;
                        state.run_available = run_available;
                        state.status = AuthoringStatus::Current;
                        state.detail.clear();
                    });
                },
                HubEvent::Stale => self.runner.update(|state| {
                    state.status = AuthoringStatus::Stale;
                    state.detail = "the endpoint refused an old base token".into();
                }),
                HubEvent::Rejected(reason) => self.runner.update(|state| {
                    state.status = AuthoringStatus::Rejected;
                    state.detail = reason;
                }),
                HubEvent::Unavailable(reason) => {
                    self.base_token.clear();
                    self.projection_input = None;
                    self.runner.update(|state| {
                        state.resolve_available = false;
                        state.run_available = false;
                        state.status = AuthoringStatus::Unavailable;
                        state.detail = reason;
                    });
                },
                HubEvent::Revoked(reason) => {
                    self.base_token.clear();
                    self.projection_input = None;
                    let address = self.address.clone();
                    self.runner.update(|state| {
                        state.editor = KnotEditor::scratch(address, String::new());
                        state.derived = None;
                        state.resolve_available = false;
                        state.run_available = false;
                        state.status = AuthoringStatus::Revoked;
                        state.detail = reason;
                    });
                },
            }
        }
    }
}
