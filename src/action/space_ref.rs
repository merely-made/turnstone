#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceRef {
    Primary,
    Lens(usize),
}
