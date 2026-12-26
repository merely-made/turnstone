use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use fetch::Network;
use fetch::network_choice::{
    FixedProxies, RUNS_SCRIPTS, SystemSettings, network_choice, read_name_service, read_proxy,
    read_proxy_script,
};
use pandect::{ApplicationSettings, FixedProxySettings, NetworkSettings, ProxyChoice};
use serde::Deserialize;
use url::Url;

pub(crate) const SECTION: &str = "network";
const CATALOGUE: &str = include_str!("../application/name_services.toml");
const NO_LOGIN: &str = "Turnstone keeps no names or passwords of proxies.";
const READ_AGAIN: Duration = Duration::from_secs(2);

static OFFERED: LazyLock<Catalogue> = LazyLock::new(|| {
    toml::from_str(CATALOGUE).expect("application/name_services.toml lists name services")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    service: Vec<NameService>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameService {
    pub name: String,
    pub about: String,
    pub address: String,
}

pub fn name_services() -> &'static [NameService] {
    &OFFERED.service
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Offline(bool),
    Proxy(ProxyChoice),
    Fixed(FixedProxySettings),
    Script(String),
    ScriptOrDirect(bool),
    Names(bool),
    NameService(String),
    NamesOrSystem(bool),
}

impl Command {
    pub fn change(&self, settings: &mut ApplicationSettings) -> Result<(), String> {
        let network = &mut settings.network;
        match self {
            Self::Show => {},
            Self::Offline(on) => network.offline = *on,
            Self::Proxy(choice) => {
                check_kept(network, *choice)?;
                network.proxy = *choice;
            },
            Self::Fixed(typed) => {
                check_fixed(typed)?;
                network.fixed = FixedProxySettings {
                    address: typed.address.trim().to_owned(),
                    for_https: typed.for_https.trim().to_owned(),
                    except: typed.except.trim().to_owned(),
                };
                network.proxy = ProxyChoice::Fixed;
            },
            Self::Script(address) => {
                check_script(address)?;
                address.trim().clone_into(&mut network.script.address);
                network.proxy = ProxyChoice::Script;
            },
            Self::ScriptOrDirect(on) => network.script.or_direct = *on,
            Self::Names(on) => {
                if *on {
                    check_service(&network.names.service)?;
                }
                network.names.on = *on;
            },
            Self::NameService(address) => {
                check_service(address)?;
                address.trim().clone_into(&mut network.names.service);
                network.names.on = true;
            },
            Self::NamesOrSystem(on) => network.names.or_system = *on,
        }
        Ok(())
    }
}

pub fn check_kept(kept: &NetworkSettings, choice: ProxyChoice) -> Result<(), &'static str> {
    match choice {
        ProxyChoice::System | ProxyChoice::None => Ok(()),
        ProxyChoice::Fixed => check_fixed(&kept.fixed),
        ProxyChoice::Script => check_script(&kept.script.address),
    }
}

pub fn check_fixed(typed: &FixedProxySettings) -> Result<(), &'static str> {
    check_proxy(&typed.address)?;
    match typed.for_https.trim() {
        "" => Ok(()),
        address => check_proxy(address),
    }
}

fn check_proxy(typed: &str) -> Result<(), &'static str> {
    let proxy = read_proxy(typed).ok_or("This is not the address of a proxy.")?;
    match proxy.login {
        Some(_) => Err(NO_LOGIN),
        None => Ok(()),
    }
}

pub fn check_script(typed: &str) -> Result<(), &'static str> {
    let address = read_proxy_script(typed).ok_or("This is not the address of a proxy script.")?;
    check_login(&address)
}

pub fn check_service(typed: &str) -> Result<(), &'static str> {
    let address =
        read_name_service(typed).ok_or("This is not the https address of a name service.")?;
    check_login(&address)
}

fn check_login(address: &Url) -> Result<(), &'static str> {
    match address.username().is_empty() && address.password().is_none() {
        true => Ok(()),
        false => Err(NO_LOGIN),
    }
}

pub(crate) fn is_out_of_reach(network: &Network, address: &str) -> bool {
    Url::parse(address).is_ok_and(|address| {
        matches!(address.scheme(), "http" | "https" | "ws" | "wss") && !network.reaches(&address)
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub chosen: NetworkSettings,
    pub computer: String,
    pub held_offline: bool,
    pub web_views: Vec<String>,
}

impl Listing {
    pub fn offline(&self) -> bool {
        self.held_offline || self.chosen.offline
    }

    pub fn proxy_in_use(&self) -> String {
        let chosen = &self.chosen;
        if check_kept(chosen, chosen.proxy).is_err() {
            return "The address typed here can't be read, so no website opens.".to_owned();
        }
        match chosen.proxy {
            ProxyChoice::System => self.computer.clone(),
            ProxyChoice::None => "Websites are reached without a proxy.".to_owned(),
            ProxyChoice::Fixed => match chosen.fixed.for_https.as_str() {
                "" => format!("Proxy in use: {}", chosen.fixed.address),
                secure => format!(
                    "Proxies in use: {}, and {secure} for https pages",
                    chosen.fixed.address
                ),
            },
            ProxyChoice::Script if !RUNS_SCRIPTS => {
                "This build of Turnstone runs no proxy scripts, so no website opens.".to_owned()
            },
            ProxyChoice::Script => format!("Proxy script in use: {}", chosen.script.address),
        }
    }

    pub fn names_in_use(&self) -> String {
        let names = &self.chosen.names;
        if !names.on {
            return "This computer looks up the names of websites.".to_owned();
        }
        let mut offered = name_services().iter();
        match offered.find(|service| service.address == names.service) {
            Some(service) => format!("{} looks up the names of websites.", service.name),
            None => format!("The names of websites are looked up at {}", names.service),
        }
    }
}

pub struct Reach {
    network: Arc<Network>,
    chosen: NetworkSettings,
    computer: Option<(Instant, String)>,
}

impl Reach {
    pub fn open(network: Arc<Network>, chosen: &NetworkSettings) -> Self {
        let reach = Self {
            network,
            chosen: chosen.clone(),
            computer: None,
        };
        reach.apply();
        reach
    }

    pub fn network(&self) -> &Arc<Network> {
        &self.network
    }

    pub fn follow(&mut self, chosen: &NetworkSettings) -> bool {
        if self.chosen == *chosen {
            return false;
        }
        self.chosen = chosen.clone();
        self.apply();
        true
    }

    fn apply(&self) {
        let mut chosen = self.chosen.clone();
        chosen.offline |= crate::offline::enabled();
        self.network.choose(network_choice(&chosen));
    }

    pub fn listing(&mut self) -> Listing {
        let computer = match self.chosen.proxy {
            ProxyChoice::System => self.computers_own(),
            _ => String::new(),
        };
        Listing {
            chosen: self.chosen.clone(),
            computer,
            held_offline: crate::offline::enabled(),
            web_views: Vec::new(),
        }
    }

    fn computers_own(&mut self) -> String {
        if let Some((read, text)) = &self.computer
            && read.elapsed() < READ_AGAIN
        {
            return text.clone();
        }
        let text = describe(&SystemSettings::now());
        self.computer = Some((Instant::now(), text.clone()));
        text
    }
}

fn describe(computer: &SystemSettings) -> String {
    match computer {
        SystemSettings::Fixed(proxies) if proxies.is_empty() => {
            "This computer uses no proxy.".to_owned()
        },
        SystemSettings::Fixed(proxies) => format!("This computer uses {}", named(proxies)),
        SystemSettings::Script(address, _) => {
            let mut address = address.clone();
            let _ = address.set_username("");
            let _ = address.set_password(None);
            match RUNS_SCRIPTS {
                true => format!("This computer uses the proxy script {address}"),
                false => format!(
                    "This computer uses the proxy script {address}, which this build of Turnstone can't run."
                ),
            }
        },
        SystemSettings::Desktop => {
            "This computer's desktop says for each address whether a proxy is used.".to_owned()
        },
    }
}

fn named(proxies: &FixedProxies) -> String {
    let kinds = [
        (&proxies.plain, "http pages"),
        (&proxies.secure, "https pages"),
        (&proxies.other, "everything else"),
    ];
    let used: Vec<_> = kinds
        .into_iter()
        .filter_map(|(proxy, kind)| Some((proxy.as_ref()?.to_string(), kind)))
        .collect();
    let one = used.iter().all(|(proxy, _)| *proxy == used[0].0);
    if one && (proxies.other.is_some() || used.len() > 1) {
        return format!("the proxy {}", used[0].0);
    }
    let each: Vec<_> = used
        .iter()
        .map(|(proxy, kind)| format!("{proxy} for {kind}"))
        .collect();
    let noun = if one { "proxy" } else { "proxies" };
    format!("the {noun} {}", each.join(", "))
}

#[cfg(test)]
#[path = "network/tests.rs"]
mod tests;
