use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};

use webrtc_carrier::{BrowserInitiator, DtlsFingerprint, FingerprintRole, MAX_FRAME_PAYLOAD_BYTES};

pub use insigne::delegation::SignedDelegationCertificate;
pub use notochord::HandshakeLimits;
pub use personae::InMemoryProvider;
pub use webrtc_carrier::{BrowserInitiatorConfig, InviteV1};

use chirograph::wire::ItemAssembler;
use graphshell_host::admission::PROJECTION_PROTOCOL;
use graphshell_host::webrtc_join::{
    JoinError, JoinFrames, PeerJoin, fill_random, peer_join, peer_rejoin,
};

#[derive(Default)]
struct Inbox {
    frames: VecDeque<Vec<u8>>,
    waker: Option<Waker>,
    closed: Option<String>,
}

pub struct BrowserFrames {
    initiator: Rc<BrowserInitiator>,
    inbox: Rc<RefCell<Inbox>>,
}

impl BrowserFrames {
    fn new(initiator: Rc<BrowserInitiator>) -> Self {
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        {
            let inbox = inbox.clone();
            initiator.on_frame(move |payload| {
                let mut guard = inbox.borrow_mut();
                guard.frames.push_back(payload);
                if let Some(waker) = guard.waker.take() {
                    waker.wake();
                }
            });
        }
        {
            let inbox = inbox.clone();
            initiator.on_closed(move |error| {
                let mut guard = inbox.borrow_mut();
                guard.closed = Some(error.to_string());
                if let Some(waker) = guard.waker.take() {
                    waker.wake();
                }
            });
        }
        Self { initiator, inbox }
    }

    pub fn initiator(&self) -> &BrowserInitiator {
        &self.initiator
    }
}

impl JoinFrames for BrowserFrames {
    async fn recv(&mut self) -> Result<Option<Vec<u8>>, String> {
        let inbox = self.inbox.clone();
        poll_fn(move |cx| {
            let mut guard = inbox.borrow_mut();
            if let Some(frame) = guard.frames.pop_front() {
                return Poll::Ready(Ok(Some(frame)));
            }
            if guard.closed.is_some() {
                return Poll::Ready(Ok(None));
            }
            guard.waker = Some(cx.waker().clone());
            Poll::Pending
        })
        .await
    }

    async fn send(&mut self, payload: &[u8]) -> Result<(), String> {
        self.initiator
            .send_frame(payload)
            .await
            .map_err(|error| error.to_string())
    }
}

pub struct BrowserJoin {
    initiator: Rc<BrowserInitiator>,
    channel_label: String,
    own_fingerprint: Option<DtlsFingerprint>,
}

pub struct RetiredSession {
    pub ephemeral: InMemoryProvider,
    pub joined: PeerJoin,
    pub frames: BrowserFrames,
}

pub struct BrowserSession {
    pub frames: BrowserFrames,
    pub ephemeral: InMemoryProvider,
    pub joined: PeerJoin,
    assembler: ItemAssembler,
}

impl BrowserJoin {
    pub fn new(mut config: BrowserInitiatorConfig) -> Result<Self, JoinError> {
        config.protocol = String::from_utf8_lossy(PROJECTION_PROTOCOL).into_owned();
        let channel_label = config.channel_label.clone();
        let initiator = Rc::new(
            BrowserInitiator::new(config)
                .map_err(|error| JoinError::Channel(format!("initiator: {error}")))?,
        );
        Ok(Self {
            initiator,
            channel_label,
            own_fingerprint: None,
        })
    }

    pub async fn create_offer(&mut self) -> Result<String, JoinError> {
        let sdp = self
            .initiator
            .create_offer()
            .await
            .map_err(|error| JoinError::Channel(format!("create_offer: {error}")))?;
        self.own_fingerprint = Some(fingerprint_in(&sdp, FingerprintRole::Client)?);
        Ok(sdp)
    }

    pub fn initiator(&self) -> &Rc<BrowserInitiator> {
        &self.initiator
    }

    pub async fn complete(
        self,
        answer_sdp: &str,
        invite: &InviteV1,
        limits: &HandshakeLimits,
    ) -> Result<BrowserSession, JoinError> {
        let mut seed = [0u8; 32];
        fill_random(&mut seed)?;
        self.complete_as(
            answer_sdp,
            invite,
            limits,
            InMemoryProvider::from_seed(seed),
        )
        .await
    }

    /// A temporary identity supplied by the tab still redeems the same
    /// invitation and must pass the normal challenge and admission.
    pub async fn complete_as(
        self,
        answer_sdp: &str,
        invite: &InviteV1,
        limits: &HandshakeLimits,
        ephemeral: InMemoryProvider,
    ) -> Result<BrowserSession, JoinError> {
        let own_fingerprint = self.own_fingerprint.ok_or_else(|| {
            JoinError::Malformed("complete() before create_offer(): no local fingerprint".into())
        })?;
        let host_fingerprint = fingerprint_in(answer_sdp, FingerprintRole::Server)?;
        self.initiator
            .set_remote_answer(answer_sdp)
            .await
            .map_err(|error| JoinError::Channel(format!("set_remote_answer: {error}")))?;
        self.initiator
            .wait_until_open()
            .await
            .map_err(|error| JoinError::Channel(format!("channel never opened: {error}")))?;

        let mut frames = BrowserFrames::new(self.initiator);
        let joined = peer_join(
            &mut frames,
            &ephemeral,
            invite,
            &self.channel_label,
            own_fingerprint,
            host_fingerprint,
            limits,
        )
        .await?;

        Ok(BrowserSession {
            frames,
            ephemeral,
            joined,
            assembler: ItemAssembler::default(),
        })
    }
}

impl BrowserJoin {
    pub async fn complete_rejoin(
        self,
        answer_sdp: &str,
        invite: &InviteV1,
        ephemeral: InMemoryProvider,
        delegation: insigne::delegation::SignedDelegationCertificate,
        limits: &HandshakeLimits,
    ) -> Result<BrowserSession, JoinError> {
        let own_fingerprint = self.own_fingerprint.ok_or_else(|| {
            JoinError::Malformed(
                "complete_rejoin() before create_offer(): no local fingerprint".into(),
            )
        })?;
        let host_fingerprint = fingerprint_in(answer_sdp, FingerprintRole::Server)?;
        self.initiator
            .set_remote_answer(answer_sdp)
            .await
            .map_err(|error| JoinError::Channel(format!("set_remote_answer: {error}")))?;
        self.initiator
            .wait_until_open()
            .await
            .map_err(|error| JoinError::Channel(format!("channel never opened: {error}")))?;

        let mut frames = BrowserFrames::new(self.initiator);
        let joined = peer_rejoin(
            &mut frames,
            &ephemeral,
            invite,
            delegation,
            &self.channel_label,
            own_fingerprint,
            host_fingerprint,
            limits,
        )
        .await?;

        Ok(BrowserSession {
            frames,
            ephemeral,
            joined,
            assembler: ItemAssembler::default(),
        })
    }
}

impl BrowserSession {
    pub fn retire(self) -> RetiredSession {
        self.frames.initiator().close();
        RetiredSession {
            ephemeral: self.ephemeral,
            joined: self.joined,
            frames: self.frames,
        }
    }

    pub async fn send_item(&mut self, item: &[u8]) -> Result<(), String> {
        self.writer().send_item(item).await
    }

    pub fn subject_hex(&self) -> String {
        use personae::IdentityProvider;
        self.ephemeral
            .master_public_key()
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn writer(&self) -> BrowserWriter {
        BrowserWriter {
            initiator: self.frames.initiator.clone(),
        }
    }

    pub async fn next_item(&mut self) -> Result<Option<Vec<u8>>, String> {
        loop {
            if let Some(item) = self
                .assembler
                .next_item()
                .map_err(|error| error.to_string())?
            {
                return Ok(Some(item));
            }
            match self.frames.recv().await? {
                Some(frame) => self.assembler.push(&frame),
                None => {
                    self.assembler.finish().map_err(|error| error.to_string())?;
                    return Ok(None);
                },
            }
        }
    }
}

#[derive(Clone)]
pub struct BrowserWriter {
    initiator: Rc<BrowserInitiator>,
}

impl BrowserWriter {
    pub fn close(&self) {
        self.initiator.close();
    }

    pub async fn send_item(&self, item: &[u8]) -> Result<(), String> {
        for chunk in item.chunks(MAX_FRAME_PAYLOAD_BYTES) {
            self.initiator
                .send_frame(chunk)
                .await
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

fn fingerprint_in(sdp: &str, role: FingerprintRole) -> Result<DtlsFingerprint, JoinError> {
    let value = sdp
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("a=fingerprint:"))
        .ok_or_else(|| JoinError::Malformed("the SDP carries no a=fingerprint line".into()))?;
    DtlsFingerprint::parse_sdp_attribute(role, value)
        .map_err(|error| JoinError::Malformed(format!("SDP fingerprint: {error}")))
}
