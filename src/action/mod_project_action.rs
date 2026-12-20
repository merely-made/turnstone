#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModProjectAction {
    Create { from: Option<String> },
    Open { path: String, dev: bool },
    Check(String),
    Build(String),
    Attach(String),
    AttachPage(String),
    RunFixtures(String),
    Reload(String),
    Rollback(String),
    Detach(String),
    SetLevel { id: String, dev: bool },
    SetGrant { id: String, capability: String, granted: bool },
    SetClaimed { id: String, media_type: String, on: bool },
    View(String),
    Uninstall(String),
    Turn { id: String, kind: String, payload: String },
}
