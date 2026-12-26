use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use document_host::mod_loader::ModCapability;
use document_host::{
    CapPermission, Fetching, Grant, NetFetcher, NetResponse, Quota, host_in_origins,
};
use mere_document_lanes::ResourceFetchPolicy;
use tokio::sync::{Semaphore, watch};

use super::{ModProjectHost, Project, lock, manifest};

const MAX_BODY: usize = 16 * 1024 * 1024;

pub struct ModNetwork {
    wire: Wire,
    limits: ResourceFetchPolicy,
    open: Semaphore,
}

enum Wire {
    Live(Arc<dyn netfetcher::Transport>),
    Offline(Arc<AtomicUsize>),
}

impl ModNetwork {
    pub fn new(transport: Arc<dyn netfetcher::Transport>, limits: ResourceFetchPolicy) -> Self {
        Self::over(Wire::Live(transport), limits)
    }

    pub fn offline(attempts: Arc<AtomicUsize>) -> Self {
        Self::over(Wire::Offline(attempts), ResourceFetchPolicy::default())
    }

    fn over(wire: Wire, limits: ResourceFetchPolicy) -> Self {
        let open = Semaphore::new(limits.max_concurrent_fetches.min(Semaphore::MAX_PERMITS));
        Self { wire, limits, open }
    }

    async fn get(&self, url: &str, sites: Arc<[String]>) -> Result<NetResponse, String> {
        let inner = match &self.wire {
            Wire::Live(inner) => inner.clone(),
            Wire::Offline(attempts) => {
                attempts.fetch_add(1, Ordering::Relaxed);
                return Err("Network acquisition is disabled in this receiver".into());
            },
        };
        let url = url::Url::parse(url).map_err(|e| e.to_string())?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(format!("{url} is not an http or https address"));
        }
        if self.limits.max_concurrent_fetches == 0 {
            return Err("the resource limits allow no fetches".into());
        }
        let _permit = self.open.acquire().await.map_err(|e| e.to_string())?;
        let cap = self.limits.max_response_bytes.min(MAX_BODY);
        let left = Arc::new(std::sync::Mutex::new(None));
        let context = netfetcher::FetchContext::permissive()
            .with_redirect_limit(self.limits.max_redirects)
            .with_response_max_body_bytes(cap)
            .with_transport(Arc::new(SiteTransport { sites, left: left.clone(), inner }));
        let mut request = netfetcher::Request::get(url.clone());
        request.credentials = netfetcher::Credentials::Omit;
        request.cache = netfetcher::CacheMode::NoStore;
        request.redirect = netfetcher::RedirectMode::Follow;
        let mut response = netfetcher::fetch(request, &context).await;
        if let Some(hop) = lock(&left).take() {
            return Err(format!("{url} redirects to {hop}, which is outside this mod's sites"));
        }
        if let Some(why) = &response.unreached {
            return Err(format!("{url} could not be reached: {why}"));
        }
        if response.is_network_error() {
            return Err(format!("{url} could not be reached"));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.body.next_chunk().await {
            let chunk = chunk.map_err(|e| format!("{url}: {e}"))?;
            if chunk.len() > cap.saturating_sub(body.len()) {
                return Err(format!("{url} answered with more than {cap} bytes"));
            }
            body.extend_from_slice(&chunk);
        }
        let text = body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&body);
        Ok(NetResponse {
            status: u32::from(response.status),
            content_type: response
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
                .map(|(_, value)| value.clone()),
            body: String::from_utf8_lossy(text).into_owned(),
        })
    }
}

struct SiteTransport {
    sites: Arc<[String]>,
    left: Arc<std::sync::Mutex<Option<String>>>,
    inner: Arc<dyn netfetcher::Transport>,
}

impl netfetcher::Transport for SiteTransport {
    fn send(&self, request: netfetcher::WireRequest) -> netfetcher::TransportFuture<'_> {
        let url = &request.url;
        let plain = matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none();
        if !plain || !host_in_origins(url.as_str(), &self.sites) {
            *lock(&self.left) = Some(url.host_str().unwrap_or(url.scheme()).to_string());
            return Box::pin(async { Err(netfetcher::WireError::Refused) });
        }
        self.inner.send(request)
    }

    fn network(&self) -> &Arc<netfetcher::Network> {
        self.inner.network()
    }

    fn network_changed(&self) {
        self.inner.network_changed();
    }
}

pub(super) struct NetGate(#[allow(dead_code, reason = "held, and dropped to close")] watch::Sender<()>);

struct SiteFetcher {
    network: Arc<ModNetwork>,
    sites: Arc<[String]>,
    gate: watch::Receiver<()>,
}

impl NetFetcher for SiteFetcher {
    fn fetch(&self, url: String) -> Fetching {
        let (network, sites) = (self.network.clone(), self.sites.clone());
        let mut gate = self.gate.clone();
        Box::pin(async move {
            tokio::select! {
                biased;
                _ = gate.changed() => Err("this mod's network access has ended".into()),
                answer = network.get(&url, sites) => answer,
            }
        })
    }
}

pub(super) struct NetAccess {
    pub fetcher: Option<Arc<dyn NetFetcher>>,
    pub sites: Vec<String>,
    pub gate: Option<NetGate>,
}

impl Project {
    pub(super) fn grant(&self) -> Grant {
        let net = self.manifest.capabilities.contains(&ModCapability::Network)
            && self.granted.contains(&ModCapability::Network);
        Grant {
            log: CapPermission::Allow,
            document: CapPermission::Allow,
            net: if net { CapPermission::Allow } else { CapPermission::Deny },
        }
    }

    pub(super) fn prune_grants(&mut self) {
        let (manifest, sites) = (&self.manifest, &self.granted_sites);
        let covered = manifest.document_script_origins.iter().all(|site| sites.contains(site));
        self.granted.retain(|c| {
            manifest.capabilities.contains(c) && (*c != ModCapability::Network || covered)
        });
    }
}

impl ModProjectHost {
    pub fn set_network(&self, network: ModNetwork) {
        let _ = self.network.set(Arc::new(network));
    }

    pub(super) fn quota(&self) -> Quota {
        let default = Quota::default();
        let fetch_wait: Duration =
            self.network.get().map_or(default.fetch_wait, |network| network.limits.timeout);
        Quota { fetch_wait, ..default }
    }

    pub(super) fn net_access(&self, p: &Project) -> NetAccess {
        let none = NetAccess { fetcher: None, sites: Vec::new(), gate: None };
        if p.grant().net != CapPermission::Allow {
            return none;
        }
        let sites = p.manifest.document_script_origins.clone();
        let Some(network) = self.network.get().cloned() else {
            return NetAccess { sites, ..none };
        };
        let (gate, watching) = watch::channel(());
        let fetcher = SiteFetcher { network, sites: sites.as_slice().into(), gate: watching };
        NetAccess { fetcher: Some(Arc::new(fetcher)), sites, gate: Some(NetGate(gate)) }
    }

    pub fn set_grant(&self, id: &str, capability: &str, granted: bool) -> Result<(), String> {
        let cap = manifest::capability(capability)?;
        self.with(id, |p, _| {
            if !p.manifest.capabilities.contains(&cap) {
                return Err(format!("{id} does not declare {capability} in mod.toml"));
            }
            p.granted.retain(|c| *c != cap);
            if granted {
                p.granted.push(cap);
            }
            if cap == ModCapability::Network {
                p.granted_sites =
                    if granted { p.manifest.document_script_origins.clone() } else { Vec::new() };
                if !granted {
                    p.gate = None;
                }
            }
            Ok(())
        })?;
        self.save_list(&lock(&self.state));
        Ok(())
    }
}
