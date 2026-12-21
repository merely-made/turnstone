use super::{Application, Change};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

impl Application {
    fn minimums_path(&self, profile: &Path) -> PathBuf {
        let key = blake3::hash(self.workspace_key().as_bytes()).to_hex();
        profile.join("pane-minimums").join(format!("{key}.json"))
    }

    pub(crate) fn restore_profile_minimums(&mut self, profile: &Path) {
        let stored = match std::fs::read_to_string(self.minimums_path(profile)) {
            Ok(data) => Ok(Some(data)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        };
        self.load_pane_minimums(stored);
    }

    pub(crate) fn save_profile_minimum(
        &mut self,
        profile: &Path,
        change: Change,
    ) -> Result<(), String> {
        let target = self.minimums_path(profile);
        self.set_pane_minimum(change, |data| {
            write(&target, data).map_err(|e| e.to_string())
        })
    }
}

fn write(path: &Path, data: &str) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(data.as_bytes())?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{STOCK, Selection, kind};

    fn open(root: &Path, project: &str, workspace: &str) -> Application {
        let source = STOCK
            .replace(r#"id = "turnstone""#, &format!(r#"id = "{project}""#))
            .replace("main", workspace);
        let mut app = Selection::host(&source).unwrap().prepare("start").unwrap();
        app.restore_profile_minimums(root);
        app
    }

    fn set(app: &mut Application, root: &Path, size: Option<&str>) -> Result<(), String> {
        let change = Change {
            workspace: app.workspace_key(),
            kind: kind::GRAPH.into(),
            value: size.map(|s| s.parse().unwrap()),
        };
        app.save_profile_minimum(root, change)
    }

    #[test]
    fn preference_survives_reopen_only_for_the_same_project_workspace_and_profile() {
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path();
        let mut app = open(root, "turnstone", "main");
        assert!(!app.minimums_path(root).exists());
        set(&mut app, root, Some("390x171")).unwrap();
        let mut reopened = open(root, "turnstone", "main");
        assert_eq!(reopened.pane_minimums()[kind::GRAPH].width, 390);
        assert!(open(root, "elsewhere", "main").pane_minimums().is_empty());
        assert!(open(root, "turnstone", "other").pane_minimums().is_empty());
        assert!(
            open(&root.join("another"), "turnstone", "main")
                .pane_minimums()
                .is_empty()
        );
        set(&mut reopened, root, None).unwrap();
        assert!(open(root, "turnstone", "main").pane_minimums().is_empty());
    }

    #[test]
    fn failed_writes_and_malformed_records_leave_personal_sizes_intact() {
        let profile = tempfile::tempdir().unwrap();
        let root = profile.path();
        let mut app = open(root, "turnstone", "main");
        let path = app.minimums_path(root);
        std::fs::create_dir_all(&path).unwrap();
        assert!(set(&mut app, root, Some("480x140")).is_err());
        assert!(app.pane_minimums().is_empty());
        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, "{bad").unwrap();
        let mut broken = open(root, "turnstone", "main");
        assert!(set(&mut broken, root, Some("333x120")).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "{bad");
    }
}
