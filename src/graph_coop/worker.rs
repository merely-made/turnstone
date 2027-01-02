use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

use cambium::TextInput;
use castellan_client::custody_identity::CustodyIdentity;
use chirograph::PortableCardV1;
use graphshell_door::projection::AppBrokerClient;
use graphshell_host::coop::{self, Contact, Data, control, network};
use mere_view::{MereViewModel, ViewStatus};
use ostiary::app_admission::{AppId, AppRouteId};

use coop::parts;
mod documents;
pub(super) use documents::DocumentPanel;
pub(crate) use documents::{
    bring_selection, clear_pending, take_offline_index, take_reopen, take_retention, take_source,
};
const UNNAMED: &str = "no device name";

fn connect_identity(data_root: &Path) -> Result<CustodyIdentity, String> {
    let settings = crate::settings_provider::ApplicationSettingsProvider::load(data_root)
        .map_err(|error| error.to_string())?;
    CustodyIdentity::connect_declared_timeout(
        crate::identity::CUSTODY_APP,
        crate::identity::app_declaration(),
        Duration::from_secs(10),
    )
    .map(|identity| identity.with_device_label(settings.settings().device_label.clone()))
    .map_err(|error| format!("Identity pending: {error}"))
}

fn name_first(error: String) -> String {
    if !error.contains(UNNAMED) {
        return error;
    }
    crate::settings_provider::NAME_FIRST.into()
}

fn guest_reason(error: String) -> String {
    if error.contains("Delegation(Revoked)") {
        return "The owner ended your access to this graph".into();
    }
    if error.contains("Delegation(Expired)") {
        return "This invitation has ended. Ask the owner for a new one".into();
    }
    name_first(error)
}

fn name_djinn_first(error: String) -> String {
    if !error.contains(UNNAMED) {
        return error;
    }
    "Djinn has no name for this device. Set device_label in Djinn's settings file, then restart Djinn"
        .into()
}

pub(crate) fn export_contact(path: &Path) -> Result<(), String> {
    let identity = connect_identity(&crate::session::default_turnstone_root())?;
    let contact = Contact::create(&identity, &coop::TERMS).map_err(name_first)?;
    network::write_json(path, &contact)
}

fn read_guest(path: &Path) -> Result<Contact, String> {
    #[cfg(feature = "authoring")]
    if path
        .extension()
        .is_some_and(|kind| kind == crate::knot_authoring::CARD_EXTENSION)
    {
        return super::live_link::guest_on_card(path);
    }
    network::read_json(path)
}

pub(crate) enum Command {
    Shared(coop::control::Request),
    InviteItems {
        graph: pandect::SessionId,
        epoch: chirograph::SceneEpoch,
        revision: chirograph::Revision,
        items: coop::shared_view::Items,
        guest: PathBuf,
        output: PathBuf,
    },
    Read(pandect::SessionId),
    Browser(pandect::SessionId, Option<bool>),
    Invite {
        graph: pandect::SessionId,
        guest: PathBuf,
        output: PathBuf,
        write: bool,
    },
    Revoke(pandect::SessionId),
    Edit(coop::Edit),
    Member(
        pandect::SessionId,
        parts::Person,
        Option<parts::Permissions>,
    ),
    Parts(Box<parts::Command>),
    Expand(pandect::SessionId, parts::Key),

    Reconnect,
    Stop,
}
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct Update {
    pub acknowledged: u64,
    pub data: Option<Data>,
    #[serde(skip)]
    pub authorized: Option<uuid::Uuid>,
    #[serde(skip)]
    pub reading: Option<(parts::Key, parts::Selection)>,
    #[serde(skip)]
    pub browser: Option<String>,
    #[serde(skip)]
    pub offline_scope: Option<crate::retained_clip::parts::GuestScope>,
    pub status: String,
    pub connection: Vec<String>,
}
pub(crate) struct Panel {
    pub(super) live: super::controls::live::Local,
    tx: mpsc::Sender<(u64, Command)>,
    rx: mpsc::Receiver<Update>,
    pending: u64,
    pub update: Update,
    pub documents: DocumentPanel,
    pub guest: bool,
    pub inputs: Vec<TextInput>,
    pub action_generation: uuid::Uuid,
}
fn rotate_if_changed<T: PartialEq>(generation: &mut uuid::Uuid, before: &T, after: &T) {
    if before != after {
        *generation = uuid::Uuid::new_v4();
    }
}

#[cfg(test)]
mod action_generation_tests {
    use notochord::{ChainFault, DenyReason};

    use super::{guest_reason, rotate_if_changed};

    #[test]
    fn a_guest_is_told_in_words_when_access_has_ended() {
        let said = |fault| guest_reason(format!("refused: {:?}", DenyReason::Delegation(fault)));
        assert_eq!(
            said(ChainFault::Revoked),
            "The owner ended your access to this graph"
        );
        assert!(said(ChainFault::Expired).contains("Ask the owner"));
        assert!(said(ChainFault::BadSignature).contains("BadSignature"));
    }

    #[test]
    fn unchanged_data_keeps_drafts_but_aba_invalidates_them() {
        let mut generation = uuid::Uuid::new_v4();
        let original = generation;
        rotate_if_changed(&mut generation, &"a", &"a");
        assert_eq!(generation, original);
        rotate_if_changed(&mut generation, &"a", &"b");
        rotate_if_changed(&mut generation, &"b", &"a");
        assert_ne!(generation, original);
    }
}
impl Panel {
    #[cfg(test)]
    pub(super) fn test_guest(data: Data) -> (Self, mpsc::Receiver<(u64, Command)>) {
        let (tx, rx) = mpsc::channel();
        let (_answers, updates) = mpsc::channel();
        (
            Self {
                tx,
                rx: updates,
                pending: 0,
                documents: DocumentPanel::bind(std::sync::Arc::new(|| {}), None),
                update: Update {
                    reading: None,
                    offline_scope: None,
                    browser: None,
                    authorized: None,
                    acknowledged: 0,
                    data: Some(data),
                    status: "Connected".into(),
                    connection: Vec::new(),
                },
                guest: true,
                live: Default::default(),
                inputs: (0..12).map(|_| TextInput::new("")).collect(),
                action_generation: uuid::Uuid::new_v4(),
            },
            rx,
        )
    }
    pub fn new(
        domain: String,
        visit: Option<(super::guest::Visit, PathBuf)>,
        wake: armillary::Wake,
    ) -> Self {
        let guest = visit.is_some();
        let (tx, rx) = mpsc::channel();
        let (answers, updates) = mpsc::channel();
        let documents = DocumentPanel::bind(wake.clone(), Some(tx.clone()));
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("co-op runtime");
            let send = |update| {
                let ok = answers.send(update).is_ok();
                wake();
                ok
            };
            if let Some((visit, data_root)) = visit {
                guest_worker(&runtime, visit, data_root, rx, send)
            } else {
                owner_worker(&runtime, domain, rx, send)
            }
        });
        Self {
            tx,
            rx: updates,
            guest,
            pending: 0,
            documents,
            update: Update {
                reading: None,
                offline_scope: None,
                browser: None,
                authorized: None,
                acknowledged: 0,
                data: None,
                connection: vec![],
                status: if guest {
                    "Connecting to invited graph"
                } else {
                    "Choose the graph in Sessions, then enable its co-op controls."
                }
                .into(),
            },
            live: Default::default(),
            inputs: (0..12).map(|_| TextInput::new("")).collect(),
            action_generation: uuid::Uuid::new_v4(),
        }
    }
    pub fn send(&mut self, command: Command) -> bool {
        if !self.documents.current() {
            return false;
        }
        if matches!(&command, Command::Reconnect) {
            self.action_generation = uuid::Uuid::new_v4();
        }
        self.pending = self
            .pending
            .checked_add(1)
            .expect("request sequence exhausted");
        let sent = self.tx.send((self.pending, command)).is_ok();
        self.update.status = if sent {
            "Working…"
        } else {
            self.update.acknowledged = self.pending;
            "Co-op worker stopped"
        }
        .into();
        sent
    }
    pub fn busy(&self) -> bool {
        self.update.acknowledged < self.pending
    }

    pub fn drain(&mut self) -> bool {
        if !self.documents.current() {
            self.documents.retire();
            self.update.data = None;
            self.update.status = "Profile changed. Reopen Co-op.".into();
            return true;
        }
        let mut changed = self.documents.poll(&mut self.update.status);
        while let Ok(mut update) = self.rx.try_recv() {
            if self.guest && update.data.is_none() {
                self.documents.bind_scope(update.offline_scope);
            }
            self.documents
                .refresh(update.data.as_ref(), update.reading.take());
            rotate_if_changed(&mut self.action_generation, &self.update.data, &update.data);
            let pending = update.acknowledged < self.pending;
            if let Some(fragment) = update.browser.take() {
                self.inputs[8] = TextInput::new(&fragment);
            } else if update.data.as_ref().map(|d| d.graph)
                != self.update.data.as_ref().map(|d| d.graph)
            {
                self.inputs[8] = TextInput::new("");
            }
            if self.update.data.as_ref().map(|d| (d.graph, d.epoch))
                != update.data.as_ref().map(|d| (d.graph, d.epoch))
                || update.data.is_none()
            {
                self.live.clear();
                self.inputs[11] = TextInput::new("");
            }
            if let Some(d) = &update.data {
                self.live.reconcile(d);
            }
            self.update = update;
            self.documents.acknowledge(&mut self.update);
            if pending && self.update.data.is_some() {
                self.update.status = "Working…".into();
            }
            changed = true;
        }
        changed
    }
}
async fn owner_call(
    client: &mut AppBrokerClient,
    session: &chirograph::ProjectionRequest,
    command: control::Request,
    observed: &mut (scenotime::SceneEpoch, scenotime::Revision),
) -> Result<control::Reply, String> {
    let result = client
        .request_body(chirograph::CarrierRequestBody::Intent(
            chirograph::IntentInvocation {
                session: session.session.clone(),
                target: sceno::InstanceId(0),
                observed_epoch: observed.0,
                observed_revision: observed.1,
                intent: control::INTENT.into(),
                payload: chirograph::wire::encode(&command).map_err(|e| e.to_string())?,
            },
        ))
        .await
        .map_err(|e| e.to_string())?;
    match result {
        chirograph::CarrierResponseBody::Intent(chirograph::IntentResult::Accepted) => {},
        chirograph::CarrierResponseBody::Intent(chirograph::IntentResult::Rejected { reason }) => {
            return Err(reason);
        },
        _ => return Err("unexpected co-op acknowledgement".into()),
    }
    let snapshot = client
        .snapshot(session.clone())
        .await
        .map_err(|e| e.to_string())?;
    *observed = (snapshot.scene.epoch, snapshot.scene.revision);
    let offer = snapshot
        .presentation
        .offers
        .values()
        .flatten()
        .next()
        .ok_or("missing co-op reply")?;
    let bytes = client
        .resource(snapshot.session, offer.resource)
        .await
        .map_err(|e| e.to_string())?;
    let card: chirograph::PortableCardV1 =
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let value = card
        .values
        .iter()
        .find(|v| v.label == control::INTENT)
        .ok_or("missing owner reply")?;
    serde_json::from_str(&value.value).map_err(|e| e.to_string())
}
const OWNER_DEADLINE: Duration = Duration::from_secs(330);

fn owner_worker(
    runtime: &tokio::runtime::Runtime,
    domain: String,
    rx: mpsc::Receiver<(u64, Command)>,
    send: impl Fn(Update) -> bool,
) {
    let mut connection = None;
    let mut current = None;
    let mut last_ack = 0;
    let mut previous = None;
    loop {
        let (acknowledged, command, refresh) = match rx.recv_timeout(Duration::from_millis(900)) {
            Ok((ack, cmd)) => (ack, cmd, false),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let Some(graph) = current else { continue };
                (last_ack, Command::Read(graph), true)
            },
        };
        if matches!(command, Command::Stop) {
            break;
        }
        last_ack = acknowledged;
        let authorized = match &command {
            Command::Parts(c) => Some(c.request),
            _ => None,
        };
        let is_view = matches!(command, Command::Shared(_));
        let mut browser = None;
        let operation = async {
            if connection.is_none() {
                let mut client = AppBrokerClient::open_declared_route(
                    AppId::new(crate::identity::CUSTODY_APP),
                    AppRouteId::new(format!("coop/{domain}")).map_err(|e| e.to_string())?,
                    crate::identity::app_declaration(),
                )
                .await
                .map_err(|e| e.to_string())?;
                let opened = client.open_session().await.map_err(|e| e.to_string())?;
                let request = opened
                    .descriptor
                    .projections
                    .first()
                    .ok_or("no owner controls")?
                    .request
                    .clone();
                connection = Some((
                    client,
                    request,
                    (scenotime::SceneEpoch(1), scenotime::Revision(0)),
                ));
            }
            let (client, session, observed) = connection.as_mut().unwrap();
            let mut export = None;
            let request = match command {
                Command::Shared(request) => request,
                Command::InviteItems {
                    graph,
                    epoch,
                    revision,
                    items,
                    guest,
                    output,
                } => {
                    if output.as_os_str().is_empty() {
                        return Err("Choose an invitation folder".into());
                    }
                    export = Some(output);
                    control::Request::InviteItems {
                        graph,
                        epoch,
                        revision,
                        items,
                        guest: read_guest(&guest)?,
                    }
                },
                Command::Read(graph) => control::Request::Read { graph },
                Command::Browser(graph, editor) => control::Request::Browser { graph, editor },
                Command::Member(graph, person, permissions) => control::Request::Member {
                    graph,
                    person,
                    permissions,
                },
                Command::Parts(command) => {
                    return documents::owner_send(client, session, observed, *command).await;
                },
                Command::Expand(graph, key) => {
                    return documents::owner_read(client, session, observed, graph, key).await;
                },
                Command::Revoke(graph) => control::Request::Revoke { graph },
                Command::Edit(edit) => control::Request::Edit(edit),
                Command::Invite {
                    graph,
                    guest,
                    output,
                    write,
                } => {
                    export = Some(output);
                    if guest.as_os_str().is_empty() {
                        control::Request::Read { graph }
                    } else {
                        control::Request::Invite {
                            graph,
                            guest: read_guest(&guest)?,
                            write,
                        }
                    }
                },
                Command::Reconnect | Command::Stop => return Err("select this graph again".into()),
            };
            let reply = owner_call(client, session, request, observed).await?;
            browser = reply.browser;
            if let Some(folder) = export {
                if folder.as_os_str().is_empty() {
                    return Err("Choose an invitation folder".into());
                }
                std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                let invitation = reply
                    .invitation
                    .as_ref()
                    .ok_or("no invitation for this graph")?;
                network::write_json(&folder.join("contact.json"), &reply.contact)?;
                network::write_json(&folder.join("invitation.json"), invitation)?;
            }
            Ok::<_, String>((reply.data, None))
        };
        let result = runtime.block_on(async {
            tokio::time::timeout(OWNER_DEADLINE, operation)
                .await
                .unwrap_or_else(
                    |_| Err("co-op owner route timed out before acknowledgement".into()),
                )
        });
        let update = match result {
            Ok((data, reading)) => Update {
                offline_scope: None,
                browser,
                reading,
                acknowledged,
                authorized,
                data: Some(data),
                status: if is_view {
                    "Shared view updated".into()
                } else {
                    "Saved · owner acknowledged".into()
                },
                connection: vec![],
            },
            Err(reason) => {
                connection = None;
                Update {
                    acknowledged,
                    data: None,
                    reading: None,
                    offline_scope: None,
                    browser: None,
                    authorized: None,
                    status: format!("Refused: {}", name_djinn_first(reason)),
                    connection: vec![],
                }
            },
        };
        current = update.data.as_ref().map(|d| d.graph);
        if refresh && previous == update.data {
            continue;
        }
        previous = update.data.clone();
        if !send(update) {
            break;
        }
    }
}
mod visitor;
pub(crate) use documents::guest_reading;
use visitor::guest_worker;
