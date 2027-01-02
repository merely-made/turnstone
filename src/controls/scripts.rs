//! Only projects created by this editor are writable. The pack host owns admission,
//! invocation, content pinning and permission checks. Compiling a draft is inert.
use super::personal::Personal;
use crate::command_packs::Level;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "script_definition.rs"]
mod definition;
pub(crate) use definition::Script;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Script {
    fn path(&self, personal: &Personal) -> Result<PathBuf, String> {
        let hex = self
            .id
            .strip_prefix("personal-")
            .and_then(|s| s.strip_suffix(":run"))
            .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("Installed packs are read-only here")?;
        let root = personal
            .root()
            .ok_or("Missing profile")?
            .join("personal-commands");
        let path = root.join(hex);
        if root.is_symlink() || path.is_symlink() {
            return Err("Linked project refused".into());
        }
        Ok(path)
    }
    pub fn read(personal: &Personal, id: &str) -> Result<Self, String> {
        let mut script = Self {
            id: id.into(),
            ..Self::new()
        };
        let dir = script.path(personal)?;
        let manifest = fs::read_to_string(dir.join("mod.toml")).map_err(error)?;
        let v: toml::Value = toml::from_str(&manifest).map_err(error)?;
        script.name = v
            .get("display_name")
            .and_then(|s| s.as_str())
            .ok_or("Missing name")?
            .into();
        script.grants = v
            .get("grants")
            .and_then(|v| v.get("commands"))
            .and_then(|v| v.as_array())
            .ok_or("Missing grants")?
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        script.source = Self::authored(fs::read_to_string(dir.join("action.lua")).map_err(error)?);
        if script.manifest() != manifest {
            return Err("This command was edited outside Customize".into());
        }
        Ok(script)
    }
    fn manifest(&self) -> String {
        let name = toml::Value::String(self.name.clone());
        let grants = toml::Value::Array(
            self.grants
                .split_whitespace()
                .map(|s| toml::Value::String(s.into()))
                .collect(),
        );
        let id = &self.id;
        let pack = id.trim_end_matches(":run");
        format!(
            r#"abi = 1
mod_id = "{pack}"
display_name = {name}
mod_type = "lua"

[grants]
commands = {grants}

[[contributes]]
kind = "command"
id = "{id}"
label = {name}
effect = "Curation"
source = "action.lua"
"#
        )
    }
    fn write(&self, dir: &Path) -> Result<(), String> {
        for (name, text) in [
            ("action.lua", self.program()),
            ("mod.toml", self.manifest()),
        ] {
            use std::io::Write;
            let mut file = tempfile::NamedTempFile::new_in(dir).map_err(error)?;
            file.write_all(text.as_bytes()).map_err(error)?;
            file.persist(dir.join(name)).map_err(error)?;
        }
        Ok(())
    }
    pub fn admit(&self, personal: &Personal, original: Option<&Self>) -> Result<(), String> {
        self.validate()?;
        let host = personal.packs().ok_or("Command runtime unavailable")?;
        let dir = self.path(personal)?;
        let pack = self.id.trim_end_matches(":run");
        let commands = personal.commands();
        for grant in self.grants.split_whitespace() {
            if !commands.contains_key(grant)
                && !(grant == super::page_zoom::SET && commands.contains_key("page:zoom-reset"))
            {
                return Err(format!("Unavailable permission: {grant}"));
            }
        }
        if let Some(old) = original {
            if old.id != self.id
                || Self::read(personal, &self.id)? != *old
                || !commands.contains_key(&self.id)
            {
                return Err("This command changed or was withdrawn. Reopen before editing.".into());
            }
            if let Err(reason) = self.write(&dir).and_then(|_| host.reload(pack)) {
                old.write(&dir)?;
                return Err(reason);
            }
        } else {
            if commands.contains_key(&self.id) {
                return Err("Command already exists".into());
            }
            fs::create_dir_all(dir.parent().ok_or("Missing profile")?).map_err(error)?;
            fs::create_dir(&dir).map_err(error)?;
            if let Err(reason) = self
                .write(&dir)
                .and_then(|_| host.install(&dir, Level::Conformant).map(|_| ()))
            {
                for name in ["action.lua", "mod.toml"] {
                    let _ = fs::remove_file(dir.join(name));
                }
                let _ = fs::remove_dir(dir);
                return Err(reason);
            }
        }
        Ok(())
    }
}
