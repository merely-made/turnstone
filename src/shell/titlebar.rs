// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Native bridge for Cambium's retained, application-owned title row.
//! Cambium supplies caption buttons on Windows and Linux and reserves the native
//! traffic lights on macOS. The shell applies each verb to its originating window.

use std::sync::Arc;

use cambium_genet_winit_host::{ClickCadence, HostWindow, WinitWindow};
use cambium_rootstock::AppRegion;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::window::{Window, WindowAttributes, WindowId};

use super::Shell;

pub(super) fn window_attributes() -> WindowAttributes {
    cambium_genet_winit_host::frame_window_attributes(cambium_rootstock::WindowFrame::App)
}

fn resize_edge(
    window: &dyn Window,
    position: winit::dpi::PhysicalPosition<f64>,
) -> Option<winit::window::ResizeDirection> {
    if cfg!(target_os = "macos")
        || window.is_maximized()
        || window.fullscreen().is_some()
        || !window.is_resizable()
    {
        return None;
    }
    let scale = window.scale_factor();
    let pos = position.to_logical::<f32>(scale);
    let size = window.surface_size().to_logical::<f32>(scale);
    cambium_genet_winit_host::resize_edge(pos.x, pos.y, size.width, size.height)
}

impl Shell {
    pub(super) fn open_window_mere(&self, slot: usize) {
        let focus = self.app.window_focus_pane(slot)
            .and_then(|id| self.renderers.contributed.get(id))
            .and_then(|pane| pane.session().mere_focus());
        cambium_genet_winit_host::open_mere_panel(focus);
    }

    pub(super) fn perform_caption(
        &mut self,
        event_loop: &dyn winit::event_loop::ActiveEventLoop,
        id: WindowId,
        command: cambium_rootstock::WindowCommand,
    ) {
        use cambium_rootstock::WindowCommand;
        let Some(window) = self
            .window
            .as_ref()
            .filter(|w| w.id() == id)
            .or_else(|| self.lens_windows.get(&id).map(|lens| &lens.window))
        else {
            return;
        };
        match command {
            WindowCommand::Minimize => window.set_minimized(true),
            WindowCommand::ToggleMaximize => window.set_maximized(!window.is_maximized()),
            WindowCommand::Close => winit::application::ApplicationHandler::window_event(
                self,
                event_loop,
                id,
                WindowEvent::CloseRequested,
            ),
            _ => {},
        }
    }

    pub(super) fn publish_titlebar_insets(&mut self, slot: usize, window: &Arc<dyn Window>) {
        // The native caption reservation is in layout pixels, as the chrome
        // that clears it is laid out.
        #[cfg(windows)]
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.caption_bridges.entry(window.id())
        {
            match cambium_genet_winit_host::SnapLayoutBridge::attach(window.as_ref()) {
                Ok(bridge) => {
                    entry.insert((bridge, window.clone()));
                },
                Err(error) => tracing::warn!(%error, "Windows Snap Layouts unavailable"),
            }
        }
        let insets = WinitWindow(window.clone()).titlebar_insets();
        let mut chrome = self.app.shell_chrome_config().clone();
        let scale = crate::ui::clean_scale(window.scale_factor() as f32);
        if chrome.titlebar_insets.get(&slot) == Some(&insets)
            && chrome.layout_scales.get(&slot) == Some(&scale)
        {
            return;
        }
        chrome.titlebar_insets.insert(slot, insets);
        chrome.layout_scales.insert(slot, scale);
        self.app.set_shell_chrome_config(chrome);
        window.request_redraw();
    }

    /// Record the OS light/dark preference that the `System` theme follows.
    pub(super) fn publish_system_theme(&mut self, theme: Option<winit::window::Theme>) {
        let Some(theme) = theme else { return };
        let dark = theme == winit::window::Theme::Dark;
        let mut chrome = self.app.shell_chrome_config().clone();
        if chrome.appearance.system_dark == dark {
            return;
        }
        chrome.appearance.system_dark = dark;
        self.app.set_shell_chrome_config(chrome);
        // A `System` theme's stored palette is chosen per OS preference.
        self.poll_live_settings();
        self.request_redraw();
    }

    /// Run before content delivery. The drag decision is read from the same
    /// retained chrome cascade and hit target that paint uses, including any
    /// authored no-drag descendants.
    pub(super) fn titlebar_event(
        &mut self,
        event_loop: &dyn winit::event_loop::ActiveEventLoop,
        id: WindowId,
        event: &WindowEvent,
    ) -> bool {
        let owner = self
            .window
            .as_ref()
            .filter(|window| window.id() == id)
            .map(|window| (0, window.clone()))
            .or_else(|| {
                self.lens_windows
                    .get(&id)
                    .map(|lens| (lens.ordinal + 1, lens.window.clone()))
            });
        let Some((slot, window)) = owner else {
            return false;
        };
        if matches!(
            event,
            WindowEvent::SurfaceResized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Moved(_)
        ) {
            self.publish_titlebar_insets(slot, &window);
        }
        if matches!(
            event,
            WindowEvent::Focused(false) | WindowEvent::CloseRequested
        ) {
            self.titlebar_clicks.remove(&slot);
            self.frame_resize_cursors.remove(&id);
        }
        if slot != 0 && matches!(event, WindowEvent::CloseRequested) {
            #[cfg(windows)]
            self.caption_bridges.remove(&id);
            let mut chrome = self.app.shell_chrome_config().clone();
            chrome.titlebar_insets.remove(&slot);
            chrome.layout_scales.remove(&slot);
            self.app.set_shell_chrome_config(chrome);
        }
        let captured = self.contributed_pointer.is_some()
            || self.pointer_capture.is_some()
            || self.outer_capture.is_some()
            || super::window_input::captured_mouse(&self.content_sessions.pool).is_some()
            || self
                .lens_windows
                .values()
                .any(|lens| lens.pointer_graph.is_some());
        if captured {
            return false;
        }
        if let WindowEvent::PointerMoved { position, .. } = event {
            if let Some(edge) = resize_edge(&*window, *position) {
                window.set_cursor(cambium_genet_winit_host::edge_cursor(edge).into());
                self.frame_resize_cursors.insert(id);
                return true;
            }
            if self.frame_resize_cursors.remove(&id) {
                window.set_cursor(winit::cursor::CursorIcon::Default.into());
            }
        }
        let WindowEvent::PointerButton {
            state: ElementState::Pressed,
            button: winit::event::ButtonSource::Mouse(button),
            position,
            ..
        } = event
        else {
            return false;
        };
        if !matches!(button, MouseButton::Left | MouseButton::Right) {
            return false;
        }
        let cursor = (position.x as f32, position.y as f32);
        let mut sizes = vec![(0, self.width as f32, self.height as f32)];
        sizes.extend(
            self.lens_windows
                .values()
                .map(|lens| (lens.ordinal + 1, lens.width as f32, lens.height as f32)),
        );
        self.chrome.sync(&self.app, &sizes);
        let size = window.surface_size();
        if *button == MouseButton::Left {
            if let Some(edge) = resize_edge(&*window, *position) {
                self.titlebar_clicks.remove(&slot);
                let _ = window.drag_resize_window(edge);
                return true;
            }
            if let Some(command) =
                self.chrome
                    .click_title_action(slot, cursor.0, cursor.1, size.width, size.height)
            {
                self.titlebar_clicks.remove(&slot);
                match command {
                    crate::chrome_view::ChromeIntent::WindowCaption(command) => self.perform_caption(event_loop, id, command),
                    crate::chrome_view::ChromeIntent::OpenMere(slot) => self.open_window_mere(slot),
                    _ => return false,
                }
                return true;
            }
        }
        if self
            .chrome
            .app_region_at(slot, cursor.0, cursor.1, size.width, size.height)
            != AppRegion::Drag
        {
            self.titlebar_clicks.remove(&slot);
            return false;
        }
        // A modal card or palette retains the application's existing outside
        // press/dismissal policy instead of starting a window gesture.
        if self.app.omnibar.open || self.app.user_agent_decision.is_open() || self.chrome.has_menu()
        {
            return false;
        }
        if *button == MouseButton::Right {
            window.show_window_menu(winit::dpi::PhysicalPosition::new(cursor.0, cursor.1).into());
        } else {
            let doubled = self
                .titlebar_clicks
                .entry(slot)
                .or_insert_with(ClickCadence::new)
                .press(
                    (
                        cursor.0 / window.scale_factor() as f32,
                        cursor.1 / window.scale_factor() as f32,
                    ),
                    cambium_rootstock::Instant::now(),
                );
            if doubled {
                window.set_maximized(!window.is_maximized());
            } else if let Err(error) = window.drag_window() {
                tracing::debug!(%error, "native title-bar drag unavailable");
            }
        }
        true
    }
}
