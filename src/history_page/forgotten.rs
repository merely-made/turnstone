use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use pandect::PersonaId;

const FILE_NAME: &str = "forgotten-sites.json";
static WRITING: Mutex<()> = Mutex::new(());

type Sites = BTreeMap<String, u64>;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSites {
    personas: BTreeMap<String, Sites>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ForgottenSites {
    entries: Sites,
}

fn origin_and_host(address: &str) -> Option<(String, String)> {
    let parsed = url::Url::parse(address).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let scheme = parsed.scheme().to_ascii_lowercase();
    let origin = match parsed.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    };
    Some((origin, host))
}

fn site_key(origin: &str) -> Option<String> {
    let origin = origin.trim();
    match origin_and_host(origin) {
        Some((origin, _)) => Some(origin),
        None => (!origin.is_empty()).then(|| origin.to_ascii_lowercase()),
    }
}

fn file(data_root: &Path) -> Option<PathBuf> {
    (!data_root.as_os_str().is_empty()).then(|| data_root.join(FILE_NAME))
}

fn read(path: &Path) -> Result<SavedSites, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(SavedSites::default()),
        Err(error) => Err(error.to_string()),
    }
}

fn write(path: &Path, saved: &SavedSites) -> Result<(), String> {
    if saved.personas.is_empty() {
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        };
    }
    let bytes = serde_json::to_vec_pretty(saved).map_err(|error| error.to_string())?;
    crate::session_graph_file::write_bytes(path, &bytes).map_err(|error| error.to_string())
}

impl ForgottenSites {
    pub(crate) fn load(data_root: &Path, persona: PersonaId) -> Result<Self, String> {
        let Some(path) = file(data_root) else {
            return Ok(Self::default());
        };
        let mut saved = read(&path)?;
        let entries = saved.personas.remove(&persona.as_uuid().to_string());
        Ok(Self {
            entries: entries.unwrap_or_default(),
        })
    }

    pub(crate) fn record_forget(
        data_root: &Path,
        persona: PersonaId,
        origin: &str,
        at_ms: u64,
    ) -> Result<(), String> {
        let (Some(path), Some(key)) = (file(data_root), site_key(origin)) else {
            return Ok(());
        };
        let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut saved = read(&path)?;
        let sites = saved.personas.entry(persona.as_uuid().to_string()).or_default();
        let forgotten_at = sites.entry(key).or_insert(0);
        *forgotten_at = (*forgotten_at).max(at_ms.max(1));
        write(&path, &saved)
    }

    pub(crate) fn drop_unheld(
        &self,
        data_root: &Path,
        persona: PersonaId,
        held: &BTreeSet<String>,
    ) -> Result<(), String> {
        let Some(path) = file(data_root) else {
            return Ok(());
        };
        if self.entries.keys().all(|site| held.contains(site)) {
            return Ok(());
        }
        let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut saved = read(&path)?;
        let persona = persona.as_uuid().to_string();
        let Some(sites) = saved.personas.get_mut(&persona) else {
            return Ok(());
        };
        sites.retain(|site, at| held.contains(site) || self.entries.get(site) != Some(at));
        if sites.is_empty() {
            saved.personas.remove(&persona);
        }
        write(&path, &saved)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn forgets(&self, url: &str, at_ms: u64) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let keys = match origin_and_host(url.trim()) {
            Some((origin, host)) => vec![origin, host],
            None => vec![url.trim().to_ascii_lowercase()],
        };
        keys.into_iter().find(|key| {
            self.entries
                .get(key)
                .is_some_and(|forgotten_at| at_ms == 0 || at_ms <= *forgotten_at)
        })
    }

    pub(crate) fn is_forgotten(&self, url: &str, at_ms: u64) -> bool {
        self.forgets(url, at_ms).is_some()
    }
}
