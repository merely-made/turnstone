use super::{ModProjectHost, lock};

impl ModProjectHost {
    pub fn uninstall(&self, id: &str) -> Result<(), String> {
        let mut state = lock(&self.state);
        let mut project = state
            .projects
            .remove(id)
            .ok_or_else(|| format!("no mod project {id}"))?;
        project.release();
        self.save_list(&state);
        Ok(())
    }
}
