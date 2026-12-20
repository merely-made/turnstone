use super::*;

pub(crate) trait NodeSessions {
    fn session(&self, node: &uuid::Uuid) -> Option<&dyn DocumentSession<Scene>>;
    fn session_mut(&mut self, node: &uuid::Uuid) -> Option<&mut dyn DocumentSession<Scene>>;
    fn sessions(&self) -> impl Iterator<Item = &dyn DocumentSession<Scene>>;
}
