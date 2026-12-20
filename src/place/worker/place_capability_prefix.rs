use super::*;

pub fn place_capability_prefix() -> String {
    cap_path(&Cap::scope("commons").expect("the `commons` scope is well formed"))
}
