#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmolwebSubmissionStage {
    Body,
    Mime,
    Token,
    Confirm,
}
