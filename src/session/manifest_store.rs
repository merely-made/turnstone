use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pandect::SessionId;

use pandect::manifest::GraphSessionManifest;

pub const MANIFEST_FILE: &str = "manifest.json";

pub const TRASH_DIR: &str = ".trash";

#[derive(Default)]
pub struct ManifestStore {
    manifests: HashMap<SessionId, GraphSessionManifest>,
    dirty: HashSet<SessionId>,
    root: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct LoadReport {
    pub loaded: Vec<SessionId>,
    pub failed: Vec<LoadFailure>,
}

#[derive(Debug)]
pub struct LoadFailure {
    pub dir_name: String,
    pub reason: String,
}

impl ManifestStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self {
            manifests: HashMap::new(),
            dirty: HashSet::new(),
            root: Some(root.into()),
        }
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn set_root(&mut self, root: impl Into<PathBuf>) {
        self.root = Some(root.into());
    }

    pub fn get(&self, id: SessionId) -> Option<&GraphSessionManifest> {
        self.manifests.get(&id)
    }

    pub fn get_mut(&mut self, id: SessionId) -> Option<&mut GraphSessionManifest> {
        self.manifests.get_mut(&id)
    }

    pub fn update(&mut self, id: SessionId, f: impl FnOnce(&mut GraphSessionManifest)) -> bool {
        let Some(m) = self.manifests.get_mut(&id) else {
            return false;
        };
        f(m);
        m.touch();
        self.dirty.insert(id);
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = (SessionId, &GraphSessionManifest)> {
        self.manifests.iter().map(|(k, v)| (*k, v))
    }

    pub fn len(&self) -> usize {
        self.manifests.len()
    }

    pub fn is_empty(&self) -> bool {
        self.manifests.is_empty()
    }

    pub fn insert(&mut self, manifest: GraphSessionManifest) -> Option<GraphSessionManifest> {
        let id = manifest.session_id;
        self.dirty.insert(id);
        self.manifests.insert(id, manifest)
    }

    pub fn remove(&mut self, id: SessionId) -> Option<GraphSessionManifest> {
        self.dirty.remove(&id);
        self.manifests.remove(&id)
    }

    pub fn mark_dirty(&mut self, id: SessionId) {
        if self.manifests.contains_key(&id) {
            self.dirty.insert(id);
        }
    }

    pub fn is_dirty(&self, id: SessionId) -> bool {
        self.dirty.contains(&id)
    }

    pub fn dirty_count(&self) -> usize {
        self.dirty.len()
    }

    pub fn load_from_disk(&mut self, root: impl Into<PathBuf>) -> io::Result<LoadReport> {
        let root = root.into();
        self.root = Some(root.clone());
        let mut report = LoadReport::default();
        if !root.exists() {
            return Ok(report);
        }
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(dir_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if dir_name == TRASH_DIR {
                continue;
            }
            let manifest_path = path.join(MANIFEST_FILE);
            if !manifest_path.exists() {
                report.failed.push(LoadFailure {
                    dir_name: dir_name.to_string(),
                    reason: "manifest.json missing".to_string(),
                });
                continue;
            }
            match fs::read_to_string(&manifest_path)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    serde_json::from_str::<GraphSessionManifest>(&text).map_err(|e| e.to_string())
                }) {
                Ok(manifest) => {
                    let id = manifest.session_id;
                    self.manifests.insert(id, manifest);
                    report.loaded.push(id);
                },
                Err(reason) => {
                    report.failed.push(LoadFailure {
                        dir_name: dir_name.to_string(),
                        reason,
                    });
                },
            }
        }
        Ok(report)
    }

    pub fn flush_dirty(&mut self) -> io::Result<usize> {
        let root = self.root.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "ManifestStore::flush_dirty called with no bound root",
            )
        })?;
        let to_flush: Vec<SessionId> = self.dirty.iter().copied().collect();
        let mut written = 0;
        for id in to_flush {
            let Some(manifest) = self.manifests.get(&id) else {
                self.dirty.remove(&id);
                continue;
            };
            let session_dir = root.join(id.as_uuid().to_string());
            fs::create_dir_all(&session_dir)?;
            let manifest_path = session_dir.join(MANIFEST_FILE);
            let json = serde_json::to_string_pretty(manifest)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            let tmp_path = session_dir.join(format!("{MANIFEST_FILE}.tmp"));
            fs::write(&tmp_path, json)?;
            fs::rename(&tmp_path, &manifest_path)?;
            self.dirty.remove(&id);
            written += 1;
        }
        Ok(written)
    }

    pub fn move_to_trash(&mut self, id: SessionId) -> io::Result<bool> {
        let root = self.root.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "ManifestStore::move_to_trash called with no bound root",
            )
        })?;
        let removed_in_memory = self.remove(id).is_some();
        let source = root.join(id.as_uuid().to_string());
        if !source.exists() {
            return Ok(removed_in_memory);
        }
        let trash_root = root.join(TRASH_DIR);
        fs::create_dir_all(&trash_root)?;
        let target = trash_root.join(id.as_uuid().to_string());
        let target = if target.exists() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            trash_root.join(format!("{}-{stamp}", id.as_uuid()))
        } else {
            target
        };
        fs::rename(&source, &target)?;
        Ok(true)
    }

    pub fn list_trash(&self) -> Vec<GraphSessionManifest> {
        let Some(root) = &self.root else {
            return Vec::new();
        };
        let trash_root = root.join(TRASH_DIR);
        let Ok(entries) = fs::read_dir(&trash_root) else {
            return Vec::new();
        };
        let mut found: Vec<(std::time::SystemTime, GraphSessionManifest)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Ok(text) = fs::read_to_string(path.join(MANIFEST_FILE)) else {
                continue;
            };
            let Ok(manifest) = serde_json::from_str::<GraphSessionManifest>(&text) else {
                continue;
            };
            let when = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            found.push((when, manifest));
        }
        found.sort_by(|(a, _), (b, _)| b.cmp(a));
        found.into_iter().map(|(_, m)| m).collect()
    }

    pub fn restore_from_trash(&mut self, id: SessionId) -> io::Result<bool> {
        let root = self.root.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "ManifestStore::restore_from_trash called with no bound root",
            )
        })?;
        let trash_root = root.join(TRASH_DIR);
        let prefix = id.as_uuid().to_string();
        let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&trash_root) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name == prefix || name.starts_with(&format!("{prefix}-")) {
                    let when = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    candidates.push((when, path));
                }
            }
        }
        candidates.sort_by(|(a, _), (b, _)| b.cmp(a));
        let Some((_, source)) = candidates.into_iter().next() else {
            return Ok(false);
        };
        let target = root.join(&prefix);
        if target.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "a live session directory already occupies this id",
            ));
        }
        fs::rename(&source, &target)?;
        let text = fs::read_to_string(target.join(MANIFEST_FILE))?;
        let manifest: GraphSessionManifest = serde_json::from_str(&text)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        self.manifests.insert(manifest.session_id, manifest);
        Ok(true)
    }
}

#[cfg(test)]
#[path = "manifest_store/tests.rs"]
mod tests;
