#[derive(Default)]
pub(super) struct HostFileDrag {
    pub(super) files: Vec<std::path::PathBuf>,
    pub(super) target: Option<uuid::Uuid>,
}
