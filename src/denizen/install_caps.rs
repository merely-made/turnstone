use super::*;

pub fn install_caps(rings: &[crate::ring::Ring], watched: Option<&Cap>) -> Vec<(Cap, Mode)> {
    let mut caps = vec![(world_cap(), Mode::Write), (read_cap(), Mode::Write)];
    if let Some(cap) = watched {
        caps.push((cap.clone(), Mode::Read));
    }
    caps.extend(
        rings
            .iter()
            .filter_map(|ring| ring.cap())
            .map(|cap| (cap, Mode::Write)),
    );
    caps
}
