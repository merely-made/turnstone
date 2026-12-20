use super::*;

impl Drop for InterceptionPage {
    fn drop(&mut self) {
        self.lifetime.lock().unwrap().push("drop".into());
    }
}
