use super::*;

pub(crate) fn owner(host: &str, workspace: Uuid, session: Uuid) -> Owner {
    Owner {
        host: host.into(),
        workspace: workspace.to_string(),
        session: session.to_string(),
    }
}
