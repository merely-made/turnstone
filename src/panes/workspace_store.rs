// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Versioned atomic sidecars.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, io, path::Path};
const VERSION: u32 = 2;
#[derive(Serialize, Deserialize)]
struct Saved<T> {
    version: u32,
    layout: T,
}
pub fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
pub fn write<T: Serialize>(target: &Path, layout: T) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&Saved {
        version: VERSION,
        layout,
    })
    .map_err(invalid)?;
    let tmp = target.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(tmp, target)
}
fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let saved: Saved<T> = serde_json::from_str(&fs::read_to_string(path)?).map_err(invalid)?;
    if saved.version != VERSION {
        return Err(invalid("Unsupported pane workspace version"));
    }
    Ok(saved.layout)
}
/// Refuses `old` with no `current` beside it, and `current` at an older
/// version. `old` beside a current file was already taken in, so it is spent.
pub fn refuse_old_form(dir: &Path, current: &str, old: &str) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let path = dir.join(current);
    let Ok(text) = fs::read_to_string(&path) else {
        let old = dir.join(old);
        return if !path.exists() && old.exists() {
            Err(crate::old_form::refusal(
                &old,
                "panes before the workspace file",
            ))
        } else {
            Ok(())
        };
    };
    match serde_json::from_str::<Version>(&text) {
        Ok(saved) if saved.version < VERSION => Err(crate::old_form::refusal(
            &path,
            "a pane workspace before version 2",
        )),
        _ => Ok(()),
    }
}
/// Like [`load`], for a layout that may name panes this build no longer has.
/// `retire` rewrites the saved JSON first (taking the retired panes out) and
/// hands what it removed to `finish`, which settles the typed layout and may
/// answer `None` when nothing is left of it.
pub fn load_retiring<T: DeserializeOwned, R>(
    dir: &Path,
    current: &str,
    retire: impl Fn(&mut serde_json::Value) -> R,
    finish: impl Fn(T, R) -> io::Result<Option<T>>,
) -> io::Result<Option<T>> {
    let path = dir.join(current);
    if !path.exists() {
        return Ok(None);
    }
    let mut saved: Saved<serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&path)?).map_err(invalid)?;
    if saved.version != VERSION {
        return Err(invalid("Unsupported pane workspace version"));
    }
    let retired = retire(&mut saved.layout);
    let layout = serde_json::from_value(saved.layout).map_err(invalid)?;
    finish(layout, retired)
}
pub fn load<T: DeserializeOwned>(
    dir: &Path,
    current: &str,
    validate: impl Fn(T) -> io::Result<T>,
) -> io::Result<Option<T>> {
    let path = dir.join(current);
    if !path.exists() {
        return Ok(None);
    }
    validate(read(&path)?).map(Some)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "outer-workspace-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn an_unreadable_or_unsupported_file_is_an_error_and_is_left_alone() {
        let dir = dir("refused");
        for saved in [
            "{bad",
            r#"{"version":1,"layout":[1]}"#,
            r#"{"version":3,"layout":[1]}"#,
        ] {
            fs::write(dir.join("new"), saved).unwrap();
            assert!(load::<Vec<u64>>(&dir, "new", Ok).is_err(), "{saved}");
            assert_eq!(fs::read_to_string(dir.join("new")).unwrap(), saved);
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_layout_that_fails_validation_is_an_error() {
        let dir = dir("invalid");
        write(&dir.join("new"), vec![1u64]).unwrap();
        assert!(load::<Vec<u64>>(&dir, "new", |_| Err(invalid("Invalid pane identity"))).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn absent_files_remain_absent() {
        let dir = dir("absent");
        assert!(load::<Vec<u64>>(&dir, "new", Ok).unwrap().is_none());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_saved_layout_loads_at_version_2() {
        let dir = dir("v2");
        write(&dir.join("new"), vec![Some(9u64), None]).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("new")).unwrap()).unwrap();
        assert_eq!(saved["version"], 2);
        assert_eq!(
            load::<Vec<Option<u64>>>(&dir, "new", Ok).unwrap(),
            Some(vec![Some(9), None])
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
