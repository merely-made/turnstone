use super::*;

pub(super) fn update(state: &Mutex<ClientSnapshot>, wake: &Wake, mut next: ClientSnapshot) {
    let mut current = state.lock().unwrap();
    next.revision = current.revision;
    if *current != next {
        next.revision += 1;
        *current = next;
        drop(current);
        wake();
    }
}
