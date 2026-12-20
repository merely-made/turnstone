use super::*;

pub(super) enum PlannedLayer {
    Scene(PlannedScene),
    Imported(CompositeLayer),
}
