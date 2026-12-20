use super::{NodeSessions, NodeSurfaces};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use std::sync::Arc;

use cartography::canvas::WHEEL_PAN_SCALE;
use fetch::FetchUpdate;
use genet_winit_host::SurfaceHost;
use netrender::NetrenderOptions;
use winit::dpi::PhysicalSize;

use crate::action::Action;
use crate::browse;

use super::Shell;

#[path = "events/impl_application_handler_for_shell.rs"]
mod impl_application_handler_for_shell;
#[path = "events/shell_drain_actor_updates.rs"]
mod shell_drain_actor_updates;
