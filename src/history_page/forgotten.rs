use std::collections::BTreeMap;
use std::path::Path;

const FILE_NAME: &str = "forgotten-sites.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ForgottenSites {
    #[serde(default)]
    entries: BTreeMap<String, u64>,
}

fn site_keys(address: &str) -> Vec<String> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(parsed) = url::Url::parse(trimmed)
        && let Some(host) = parsed.host_str()
    {
        let scheme = parsed.scheme().to_ascii_lowercase();
        let host = host.to_ascii_lowercase();
        let origin = match parsed.port() {
            Some(port) => format!("{scheme}://{host}:{port}"),
            None => format!("{scheme}://{host}"),
        };
        return vec![origin, host];
    }
    vec![trimmed.to_ascii_lowercase()]
}

fn primary_key(origin: &str) -> Option<String> {
    let trimmed = origin.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(parsed) = url::Url::parse(trimmed)
        && let Some(host) = parsed.host_str()
    {
        let scheme = parsed.scheme().to_ascii_lowercase();
        let host = host.to_ascii_lowercase();
        return Some(match parsed.port() {
            Some(port) => format!("{scheme}://{host}:{port}"),
            None => format!("{scheme}://{host}"),
        });
    }
    Some(trimmed.to_ascii_lowercase())
}

impl ForgottenSites {
    pub(crate) fn load(data_root: &Path) -> Self {
        if data_root.as_os_str().is_empty() {
            return Self::default();
        }
        let path = data_root.join(FILE_NAME);
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub(crate) fn record_forget(data_root: &Path, origin: &str, at_ms: u64) {
        if data_root.as_os_str().is_empty() {
            return;
        }
        let Some(key) = primary_key(origin) else {
            return;
        };
        let mut current = Self::load(data_root);
        let entry = current.entries.entry(key).or_insert(0);
        *entry = (*entry).max(at_ms.max(1));
        if let Ok(bytes) = serde_json::to_vec_pretty(&current) {
            let _ = crate::session_graph_file::write_bytes_with_backup(
                &data_root.join(FILE_NAME),
                &bytes,
            );
        }
    }

    pub(crate) fn is_forgotten(&self, url: &str, at_ms: u64) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        for key in site_keys(url) {
            if let Some(&forgotten_at) = self.entries.get(&key)
                && (at_ms == 0 || at_ms <= forgotten_at)
            {
                return true;
            }
        }
        false
    }
}
