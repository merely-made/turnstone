use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as PACKET};
use crate::resident_route::ResidentRoute;
use eidetic::Hash;
use pandect::document::review::{
    Applied, Proposal,
    paired::{self, Command, GrantOffer, LIST_SCHEMA, Listing, ROUTE, SESSION},
};
use std::{
    collections::BTreeSet,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const DEADLINE: Duration = Duration::from_secs(15);
const REFRESH: Duration = Duration::from_secs(3);
pub(crate) const GRANT_PACKET: &str = "review-grant-v1";
pub(crate) const PROPOSAL_PACKET: &str = "review-proposal-v1";

pub(crate) struct Client(ResidentRoute);

impl Client {
    pub(crate) async fn connect() -> Result<Self, String> {
        ResidentRoute::connect(&crate::resident_route::app(), ROUTE, SESSION).await.map(Self)
    }

    pub(crate) async fn read(&mut self) -> Result<Listing, String> {
        let mut records = self.0.records().await?.into_iter();
        let header = records.next().ok_or("review list did not name its owner")?;
        let (schema, audience, local): (String, [u8; 32], _) = paired::unpack(&header)?;
        if schema != LIST_SCHEMA {
            return Err("unsupported review list".into());
        }
        Ok(Listing {
            audience,
            local,
            reviews: records
                .map(|bytes| paired::unpack(&bytes))
                .collect::<Result<_, _>>()?,
        })
    }

    pub(crate) async fn command(&mut self, command: Command) -> Result<(), String> {
        let payload = paired::pack(&(paired::COMMAND, command))?;
        self.0.act(paired::COMMAND, payload).await
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Toggle,
    Refresh,
    Select(Hash),
    Decide {
        proposal: Hash,
        heads: BTreeSet<String>,
        accept: bool,
    },
    Grant,
    Revoke,
    Sign,
    Import,
    CopyPacket,
    PastePacket,
    Compare(Hash),
    Apply(Hash),
    Resend(Hash),
}

pub(crate) enum Reply {
    Read(Listing),
    Apply(Listing, Hash),
    Grant(GrantOffer),
    Packet(String),
    Compared(Hash, String, bool),
    Notice(&'static str),
    Delivered(Listing),
}

#[derive(Default)]
pub(crate) struct Panel {
    pub(crate) open: bool,
    pub(crate) listing: Option<Listing>,
    pub(crate) selected: Option<Hash>,
    pub(crate) notice: Option<String>,
    pub(crate) packet: cambium::TextInput,
    pub(crate) petitioner: cambium::TextInput,
    pub(crate) last_grant: Option<GrantOffer>,
    pub(crate) comparison: Option<(Hash, String, bool)>,
    next: Option<Instant>,
    pending: Option<mpsc::Receiver<Result<Reply, String>>>,
}

impl Panel {
    pub(crate) fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn toggle(&mut self) {
        if self.open {
            *self = Self::default();
        } else {
            self.open = true;
        }
    }

    pub(crate) fn due(&self) -> bool {
        self.open && !self.busy() && self.next.is_some_and(|at| at <= Instant::now())
    }

    pub(crate) fn run(
        &mut self,
        wake: Arc<dyn Fn() + Send + Sync>,
        work: impl FnOnce() -> Result<Reply, String> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (send, receive) = mpsc::sync_channel(1);
        match std::thread::Builder::new()
            .name("document-review".into())
            .spawn(move || {
                if send.send(work()).is_ok() {
                    wake();
                }
            }) {
            Ok(_) => {
                self.pending = Some(receive);
            },
            Err(error) => {
                self.notice = Some(error.to_string());
            },
        }
    }

    pub(crate) fn take(&self) -> Option<Result<Reply, String>> {
        match self.pending.as_ref()?.try_recv() {
            Ok(reply) => Some(reply),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("document review worker stopped".into()))
            },
        }
    }

    pub(crate) fn complete(&mut self) {
        self.pending = None;
        self.next = Some(Instant::now() + REFRESH);
    }

    pub(crate) fn unavailable(&mut self, error: String) {
        self.next = None;
        self.listing = None;
        self.comparison = None;
        self.notice = Some(error);
    }
}

pub(crate) fn remotely(command: Option<Command>) -> Result<Listing, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(err)?;
    runtime.block_on(async {
        tokio::time::timeout(DEADLINE, async {
            let mut client = Client::connect().await?;
            let first = client.read().await?;
            if let Some(command) = command {
                client.command(command).await?;
                client.read().await
            } else {
                Ok(first)
            }
        })
        .await
        .map_err(|_| "the private review lane did not respond".to_string())?
    })
}

pub(crate) fn package<T: serde::Serialize>(kind: &str, body: &T) -> Result<String, String> {
    Ok(format!("{kind}:{}", PACKET.encode(paired::pack(body)?)))
}

pub(crate) fn parse<T: serde::Serialize + serde::de::DeserializeOwned>(
    packet: &str,
    kind: &str,
) -> Result<T, String> {
    let (tag, bytes) = packet
        .trim()
        .split_once(':')
        .ok_or("review packet has no type")?;
    if tag != kind || bytes.len() > paired::WIRE_LIMIT * 2 {
        return Err("incorrect or oversize review packet".into());
    }
    paired::unpack(&PACKET.decode(bytes).map_err(err)?)
}

pub(crate) fn deliver(receipt: Applied) -> Result<Reply, String> {
    remotely(Some(Command::Acknowledge(receipt))).map(Reply::Delivered)
}

pub(crate) fn import(packet: &str) -> Result<Reply, String> {
    let proposal: Proposal = parse(packet, PROPOSAL_PACKET)?;
    remotely(Some(Command::Hold(Box::new(proposal)))).map(Reply::Read)
}

pub(crate) fn copy_packet(packet: String) -> Result<Reply, String> {
    use genet_clipboard::TextClipboard as _;
    let mut clipboard = genet_clipboard::SystemClipboard::new().map_err(err)?;
    clipboard.set_text(&packet).map_err(err)?;
    Ok(Reply::Notice("Review packet copied"))
}

pub(crate) fn paste_packet() -> Result<Reply, String> {
    use genet_clipboard::TextClipboard as _;
    let mut clipboard = genet_clipboard::SystemClipboard::new().map_err(err)?;
    let packet = clipboard.get_text().map_err(err)?;
    if packet.len() > paired::WIRE_LIMIT * 2
        || ![GRANT_PACKET, PROPOSAL_PACKET]
            .iter()
            .any(|tag| tagged(&packet, tag))
    {
        return Err("the clipboard does not contain a review grant or signed proposal".into());
    }
    Ok(Reply::Packet(packet.trim().to_owned()))
}

pub(crate) fn tagged(packet: &str, tag: &str) -> bool {
    packet
        .trim()
        .split_once(':')
        .is_some_and(|(found, _)| found == tag)
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}
