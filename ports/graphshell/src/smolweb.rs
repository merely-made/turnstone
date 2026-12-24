use page_load::wire::{
    Answer, MAX_URL_BYTES, Outcome, READ_PATH, ReadRequest, RefusalReason, WireLimits, nomadnet,
};
use serde::{Deserialize, Serialize};
use url::Url;

mod keep;
pub use keep::{
    KeptRead, ReadRoute, SMOLWEB_FACET, forget_read, keep_read, load_read, read_route, readable,
};
#[cfg(feature = "signed-clips")]
pub(crate) use keep::created_here_only;

mod show;
pub use show::{shown_document, shown_markdown, shown_menu, shown_micron};

pub const MAX_PAGE_BYTES: usize = 1024 * 1024;
const MAX_SERVICES: usize = 32;
pub const THIS_DEVICE: &str = "device:";
const FRIEND: &str = "friend:";
const PERMISSION_ID_CHARS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Gateway {
    pub name: String,
    pub operator: String,
    pub endpoint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchService {
    pub name: String,
    pub operator: String,
    pub address: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Services {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_page: Option<String>,
    pub gateways: Vec<Gateway>,
    pub searches: Vec<SearchService>,
    pub clip_hosts: Vec<Gateway>,
}

fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => name == "localhost",
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

fn plain_address(text: &str) -> Result<String, String> {
    let url = Url::parse(text).map_err(|error| format!("{text}: {error}"))?;
    if !safe_to_ask(&url) {
        return Err(format!("{text} needs an https address"));
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(format!("{text} holds more than an address"));
    }
    Ok(url.into())
}

pub(crate) fn safe_to_ask(url: &Url) -> bool {
    url.scheme() == "https" || (url.scheme() == "http" && loopback(url))
}

impl Gateway {
    pub fn is_this_device(&self) -> bool {
        self.endpoint == THIS_DEVICE
    }

    /// The permission to use, when a friend's computer reads.
    pub fn friend(&self) -> Option<&str> {
        self.endpoint.strip_prefix(FRIEND)
    }

    pub fn read_url(&self) -> Result<String, String> {
        Ok(format!("{}{READ_PATH}", self.base_url()?.trim_end_matches('/')))
    }

    pub fn base_url(&self) -> Result<String, String> {
        plain_address(&self.endpoint)
    }
}

impl SearchService {
    pub fn address_for(&self, query: &str) -> Result<String, String> {
        let mut url = Url::parse(&self.address).map_err(|error| error.to_string())?;
        if !reads(&self.address) || url.query().is_some() {
            return Err(format!("{} is not a search address", self.address));
        }
        answer(&mut url, query)?;
        Ok(url.into())
    }
}

impl Services {
    pub fn parse(text: &str) -> Result<Self, String> {
        let services: Self = toml::from_str(text).map_err(|error| error.message().to_owned())?;
        let kinds = [
            services.gateways.len(),
            services.searches.len(),
            services.clip_hosts.len(),
        ];
        if kinds.iter().any(|count| *count > MAX_SERVICES) {
            return Err(format!("at most {MAX_SERVICES} of each kind can be listed"));
        }
        if let Some(page) = &services.share_page {
            plain_address(page)?;
        }
        for gateway in &services.gateways {
            match gateway.friend() {
                Some(id) => {
                    if id.len() != PERMISSION_ID_CHARS
                        || !id.bytes().all(|byte| byte.is_ascii_hexdigit())
                    {
                        return Err(format!("{} names no permission", gateway.endpoint));
                    }
                },
                None if gateway.is_this_device() => {},
                None => {
                    gateway.read_url()?;
                },
            }
        }
        for host in &services.clip_hosts {
            host.base_url()?;
        }
        for search in &services.searches {
            search.address_for("")?;
        }
        Ok(services)
    }

    pub fn to_text(&self) -> Result<String, String> {
        toml::to_string_pretty(self).map_err(|error| error.to_string())
    }
}

pub fn reads(address: &str) -> bool {
    is_nomadnet(address)
        || Url::parse(address)
            .is_ok_and(|url| matches!(url.scheme(), "gemini" | "gopher") && url.host_str().is_some())
}

pub(crate) fn is_gopher(address: &str) -> bool {
    address.starts_with("gopher:")
}

pub(crate) fn is_nomadnet(address: &str) -> bool {
    nomadnet(address).is_some()
}

/// The address without the part that names a place inside the page.
fn bare(address: &str) -> Result<String, url::ParseError> {
    if is_nomadnet(address) {
        return Ok(address.split('#').next().unwrap_or(address).to_owned());
    }
    let mut url = Url::parse(address)?;
    url.set_fragment(None);
    Ok(url.into())
}

fn answer(url: &mut Url, text: &str) -> Result<(), String> {
    let encoded: String =
        percent_encoding::utf8_percent_encode(text, percent_encoding::NON_ALPHANUMERIC).to_string();
    url.set_query(Some(&encoded));
    if url.as_str().len() > MAX_URL_BYTES {
        return Err("That answer is too long to send".into());
    }
    Ok(())
}

pub fn answered_address(address: &str, text: &str) -> Result<String, String> {
    let mut url = Url::parse(address).map_err(|error| error.to_string())?;
    answer(&mut url, text)?;
    Ok(url.into())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Skipped {
    pub gateway: String,
    pub problem: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayRead {
    pub gateway: Gateway,
    pub answer: Answer,
    pub skipped: Vec<Skipped>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Ask(Gateway),
    Read(Box<GatewayRead>),
    NoGateway(Vec<Skipped>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Bytes { status: u16, bytes: Vec<u8> },
    Unreachable(String),
}

pub struct ReadPlan {
    request: ReadRequest,
    limits: WireLimits,
    waiting: std::vec::IntoIter<Gateway>,
    asked: Option<Gateway>,
    skipped: Vec<Skipped>,
}

impl ReadPlan {
    pub fn new(address: &str, services: &Services, last: Option<&str>) -> Result<Self, String> {
        let address = bare(address).map_err(|error| error.to_string())?;
        if !reads(&address) || address.len() > MAX_URL_BYTES {
            return Err(format!("{address} is not a Gemini, Gopher or NomadNet address"));
        }
        let mut gateways = services.gateways.clone();
        let own = usize::from(gateways.first().is_some_and(Gateway::is_this_device));
        gateways[own..].sort_by_key(|gateway| Some(gateway.endpoint.as_str()) != last);
        let limits = WireLimits {
            max_body_bytes: MAX_PAGE_BYTES,
            ..WireLimits::default()
        };
        Ok(Self {
            request: ReadRequest::new(address, &limits),
            limits,
            waiting: gateways.into_iter(),
            asked: None,
            skipped: Vec::new(),
        })
    }

    pub fn body(&self) -> Vec<u8> {
        self.request.encode()
    }

    pub fn max_answer_bytes(&self) -> usize {
        self.limits.max_answer_bytes()
    }

    pub fn start(&mut self) -> Step {
        self.next()
    }

    fn next(&mut self) -> Step {
        self.asked = self.waiting.next();
        match &self.asked {
            Some(gateway) => Step::Ask(gateway.clone()),
            None => Step::NoGateway(std::mem::take(&mut self.skipped)),
        }
    }

    pub fn receive(&mut self, reply: Reply) -> Step {
        let Some(gateway) = self.asked.take() else {
            return self.next();
        };
        let problem = match reply {
            Reply::Unreachable(problem) => problem,
            Reply::Bytes { status, .. } if status != 200 => format!("it answered HTTP {status}"),
            Reply::Bytes { bytes, .. } => {
                match Answer::decode(&bytes, &self.request, &self.limits) {
                    Ok(answer) => match answer.head.outcome {
                        Outcome::GatewayFailed { message } => message,
                        Outcome::GatewayRefused {
                            reason: RefusalReason::Busy | RefusalReason::Scheme,
                            message,
                        } => message,
                        _ => {
                            return Step::Read(Box::new(GatewayRead {
                                gateway,
                                answer,
                                skipped: std::mem::take(&mut self.skipped),
                            }));
                        },
                    },
                    Err(error) => error.to_string(),
                }
            },
        };
        self.skipped.push(Skipped {
            gateway: gateway.name,
            problem,
        });
        self.next()
    }
}

#[cfg(test)]
mod tests;
