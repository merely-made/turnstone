use super::*;

pub(super) fn install_destination_then_acknowledge<T, E>(
    install: impl FnOnce(),
    acknowledge: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    install();
    acknowledge()
}
