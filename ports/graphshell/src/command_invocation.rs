use crate::viewer_commands::{self, Action};
use cambium::{CommandSet, Invocation, Outcome, catalogue::ids};
use cartography::canvas::{Canvas, camera_host::CameraHost, controls::CanvasCommand};

pub const SCHEMA: &str = "graphshell.viewer/v1";

pub fn invoke(
    canvas: &mut Canvas,
    viewport: (u32, u32),
    declarations: &CommandSet,
    invocation: &Invocation,
) -> Outcome {
    let refused = |reason: &str| Outcome::Refused {
        reason: reason.into(),
    };
    let Some(declaration) = declarations.get(&invocation.id) else {
        return Outcome::Stale;
    };
    if invocation.schema_id != SCHEMA
        || invocation.effect != declaration.effect
        || !invocation.arguments.is_empty()
    {
        return refused("Viewer command does not match its current contract.");
    }
    if let Some(reason) = &declaration.disabled_reason {
        return refused(reason);
    }
    if !matches!(
        invocation.id.as_str(),
        ids::VIEW_ZOOM_IN | ids::VIEW_ZOOM_OUT | ids::PHYSICS_TOGGLE
    ) {
        return refused("This viewer command has no synchronous invocation receiver.");
    }
    let Some(Action::Canvas(command)) = viewer_commands::action(&invocation.id, false) else {
        return refused("This viewer command has no canvas operation.");
    };
    let before = (canvas.camera(), canvas.physics_paused());
    if let CanvasCommand::Zoom { delta } = command {
        let (low, high) = canvas.zoom_range();
        if (delta > 0.0 && before.0.zoom >= high) || (delta < 0.0 && before.0.zoom <= low) {
            return refused("The viewer is already at its zoom limit.");
        }
    }
    command.apply(canvas, viewport);
    let completed = match command {
        CanvasCommand::Zoom { .. } => before.0.zoom != canvas.camera().zoom,
        CanvasCommand::TogglePhysics => before.1 != canvas.physics_paused(),
        _ => false,
    };
    if completed {
        Outcome::Done
    } else {
        refused("The canvas did not establish a completed viewer change.")
    }
}

#[cfg(test)]
mod tests;
