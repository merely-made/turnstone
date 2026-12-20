use super::*;

impl Drop for ConformanceDriver {
    fn drop(&mut self) {
        self.release_member();
        release(&self.founder.0);
    }
}
