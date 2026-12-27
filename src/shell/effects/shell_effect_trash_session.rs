use super::*;

impl Shell {
    pub(super) fn effect_trash_session(&mut self, effect: Effect) {
        #[cfg(feature = "audio")]
        {
            if !self.can_close_recorders(|_, _| true) {
                return;
            }
            self.renderers
                .contributed
                .drop_kind(&crate::panes::PaneKindId::new(crate::panes::kind::HOCKET));
        }
        match effect {
            Effect::TrashSession { closing, next } => {
                self.withdraw_all_user_agent_requests("session-closed");
                self.release_place_worker();
                let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
                self.bin_handle
                    .command(crate::recycle::BinCommand::Release(ack_tx));
                if ack_rx
                    .recv_timeout(std::time::Duration::from_millis(1500))
                    .is_err()
                {
                    tracing::warn!("bin release ack timed out; attempting the trash move anyway");
                }
                let (trail_ack_tx, trail_ack_rx) = std::sync::mpsc::sync_channel(1);
                self.trail_handle
                    .command(crate::trail_memory::TrailCommand::Release(trail_ack_tx));
                if trail_ack_rx
                    .recv_timeout(std::time::Duration::from_millis(1500))
                    .is_err()
                {
                    tracing::warn!(
                        "trail memory release ack timed out; attempting the trash move anyway"
                    );
                }
                self.finish_session_saves();
                self.app.apply_trash(closing);
                self.content_sessions.clear();
                self.clear_surface_content();
                self.pending_surface_spawns.clear();
                self.refuse_lens_captures_before_clear("session trashed");
                self.cancel_native_frames("session window set retired");
                self.lens_windows.clear();
                self.lens_divider_drag = None;
                self.pending_windows.clear();
                let fx = self.app.adopt_session(next);
                self.rebind_smolweb_session();
                if !self.app.session_load_refused() {
                    self.bin_handle.command(crate::recycle::BinCommand::Reopen(
                        crate::recycle::bin_dir(&self.app.session_dir()),
                    ));
                    self.trail_handle
                        .command(crate::trail_memory::TrailCommand::Reopen {
                            directory: crate::trail_memory::memory_dir(&self.app.session_dir()),
                            capture_generation: self.app.source_capture_generation,
                        });
                } else {
                    let (bin_ack, _) = std::sync::mpsc::sync_channel(1);
                    let (trail_ack, _) = std::sync::mpsc::sync_channel(1);
                    self.bin_handle
                        .command(crate::recycle::BinCommand::Release(bin_ack));
                    self.trail_handle
                        .command(crate::trail_memory::TrailCommand::Release(trail_ack));
                }
                self.look_at_shared_sessions();
                self.save_shared_session();
                self.run_effects(fx);
                self.request_redraw();
            },
            Effect::SwitchSession { id } => {
                self.withdraw_all_user_agent_requests("session-switched");
                self.session_saves.want(crate::shell::session_saves::Save::Session);
                self.finish_session_saves();
                self.release_place_worker();
                self.content_sessions.clear();
                self.clear_surface_content();
                self.pending_surface_spawns.clear();
                self.refuse_lens_captures_before_clear("session switched");
                self.cancel_native_frames("session window set retired");
                self.lens_windows.clear();
                self.lens_divider_drag = None;
                self.pending_windows.clear();
                let fx = self.app.adopt_session(id);
                self.rebind_smolweb_session();
                if !self.app.session_load_refused() {
                    self.bin_handle.command(crate::recycle::BinCommand::Reopen(
                        crate::recycle::bin_dir(&self.app.session_dir()),
                    ));
                    self.trail_handle
                        .command(crate::trail_memory::TrailCommand::Reopen {
                            directory: crate::trail_memory::memory_dir(&self.app.session_dir()),
                            capture_generation: self.app.source_capture_generation,
                        });
                } else {
                    let (bin_ack, _) = std::sync::mpsc::sync_channel(1);
                    let (trail_ack, _) = std::sync::mpsc::sync_channel(1);
                    self.bin_handle
                        .command(crate::recycle::BinCommand::Release(bin_ack));
                    self.trail_handle
                        .command(crate::trail_memory::TrailCommand::Release(trail_ack));
                }
                self.look_at_shared_sessions();
                self.save_shared_session();
                self.run_effects(fx);
                self.request_redraw();
            },
            _ => unreachable!("dispatch group disagrees with exhaustive routing"),
        }
    }
}
