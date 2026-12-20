use super::*;

impl Deref for GraphRuntimePool {
    type Target = Canvas;

    fn deref(&self) -> &Self::Target {
        self.active_canvas()
    }
}
