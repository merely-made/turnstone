use super::*;

pub(super) fn chrome_logic(slot: usize) -> impl FnMut(&ChromeState) -> ChromeView {
    move |state| window_chrome_view(state, slot)
}
