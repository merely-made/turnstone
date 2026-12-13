// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use genet_scripted_dom::NodeId;
use layout_dom_api::{LayoutDom, LocalName, Namespace};

impl KnotDocumentSession {
    pub(super) fn jump_to_citation(&mut self, id: &str, expected_source: blake3::Hash) {
        let range = self
            .runner
            .state()
            .with_citation_inventory(|revision, parsed| {
                if revision != expected_source {
                    return None;
                }
                parsed
                    .ok()?
                    .occurrences
                    .iter()
                    .find(|occurrence| occurrence.id == id)?
                    .note_range
                    .clone()
            });
        if let Some(range) = range {
            self.select_citation_range(range);
        }
    }

    pub(crate) fn jump_to_saved_use(
        &mut self,
        id: &str,
        revision: blake3::Hash,
        target: &crate::saved_sources::Target,
        range: &std::ops::Range<usize>,
    ) -> bool {
        self.drain_events();
        let state = self.runner.state();
        if self.visiting
            || state.status != AuthoringStatus::Current
            || state.editor.is_dirty()
            || state.editor.input().composition().is_some()
        {
            return false;
        }
        let matches = state.with_citation_inventory(|current, parsed| {
            current == revision
                && parsed.is_ok_and(|inventory| {
                    inventory.occurrences.iter().any(|o| {
                        o.id == id && &o.target == target && o.note_range.as_ref() == Some(range)
                    })
                })
        });
        if matches {
            self.select_citation_range(range.clone());
        }
        matches && self.citation_jump() == Some((range.start, range.end))
    }

    // Review packets, public keys and artifact paths are separate fields.
    // Pointer caret mapping, citation jumps and restore focus belong only
    // to the native source control.
    pub(super) fn source_control(&self) -> Option<NodeId> {
        let dom = self.dom.borrow();
        self.runner.focusables().into_iter().find(|&node| {
            dom.parent(node).is_some_and(|parent| {
                dom.attribute(
                    parent,
                    &Namespace::from(""),
                    &LocalName::from("data-knot-source"),
                )
                .is_some()
            })
        })
    }
    fn select_citation_range(&mut self, range: std::ops::Range<usize>) {
        let Some(editor) = self.source_control() else {
            return;
        };
        self.text_drag = None;
        self.runner.update(|state| {
            state
                .editor
                .apply_layout_selection(cambium::CaretSelection {
                    anchor: cambium::CaretPosition {
                        byte: range.start,
                        ..Default::default()
                    },
                    focus: cambium::CaretPosition {
                        byte: range.end,
                        ..Default::default()
                    },
                });
        });
        self.runner.set_focus(Some(editor));
        let (width, height) = (self.runner.state().width, self.runner.state().height);
        let sheet = format!("{} {}", crate::ui::CAMBIUM_SHEET, KNOT_SHEET);
        self.layout
            .ensure(&mut self.dom.borrow_mut(), &sheet, width, height);
        let first_line = {
            let dom = self.dom.borrow();
            self.citation_selection_rects(&dom, editor).next()
        };
        if let Some((_, top, _, line_height)) = first_line
            && (top < 0.0 || top + line_height > height as f32)
        {
            self.scroll.nudge(0.0, top - height as f32 / 3.0);
            let _ = self.frame(width, height);
        }
    }

    /// Report the live editor selection only while a selected fragment is visible.
    pub(crate) fn citation_jump(&self) -> Option<(usize, usize)> {
        let state = self.runner.state();
        let selection = state.editor.selection();
        let a = selection.anchor.byte;
        let b = selection.focus.byte;
        let dom = self.dom.borrow();
        let editor = self.source_control()?;
        if self.runner.focus() != Some(editor) {
            return None;
        }
        let visible = a != b
            && self.layout.has_current_snapshot(&dom)
            && self.layout.editable_focus(&dom, Some(editor))
            && self
                .citation_selection_rects(&dom, editor)
                .any(|(x, y, w, h)| {
                    x < state.width as f32 && x + w > 0.0 && y < state.height as f32 && y + h > 0.0
                });
        visible.then_some((a.min(b), a.max(b)))
    }

    fn citation_selection_rects<'a>(
        &'a self,
        dom: &'a ScriptedDom,
        editor: NodeId,
    ) -> impl Iterator<Item = (f32, f32, f32, f32)> + 'a {
        dom.dom_children(editor)
            .filter(move |&node| dom.has_class(node, "knot-selection"))
            .flat_map(move |node| self.layout.inline_box_rects(dom, node))
            .filter(|&(_, _, w, h)| w > 0.0 && h > 0.0)
    }
}

impl DocumentSession<Scene> for KnotDocumentSession {
    fn frame(&mut self, width: u32, height: u32) -> Scene {
        self.drain_events();
        if (self.runner.state().width, self.runner.state().height) != (width, height) {
            self.runner.update(|state| {
                state.width = width;
                state.height = height;
            });
        }
        let sheet = format!("{} {}", crate::ui::CAMBIUM_SHEET, KNOT_SHEET);
        self.layout.scene_scrolled(
            &mut self.dom.borrow_mut(),
            &sheet,
            width,
            height,
            &mut self.scroll,
        )
    }

    fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        let before = self.scroll.offset();
        self.scroll.nudge(dx, dy);
        let (width, height) = (self.runner.state().width, self.runner.state().height);
        let _ = self.frame(width, height);
        self.scroll.offset() != before
    }

    fn scroll_for_key(&mut self, _key: SessionScrollKey) -> bool {
        false
    }

    /// Keys reach the editor through its Cambium key dispatch, the focused
    /// channel a pane's keys take, so the browsing controller's neutral input
    /// drives Knot as it drives every other document. A key the editor holds
    /// no focus for is left to the host.
    fn key_input(
        &mut self,
        key: SessionKey,
        state: SessionButtonState,
        modifiers: SessionModifiers,
        _repeat: bool,
    ) -> SessionEffect {
        if state != SessionButtonState::Pressed {
            return SessionEffect::Ignored;
        }
        let Some(event) = cambium_key(key, modifiers) else {
            return SessionEffect::Ignored;
        };
        let handled = self.dispatch_key(event);
        if let Some(address) = self.run_authoring_requests() {
            SessionEffect::Navigate(address)
        } else if handled {
            SessionEffect::Handled
        } else {
            SessionEffect::Ignored
        }
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.dispatch_key(KeyEvent::new(Key::Composition(CompositionEvent::Commit(
            text.to_owned(),
        ))))
    }

    fn ime_input(&mut self, ime: SessionIme) -> bool {
        let composition = match ime {
            SessionIme::Enabled => CompositionEvent::Enabled,
            SessionIme::Preedit { text, selection } => {
                CompositionEvent::Preedit { text, selection }
            },
            SessionIme::Commit(text) => CompositionEvent::Commit(text),
            SessionIme::Disabled => CompositionEvent::Disabled,
        };
        self.dispatch_key(KeyEvent::new(Key::Composition(composition)))
    }

    fn editable_focus(&self) -> bool {
        self.runner.focus().is_some()
    }

    fn click_at(&mut self, x: f32, y: f32) -> SessionClick {
        let result = self.pointer_down(x, y);
        self.pointer_up(x, y);
        result
    }

    fn pointer_down(&mut self, x: f32, y: f32) -> SessionClick {
        self.cancel_pointer();
        self.drain_events();
        let size = (self.runner.state().width, self.runner.state().height);
        let sheet = format!("{} {}", crate::ui::CAMBIUM_SHEET, KNOT_SHEET);
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            &sheet,
            size.0,
            size.1,
            x,
            y,
            &self.scroll,
        );
        let Some(node) = hit else {
            return SessionClick::Miss;
        };
        let event = self.pointer_event(node, PointerPhase::Down, x, y);
        self.runner
            .dispatch_click(node, PointerClick::at(event.local));
        let mut prevented = self.runner.default_prevented();
        if let Some(target) = self.runner.pointer_target(node) {
            let event = self.pointer_event(target, PointerPhase::Down, x, y);
            self.runner.dispatch_pointer_down(node, event);
            prevented |= self.runner.default_prevented();
        }
        if !prevented {
            let source = self.source_control();
            self.text_drag = self.runner.focus().filter(|focus| {
                if Some(*focus) != source {
                    return false;
                }
                use layout_dom_api::LayoutDom;
                let dom = self.dom.borrow();
                let mut current = Some(node);
                while let Some(hit) = current {
                    if hit == *focus {
                        return self.layout.editable_focus(&dom, Some(*focus));
                    }
                    current = dom.parent(hit);
                }
                false
            });
            self.drag_selection_to(x, y, false);
        }
        tracing::debug!(target: "turnstone::knot_pointer", x, y, ?node, drag = ?self.text_drag, selection = ?self.runner.state().editor.selection(), "pointer down");
        if let Some(address) = self.run_authoring_requests() {
            return SessionClick::Navigate(address);
        }
        SessionClick::Handled
    }

    fn pointer_move(&mut self, x: f32, y: f32) -> bool {
        let captured = self.runner.pointer_capture();
        if let Some(node) = captured {
            let event = self.pointer_event(node, PointerPhase::Move, x, y);
            self.runner.dispatch_pointer_move(event);
        }
        let changed = self.drag_selection_to(x, y, true);
        tracing::debug!(target: "turnstone::knot_pointer", x, y, changed, drag = ?self.text_drag, selection = ?self.runner.state().editor.selection(), "pointer move");
        changed || captured.is_some()
    }

    fn pointer_up(&mut self, x: f32, y: f32) -> SessionClick {
        let handled = self.text_drag.is_some() || self.runner.pointer_capture().is_some();
        self.pointer_move(x, y);
        self.text_drag = None;
        if let Some(node) = self.runner.pointer_capture() {
            let event = self.pointer_event(node, PointerPhase::Up, x, y);
            self.runner.dispatch_pointer_up(event);
        }
        if let Some(address) = self.run_authoring_requests() {
            return SessionClick::Navigate(address);
        }
        if handled {
            SessionClick::Handled
        } else {
            SessionClick::Miss
        }
    }

    fn cancel_input(&mut self) -> bool {
        self.cancel_pointer()
    }

    fn focus_input(&mut self, focused: bool) {
        if !focused {
            self.cancel_pointer();
        }
    }

    fn links(&self) -> Vec<SessionLink> {
        Vec::new()
    }

    fn settled(&mut self) -> bool {
        self.drain_events();
        !matches!(
            self.runner.state().status,
            AuthoringStatus::Saving
                | AuthoringStatus::Resolving
                | AuthoringStatus::Running
                | AuthoringStatus::Reloading
        )
    }

    fn inspect(&self) -> Option<ContentReport> {
        let outline = self
            .runner
            .state()
            .editor
            .outline()
            .into_iter()
            .map(|item| OutlineEntry {
                depth: item.level.saturating_sub(1) as usize,
                role: "heading",
                name: item.text,
            })
            .collect::<Vec<_>>();
        Some(ContentReport {
            title: Some(self.address.clone()),
            headings: outline.iter().map(|entry| entry.name.clone()).collect(),
            outline,
            links: Vec::new(),
            lineage: None,
        })
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
