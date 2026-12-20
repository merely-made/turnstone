#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicronFormStage {
    Action,
    Field(usize),
    Confirm,
}
