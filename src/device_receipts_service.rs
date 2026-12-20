use std::sync::{Arc, Mutex, mpsc};

use ostiary::app_admission::AppId;
use graphshell_door::projection::AppBrokerClient;
use tokio::sync::mpsc as tokio_mpsc;

#[derive(Clone, Debug, PartialEq)]
pub struct ReceiptCardView {
    pub title: String,
    pub values: Vec<(String, String)>,
    pub badges: Vec<String>,
    pub capture_bytes: Vec<usize>,
}

impl ReceiptCardView {
    pub fn is_receipt(&self) -> bool {
        self.badges.iter().any(|badge| badge == "Receipt")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceReceiptsSnapshot {
    pub status: String,
    pub cards: Vec<ReceiptCardView>,
}

impl Default for DeviceReceiptsSnapshot {
    fn default() -> Self {
        Self {
            status: "Not yet connected. Refresh to read this device's cards.".into(),
            cards: Vec::new(),
        }
    }
}

enum Command {
    Refresh,
}

pub struct ActiveDeviceReceiptsService {
    commands: tokio_mpsc::UnboundedSender<Command>,
    snapshot: Arc<Mutex<DeviceReceiptsSnapshot>>,
}

impl ActiveDeviceReceiptsService {
    #[cfg(feature = "diagnostics")]
    pub fn start() -> Result<Self, String> {
        let (commands, receiver) = tokio_mpsc::unbounded_channel();
        let snapshot = Arc::new(Mutex::new(DeviceReceiptsSnapshot::default()));
        let (ready_send, ready_receive) = mpsc::sync_channel(1);
        let worker_snapshot = Arc::clone(&snapshot);
        std::thread::Builder::new()
            .name("turnstone-device-receipts".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = ready_send.send(Err(format!("create receipts runtime: {error}")));
                        return;
                    },
                };
                let _ = ready_send.send(Ok(()));
                runtime.block_on(run(receiver, worker_snapshot));
            })
            .map_err(|error| format!("start device receipts reader: {error}"))?;
        ready_receive
            .recv()
            .map_err(|_| "device receipts reader stopped during startup".to_string())??;
        let service = Self { commands, snapshot };
        service.refresh();
        Ok(service)
    }

    pub fn snapshot(&self) -> DeviceReceiptsSnapshot {
        self.snapshot
            .lock()
            .expect("device receipts snapshot poisoned")
            .clone()
    }

    pub fn refresh(&self) {
        let _ = self.commands.send(Command::Refresh);
    }
}

#[cfg(feature = "diagnostics")]
async fn run(
    mut commands: tokio_mpsc::UnboundedReceiver<Command>,
    snapshot: Arc<Mutex<DeviceReceiptsSnapshot>>,
) {
    while let Some(command) = commands.recv().await {
        match command {
            Command::Refresh => {
                let outcome = read_cards().await;
                let mut current = snapshot.lock().expect("device receipts snapshot poisoned");
                match outcome {
                    Ok(cards) => {
                        current.status = if cards.is_empty() {
                            "Connected. The resident host is showing no cards.".into()
                        } else {
                            format!("Connected. {} card(s) on this device.", cards.len())
                        };
                        current.cards = cards;
                    },
                    Err(error) => {
                        current.status = format!("Resident host not reachable: {error}");
                    },
                }
            },
        }
    }
}

#[cfg(feature = "diagnostics")]
async fn read_cards() -> Result<Vec<ReceiptCardView>, String> {
    let mut client = AppBrokerClient::open_declared_route(
        AppId::new(crate::identity::CUSTODY_APP),
        ostiary::app_admission::AppRouteId::identity(),
        crate::identity::app_declaration(),
    )
    .await
        .map_err(|error| error.to_string())?;
    let opened = client
        .open_session()
        .await
        .map_err(|error| error.to_string())?;
    let Some(projection) = opened.descriptor.projections.first() else {
        let _ = client.close().await;
        return Ok(Vec::new());
    };
    let snapshot = client
        .snapshot(projection.request.clone())
        .await
        .map_err(|error| error.to_string())?;
    let mut cards = Vec::new();
    for offer in snapshot.presentation.offers.values().flatten() {
        if offer.codec != chirograph::PresentationCodec::PortableCardV1 {
            continue;
        }
        let bytes = client
            .resource(snapshot.session.clone(), offer.resource)
            .await
            .map_err(|error| error.to_string())?;
        let card: chirograph::PortableCardV1 =
            serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let mut capture_bytes = Vec::new();
        for capture in &card.media {
            let bytes = client
                .resource(snapshot.session.clone(), *capture)
                .await
                .map_err(|error| error.to_string())?;
            capture_bytes.push(bytes.len());
        }
        cards.push(ReceiptCardView {
            title: card.title,
            values: card
                .values
                .into_iter()
                .map(|value| (value.label, value.value))
                .collect(),
            badges: card.badges,
            capture_bytes,
        });
    }
    let _ = client.close().await;
    cards.sort_by_key(|card| !card.is_receipt());
    Ok(cards)
}

pub struct DeviceReceiptsService {
    active: crate::service_init::ServiceInit<ActiveDeviceReceiptsService>,
}
impl DeviceReceiptsService {
    pub fn start() -> Result<Self, String> {
        #[cfg(feature = "diagnostics")]
        {
            Ok(Self {
                active: crate::service_init::ServiceInit::new(Box::new(
                    ActiveDeviceReceiptsService::start,
                )),
            })
        }
        #[cfg(not(feature = "diagnostics"))]
        {
            Err("Device receipts require a build with the diagnostics feature".into())
        }
    }
    pub fn snapshot(&self) -> DeviceReceiptsSnapshot {
        match std::sync::LazyLock::force(&self.active).as_ref() {
            Ok(s) => s.snapshot(),
            Err(e) => DeviceReceiptsSnapshot {
                status: e.clone(),
                cards: Vec::new(),
            },
        }
    }
    pub fn refresh(&self) {
        if let Ok(s) = std::sync::LazyLock::force(&self.active).as_ref() {
            s.refresh()
        }
    }
}

#[cfg(all(test, feature = "diagnostics"))]
mod startup_tests {
    use super::*;
    #[test]
    fn configuring_receipts_does_not_connect_to_the_resident() {
        let service = DeviceReceiptsService::start().unwrap();
        assert!(std::sync::LazyLock::get(&service.active).is_none());
    }
}
