use super::*;
pub(super) fn guest_worker(
    runtime: &tokio::runtime::Runtime,
    visit: super::super::guest::Visit,
    data_root: PathBuf,
    rx: mpsc::Receiver<(u64, Command)>,
    send: impl Fn(Update) -> bool,
) {
    let mut identity = None;
    let mut held = None;
    let mut guest = None;
    let mut offline_scope = None;
    let mut reconnect = true;
    let mut web = None;
    let mut last = None;
    let mut acknowledged = 0;
    let mut status = "Connecting to invited graph".to_string();
    loop {
        if reconnect {
            web = None;
            reconnect = false;
            offline_scope = None;
            held = None;
            identity = None;
            let connected = (|| {
                let binding = connect_identity(&data_root)?;
                let invitation: coop::Invitation = network::read_json(&visit.invitation)?;
                let contact: coop::Card = network::read_json(&visit.contact)?;
                // Opening a previously retained copy offline still requires
                // this graph's signed invitation and its local carrier key.
                contact.check(&coop::TERMS, &invitation)?;
                let peer = coop::InvitationParty::carrier(&binding, coop::TERMS.label)?
                    .public_key()
                    .to_bytes();
                let recipient = invitation.guest_access(peer, false, false, coop::now_ms())?;
                let scope = crate::retained_clip::parts::GuestScope {
                    graph: invitation.session,
                    owner: invitation.owner.root(),
                    recipient,
                };
                check_visit(&data_root, &binding, &invitation, &contact)?;
                let result =
                    network::Guest::connect(runtime, &binding, invitation.clone(), contact.clone());
                if result.as_ref().err().is_none_or(|reason| {
                    reason.contains("timed out")
                        || reason.contains("could not reach")
                        || reason.contains("disconnected")
                        || reason.contains("unavailable")
                }) {
                    held = Some((invitation, contact));
                    identity = Some(binding);
                    offline_scope = Some(scope);
                }
                result
            })();
            match connected {
                Ok(carrier) => {
                    guest = Some(carrier);
                    status = "Connected to invited graph".into();
                },
                Err(error) => {
                    guest = None;
                    status = format!("Unavailable: {}", guest_reason(error));
                },
            }
        }
        let command = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((sequence, c)) => {
                acknowledged = sequence;
                Some(c)
            },
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => None,
        };
        let mut browser = None;
        if let (Some(key), Some((invite, card))) = (&identity, &held)
            && let Err(reason) = check_visit(&data_root, key, invite, card)
        {
            identity = None;
            guest = None;
            offline_scope = None;
            held = None;
            web = None;
            browser = Some(String::new());
            status = format!("Unavailable: {reason}");
        }
        let mut reading = None;
        let mut authorized = None;
        let outcome = match (&mut guest, command) {
            (_, Some(Command::Stop)) => break,
            (_, Some(Command::Reconnect)) => {
                guest = None;
                identity = None;
                reconnect = true;
                continue;
            },

            (Some(g), Some(Command::Browser(graph, start))) => (|| {
                if g.data.as_ref().is_none_or(|d| d.graph != graph) {
                    return Err("Reconnect to this graph".into());
                }
                web = None;
                browser = Some(String::new());
                if start.is_some() {
                    let key = identity.as_ref().ok_or("Identity locked")?;
                    let card = network::read_json(&visit.contact)?;
                    let guest = network::Guest::connect(runtime, key, g.invitation.clone(), card)?;
                    let bridge = runtime.block_on(coop::browser::resident(guest))?;
                    browser = Some(bridge.fragment.clone());
                    web = Some(bridge);
                    status = "Scoped browser invitation ready".into();
                } else {
                    status = "Browser access stopped".into();
                }
                Ok(())
            })(),
            (Some(g), Some(Command::Parts(command))) => {
                let id = command.request;
                g.parts(*command).map(|_| {
                    status = "Owner acknowledged".into();
                    authorized = Some(id);
                })
            },
            (Some(g), Some(Command::Expand(graph, key)))
                if g.data.as_ref().is_some_and(|d| d.graph == graph) =>
            {
                g.read_parts(key).map(|selected| {
                    reading = Some((key, selected));
                    status = "Reading selected parts".into();
                })
            },
            (
                Some(g),
                Some(Command::Shared(coop::control::Request::SharedView {
                    graph,
                    revision,
                    epoch,
                    change,
                })),
            ) => {
                if !g
                    .data
                    .as_ref()
                    .is_some_and(|d| d.graph == graph && d.revision == revision && d.epoch == epoch)
                {
                    Err("The view changed.".into())
                } else {
                    g.view_change(change).map(|_| {
                        status = "Shared view updated".into();
                    })
                }
            },
            (Some(g), Some(Command::Edit(edit))) => g.edit(edit).map(|_| {
                status = "Saved · owner acknowledged".into();
            }),
            (Some(g), _) => g.poll(),
            _ => Ok(()),
        };
        if let Err(e) = outcome {
            status = if guest.as_ref().is_some_and(|g| g.data.is_some()) {
                format!("Save refused: {e}")
            } else {
                format!("Unavailable: {}", guest_reason(e))
            };
        }
        if web
            .as_ref()
            .is_some_and(|b| !b.current() || guest.as_ref().is_none_or(|g| g.data.is_none()))
        {
            web = None;
            browser = Some(String::new());
        }
        let update = Update {
            browser,
            offline_scope,
            acknowledged,
            authorized,
            reading,
            data: guest.as_ref().and_then(|g| g.data.clone()),
            status: status.clone(),
            connection: guest
                .as_ref()
                .map(|g| match g.peer_paths() {
                    Ok(paths) => paths
                        .into_iter()
                        .map(|path| {
                            format!(
                                "{} {}",
                                if path.active { "active" } else { "available" },
                                path.addr
                            )
                        })
                        .collect(),
                    Err(error) => vec![format!("unavailable: {error}")],
                })
                .unwrap_or_default(),
        };
        let encoded = serde_json::to_string(&update).unwrap();
        if update.browser.is_some() || last.as_ref() != Some(&encoded) {
            last = Some(encoded);
            if !send(update) {
                break;
            }
        }
    }
}

fn check_visit(
    root: &Path,
    identity: &CustodyIdentity,
    invitation: &coop::Invitation,
    contact: &coop::Card,
) -> Result<(), String> {
    use identity::IdentityProvider;
    if identity.is_locked() {
        return Err("Identity locked".into());
    }
    if identity.persona_public_key().to_bytes() != invitation.guest.persona_key() {
        return Err("Invitation belongs to another persona".into());
    }
    invitation.guest_access(invitation.guest.peer(), false, false, coop::now_ms())?;
    let own = identity
        .documents(None)
        .map_err(|error| error.to_string())?;
    let list = own
        .persona
        .ok_or("The current device list is unavailable")?;
    super::super::known_lists::heard_here(root, invitation, contact, Some(list))
}
