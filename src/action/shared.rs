use super::*;

pub(super) fn shared(action: Action) -> (&'static str, Action) {
    let label = shared_label(&action).expect("a shared verb has a catalogue id and label");
    (label, action)
}
