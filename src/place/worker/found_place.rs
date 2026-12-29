use super::*;

pub fn found_place(
    directory: &Path,
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
    name: &str,
    settings: &PlaceWorkerSettings,
) -> Result<PlaceBindingV1, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a place needs a name".to_string());
    }
    let moot_id = random_id()?;
    let binding = PlaceBindingV1::new(
        PlaceId(moot_id),
        crate::place::SharedContainerId(random_id()?),
        crate::place::ChatSpaceId(random_id()?),
        DEFAULT_CHANNEL,
    )
    .map_err(|error| format!("place binding: {error}"))?;

    let now_ms = settings.authority_clock.now_ms();
    let root = identity.persona_public_key().to_bytes();
    identity.make_shared_key(&founding_salt(moot_id))?;
    let founding = founding_key(identity, moot_id)?;
    let founder_id = stickleback::WriterKey::public_key(&founding);
    let mut rules = place_rules(founder_id, root, moot_id, now_ms, None);
    rules.admission = settings.founding_admission.clone();

    let stores = place_store_dir(directory);
    std::fs::create_dir_all(&stores).map_err(|error| format!("create place store: {error}"))?;
    let moot = pollster::block_on(MootFile::open(
        stores.join("gemot"),
        MootId(moot_id),
        founder_id,
        settings.retention.clone(),
    ))
    .map_err(|error| format!("open Gemot store: {error}"))?;
    let writer = crate::place::lanes::present(&moot, identity)?;
    pollster::block_on(moot.found_as(&founding, None, None, rules.clone(), now_ms))
        .map_err(|error| format!("found Gemot constitution: {error}"))?;
    pollster::block_on(moot.membership_store().author_listed(
        &writer,
        MootMembershipAction::Create {
            initial_members: vec![MootMember {
                member: root,
                access: MootAccessLevel::Manage,
            }],
        },
        None,
    ))
    .map_err(|error| format!("create Gemot membership: {error}"))?;
    pollster::block_on(moot.delegation_store().author_listed(
        root,
        &writer,
        &rules,
        place_delegation::grant(&writer, moot_id, root, now_ms, None)?,
    ))
    .map_err(|error| format!("issue founder delegation: {error}"))?;

    found_place_group(directory, identity, moot_id)?;
    let group = load_group_session(directory, identity, moot_id)?;
    let keyring = DataKeyring::from_bytes(
        &group
            .data_keyring_state()
            .map_err(|error| format!("read group data epochs: {error}"))?,
    )
    .map_err(|error| format!("decode group data epochs: {error}"))?;
    let chat_backend = RedbBackend::open(stores.join("commons-chat.redb"))
        .map_err(|error| format!("open Commons chat cache: {error}"))?;
    let mut chat = ChatReplica::for_listed(
        chat_backend, binding.chat.0, writer, keyring, moot_id, super::place_group_open::machine_check(&moot),
    )
        .map_err(|error| format!("bind Commons chat writer: {error}"))?;
    pollster::block_on(
        chat.author(commons::chat::ChatEvent::Channel(commons::chat::Channel {
            id: binding.default_channel.clone(),
            title: name.to_string(),
        })),
    )
    .map_err(|error| format!("open the default channel: {error}"))?;
    drop(chat);
    Ok(binding)
}
