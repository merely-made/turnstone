use super::*;

impl DerefMut for GraphRuntimePool {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.active_canvas_mut()
    }
}
