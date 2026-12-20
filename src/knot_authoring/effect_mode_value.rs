use super::*;

pub(super) fn effect_mode_value(mode: &str) -> knot::KnotEffectMode {
    match mode {
        "auto" => knot::KnotEffectMode::Auto,
        "ask" => knot::KnotEffectMode::Ask,
        _ => knot::KnotEffectMode::Never,
    }
}
