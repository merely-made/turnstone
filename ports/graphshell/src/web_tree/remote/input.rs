//! Only the displayed surface can take input. A client gesture never sends a
//! producer command: local motion and inspecting disclosed records are local.
use super::*;
use graphshell_host::board::BoardEvent;
use scenery::{Direction, Input, Modifiers};

#[derive(Default)]
pub(super) struct BoardNavigation {
    shown: Option<Shown>,
    pub(super) camera: Option<BoardFit>,
    pub(super) external_focus: Option<Option<String>>,
}

struct Shown {
    stamp: scenery::FrameStamp,
    size: (u32, u32),
    fit: BoardFit,
    source: (u64, u64, u64, Option<u64>),
}

impl TreeRemote {
    #[cfg(feature = "remote-cards-receipt")]
    pub(in crate::web_tree) fn displayed_board(
        &self,
    ) -> Option<(scenery::FrameStamp, (u32, u32), BoardFit)> {
        let shown = self.input.shown.as_ref()?;
        Some((shown.stamp, shown.size, shown.fit))
    }

    fn source_stamp(&self) -> Option<(u64, u64, u64, Option<u64>)> {
        let scene = &self.mounted()?.scene;
        Some((
            self.attachment,
            scene.epoch.0,
            scene.revision.0,
            self.projection_session().map(|s| s.snapshot_generation()),
        ))
    }

    pub(in crate::web_tree) fn present_board(&mut self, size: (u32, u32), fit: BoardFit) {
        let Some(source) = self.source_stamp() else {
            self.cancel_board();
            return;
        };
        self.input.shown = Some(Shown {
            stamp: self.board.present(size.0, size.1, fit),
            size,
            fit,
            source,
        });
    }

    pub(in crate::web_tree) fn cancel_board(&mut self) {
        self.input.shown = None;
        self.board.cancel_input();
    }

    fn inspect_card(&mut self, id: &str) {
        self.board.set_focus(Some(id));
        let Some(reservoir) = self.reservoir.as_mut() else {
            return;
        };
        let Some(tables) = reservoir.primary().map(|m| &m.scene.tables) else {
            return;
        };
        let Some(item) = id
            .parse::<usize>()
            .ok()
            .and_then(|index| tables.items.get(index))
            .and_then(Option::as_ref)
        else {
            return;
        };
        if let Some(Some(source)) = tables.sources.get(item.source.0 as usize) {
            let key = source.id.clone();
            if reservoir.inspect_record(&key).is_ok() {
                self.input.external_focus = Some(reservoir.focus_instance());
            }
        }
    }

    fn board_input(&mut self, input: &Input, size: (u32, u32)) -> bool {
        let Some(shown) = &self.input.shown else {
            return false;
        };
        if shown.size != size || self.source_stamp() != Some(shown.source) {
            self.cancel_board();
            return false;
        }
        let fit = shown.fit;
        let Ok(events) = self.board.input(shown.stamp, size, fit, input) else {
            self.cancel_board();
            return false;
        };
        let changed = !events.is_empty();
        for event in events {
            match event {
                BoardEvent::Camera(camera) => {
                    self.input.camera = Some(self.board.scene().camera_fit(
                        self.board.board(),
                        size,
                        fit,
                        camera,
                    ));
                },
                BoardEvent::Activate(id) | BoardEvent::Selected(Some(id)) => self.inspect_card(&id),
                BoardEvent::Context(Some(id), _) => self.board.set_focus(Some(&id)),
                // RemoteBoard already applied selection, focus and permitted movement.
                _ => {},
            }
        }
        changed
    }
}

impl Shared {
    pub(in crate::web_tree) fn board_input(&self, input: Input) -> bool {
        let mut remote = self.remote.borrow_mut();
        if self.selection_locked() || !self.remote_is_shown() {
            remote.cancel_board();
            return false;
        }
        let changed = remote.board_input(&input, self.size.get());
        if changed {
            self.dirty.set(true);
        }
        changed
    }

    pub(in crate::web_tree) fn board_wheel(
        &self,
        at: (f32, f32),
        delta: (f32, f32),
        zoom: bool,
    ) -> bool {
        use scenery::gesture::WheelUse;
        let mut settings = scenery::GestureSettings::default();
        settings.wheel.plain = if zoom { WheelUse::Zoom } else { WheelUse::Pan };
        settings.glide_wheel = false;
        self.remote
            .borrow_mut()
            .board
            .set_gesture_settings(settings);
        self.board_input(Input::Wheel {
            at: sceno::Vec2::new(at.0, at.1),
            delta: sceno::Vec2::new(delta.0, delta.1),
            held: Modifiers::NONE,
        })
    }

    pub(in crate::web_tree) fn board_key(&self, event: &cambium::KeyEvent) -> bool {
        use scenery::Key as K;
        if event.mods.ctrl || event.mods.alt || event.mods.meta {
            return false;
        }
        let key = match &event.key {
            Key::Named(NamedKey::ArrowLeft) => K::Arrow(Direction::Left),
            Key::Named(NamedKey::ArrowRight) => K::Arrow(Direction::Right),
            Key::Named(NamedKey::ArrowUp) => K::Arrow(Direction::Up),
            Key::Named(NamedKey::ArrowDown) => K::Arrow(Direction::Down),
            Key::Named(NamedKey::Enter) => K::Activate,
            Key::Named(NamedKey::Space) => K::Select,
            Key::Character(text) if text == " " => K::Select,
            Key::Named(NamedKey::Escape) => K::Escape,
            Key::Named(NamedKey::Tab) if event.mods.shift => K::Previous,
            Key::Named(NamedKey::Tab) => K::Next,
            _ => return false,
        };
        let changed = self.board_input(Input::Key {
            key,
            held: Modifiers {
                shift: event.mods.shift,
                ..Default::default()
            },
        });
        // Leave traversal at either end to the enclosing host.
        changed || !matches!(key, K::Next | K::Previous)
    }
}
