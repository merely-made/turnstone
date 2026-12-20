use super::*;

pub(super) type Wake = Arc<dyn Fn() + Send + Sync>;
