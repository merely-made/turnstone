// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Turnstone's client for the private resident review lane. Accepting a
//! proposal is not a local edit, not a Save, and not a write to another file.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as PACKET};
use chirograph::{
    CarrierRequestBody, CarrierResponseBody, IntentInvocation, IntentResult, PortableCardV1,
    ProjectionRequest,
};
use eidetic::Hash;
use graphshell_door::projection::AppBrokerClient;
use ostiary::app_admission::{AppId, AppRouteId};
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

pub(crate) struct Client {
    client: AppBrokerClient,
    projection: ProjectionRequest,
    observed: Option<(scenotime::SceneEpoch, scenotime::Revision)>,
}

impl Client {
    pub(crate) async fn connect() -> Result<Self, String> {
        let mut client = AppBrokerClient::open_declared_route(
            AppId::new(crate::identity::CUSTODY_APP),
            AppRouteId::new(ROUTE).map_err(err)?,
            crate::identity::app_declaration(),
        )
        .await
        .map_err(err)?;
        let opened = client.open_session().await.map_err(err)?;
        let projection = opened
            .descriptor
            .projections
            .into_iter()
            .find(|p| p.request.session.0 == SESSION)
            .ok_or("the resident did not offer private document review")?
            .request;
        Ok(Self {
            client,
            projection,
            observed: None,
        })
    }

    pub(crate) async fn read(&mut self) -> Result<Listing, String> {
        let snapshot = self
            .client
            .snapshot(self.projection.clone())
            .await
            .map_err(err)?;
        let offer = snapshot
            .presentation
            .offers
            .values()
            .flatten()
            .next()
            .ok_or("review list unavailable")?;
        let card = self
            .client
            .resource(snapshot.session.clone(), offer.resource)
            .await
            .map_err(err)?;
        let card: PortableCardV1 = serde_json::from_slice(&card).map_err(err)?;
        let mut media = card.media.into_iter();
        let header = media.next().ok_or("review list did not name its owner")?;
        let bytes = self
            .client
            .resource(snapshot.session.clone(), header)
            .await
            .map_err(err)?;
        let (schema, audience, local): (String, [u8; 32], _) = paired::unpack(&bytes)?;
        if schema != LIST_SCHEMA {
            return Err("unsupported review list".into());
        }
        let mut reviews = Vec::new();
        for resource in media {
            let bytes = self
                .client
                .resource(snapshot.session.clone(), resource)
                .await
                .map_err(err)?;
            reviews.push(paired::unpack(&bytes)?);
        }
        self.observed = Some((snapshot.scene.epoch, snapshot.scene.revision));
        Ok(Listing {
            audience,
            local,
            reviews,
        })
    }

    pub(crate) async fn command(&mut self, command: Command) -> Result<(), String> {
        let (epoch, revision) = self.observed.ok_or("open the review list first")?;
        let reply = self
            .client
            .request_body(CarrierRequestBody::Intent(IntentInvocation {
                session: self.projection.session.clone(),
                target: sceno::InstanceId(0),
                observed_epoch: epoch,
                observed_revision: revision,
                intent: paired::COMMAND.into(),
                payload: paired::pack(&(paired::COMMAND, command))?,
            }))
            .await
            .map_err(err)?;
        match reply {
            CarrierResponseBody::Intent(IntentResult::Accepted) => Ok(()),
            CarrierResponseBody::Intent(IntentResult::Rejected { reason }) => Err(reason),
            _ => Err("the resident did not confirm the review action".into()),
        }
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
