// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::{
    NodeSessions, Shell, content_pool::ContentKey, reader_note_citations::ReaderNoteCitation,
};
use crate::saved_sources::Target;
use crate::surface::{FocusTarget, SurfaceKind};

pub(super) struct PendingReaderNoteJump {
    target: Target,
    citation: ReaderNoteCitation,
}

impl Shell {
    pub(super) fn open_reader_note_citation(
        &mut self,
        target: &Target,
        citation: ReaderNoteCitation,
    ) {
        self.pending_reader_note_jump = None;
        let jump = PendingReaderNoteJump {
            target: target.clone(),
            citation,
        };
        let Some(note) = self.reader_jump_destination(&jump) else {
            self.refuse_reader_note_jump();
            return;
        };
        let effects = self.app.open_note_choice(note);
        self.run_effects(effects);
        self.pending_reader_note_jump = Some(jump);
        self.finish_reader_note_jump();
    }

    fn reader_jump_destination(
        &self,
        jump: &PendingReaderNoteJump,
    ) -> Option<crate::app::research_note_arms::NoteChoice> {
        let expected = &jump.citation.note;
        let current = self
            .app
            .note_choice_in_graph(expected.graph, expected.member)?;
        let graph = self.app.graph_runtimes.get(current.graph)?;
        (!self.private_reader_waiting()
            && current.session == jump.target.key.session
            && current.graph == jump.target.key.graph
            && current.session == expected.session
            && current.graph == expected.graph
            && graph.instance == jump.citation.graph_instance
            && current.generation == expected.generation
            && current.address == expected.address
            && self.app.saved_source_admitted(&jump.target.key))
        .then_some(current)
    }

    pub(super) fn finish_reader_note_jump(&mut self) {
        let Some(jump) = self.pending_reader_note_jump.take() else {
            return;
        };
        let node = jump.citation.note.member;
        if super::drive::focused_node(&self.app) != Some(node) {
            return;
        }
        if self.reader_jump_destination(&jump).is_none() {
            self.refuse_reader_note_jump();
            return;
        }
        if self.app.content.get(node) == Some(&crate::content::NodeContent::Requested) {
            self.pending_reader_note_jump = Some(jump);
            return;
        }
        let window = match self
            .app
            .active_pane
            .and_then(|pane| self.app.space_of(pane))
        {
            Some(crate::action::SpaceRef::Lens(ordinal)) => ordinal as u64 + 1,
            _ => 0,
        };
        let Some(surface) = self
            .input_plan(window)
            .into_iter()
            .find(|s| s.kind == SurfaceKind::Content(node))
        else {
            self.refuse_reader_note_jump();
            return;
        };
        self.app.focus = FocusTarget::Content {
            node,
            appearance: surface.id,
        };
        self.window_focus.insert(window, self.app.focus);
        if window != self.input_window {
            let native = if window == 0 {
                self.window.as_ref()
            } else {
                self.lens_windows
                    .values()
                    .find(|lens| lens.ordinal as u64 + 1 == window)
                    .map(|lens| &lens.window)
            };
            if let Some(native) = native {
                native.focus_window();
            }
        }
        self.sync_content_placements();
        let _ = self.content_sessions.pool.prepare(&surface.id);
        let row = jump.citation;
        let selected = self
            .content_sessions
            .session_mut(&node)
            .and_then(|s| {
                s.as_any()
                    .downcast_mut::<crate::knot_authoring::KnotDocumentSession>()
            })
            .is_some_and(|note| {
                note.matches_local_note_address(&row.note.address)
                    && note.jump_to_saved_use(
                        &row.occurrence_id,
                        row.revision,
                        &jump.target,
                        &row.note_range,
                    )
            });
        if !selected {
            self.refuse_reader_note_jump();
            return;
        }
        self.content_sessions
            .pool
            .invalidate_paint(&ContentKey::Node(node));
        let host = if window == 0 {
            self.host.as_ref()
        } else {
            self.lens_windows
                .values()
                .find(|lens| lens.ordinal as u64 + 1 == window)
                .and_then(|lens| lens.host.as_ref())
        };
        if let Some(host) = host {
            host.core().invalidate_surface(surface.id.0);
        }
        self.refresh_knot_documents();
        self.sync_ime_allowed();
        self.request_redraw();
    }

    fn refuse_reader_note_jump(&mut self) {
        self.app
            .note(crate::observe::AppEvent::AffordanceUnavailable {
                what: "saved-quote-use",
                target: "This quote use has changed or is unavailable. Look up the passage again."
                    .into(),
            });
        self.request_redraw();
    }
}
