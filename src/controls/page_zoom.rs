//! The native page engine and the retained browser reader use the same stops.
pub const PAGE_ZOOM_LADDER: [f32; 17] = [
    0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0,
];

pub(crate) const PAGE_ZOOM_RUNG_EPSILON: f32 = 1e-4;

pub fn next_page_zoom(from: f32, larger: bool) -> Option<f32> {
    let mut rungs = PAGE_ZOOM_LADDER.into_iter();
    if larger {
        rungs.find(|rung| *rung > from + PAGE_ZOOM_RUNG_EPSILON)
    } else {
        rungs.rfind(|rung| *rung < from - PAGE_ZOOM_RUNG_EPSILON)
    }
}

/// Script-only input. A zero-argument placement must never substitute the
/// reset action for a missing or invalid value.
pub const SET: &str = "page:zoom-set";

/// Decode a named command's argument before dispatching the batch.
/// Returns the requested zoom rung, or None for an argument-free command.
///
/// # Errors
/// Reject a missing, non-integral or unsupported zoom percentage and
/// any payload on a command that does not consume one.
pub fn argument(id: &str, bytes: &[u8]) -> Result<Option<usize>, String> {
    if id != SET {
        return if bytes.is_empty() {
            Ok(None)
        } else {
            Err(format!("{id} takes no arguments"))
        };
    }
    let percent = serde_json::from_slice::<u16>(bytes)
        .map_err(|_| format!("{SET} requires a whole number in percent"))?;
    PAGE_ZOOM_LADDER
        .iter()
        .position(|z| (z * 100.).round() as u16 == percent)
        .map(Some)
        .ok_or_else(|| format!("{percent}% is not a page zoom stop"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_typed_stops_and_no_unused_inputs() {
        for (i, z) in PAGE_ZOOM_LADDER.iter().enumerate() {
            let value = format!("{:.0}", z * 100.);
            assert_eq!(argument(SET, value.as_bytes()), Ok(Some(i)));
        }
        for bad in [
            "", "149", "-1", "150.5", "true", "[150]", "150 150", r#""150""#, "{}",
        ] {
            assert!(argument(SET, bad.as_bytes()).is_err());
        }
        assert!(argument("page:zoom-in", b"150").is_err());
        assert!(argument("unknown", b"{}").is_err());
        assert_eq!(argument("page:zoom-reset", b""), Ok(None));
    }
}
