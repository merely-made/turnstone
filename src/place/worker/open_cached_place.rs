use super::*;

pub(crate) fn open_cached_place(
    directory: &Path,
    binding: &PlaceBindingV1,
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
    settings: &PlaceWorkerSettings,
) -> Result<(OpenPlace, OfflinePlaceSnapshot), String> {
    binding
        .validate()
        .map_err(|error| format!("place binding: {error}"))?;
    let stores = place_store_dir(directory);
    if stores.join(LEGACY_GRAPH_STORE).exists() && !stores.join(GRAPH_STORE).exists() {
        return Err(LEGACY_GRAPH_REFUSAL.to_string());
    }
    let mut moot = pollster::block_on(MootFile::open_existing(
        stores.join("gemot"),
        MootId(binding.moot.0),
        settings.retention.clone(),
    ))
    .map_err(|error| format!("open Gemot cache: {error}"))?;

    let group = PlaceGroup::open(directory, identity, &moot)?;
    let writer = crate::place::lanes::SeatSigner::writer(identity, binding.moot.0)?;
    let check = super::place_group_open::machine_check(&moot);
    pollster::block_on(moot.use_place_writer(writer.clone()))
        .map_err(|error| format!("bind this machine to the place: {error}"))?;
    let graph_backend = RedbBackend::open(stores.join(GRAPH_STORE))
        .map_err(|error| format!("open Commons graph cache: {error}"))?;
    let graph =
        EncryptedReplica::for_listed(
            graph_backend, binding.root.0, writer.clone(), group.keys.clone(), binding.moot.0, check.clone(),
        )
            .map_err(|error| format!("bind Commons graph writer: {error}"))?;

    let chat_backend = RedbBackend::open(stores.join("commons-chat.redb"))
        .map_err(|error| format!("open Commons chat cache: {error}"))?;
    let chat =
        ChatReplica::for_listed(
            chat_backend, binding.chat.0, writer.clone(), group.keys.clone(), binding.moot.0, check,
        )
            .map_err(|error| format!("bind Commons chat writer: {error}"))?;

    let mut open = OpenPlace {
        writer,
        directory: directory.to_path_buf(),
        lanes: None,
        #[cfg(feature = "place-reticulum")]
        reticulum: None,
        binding: binding.clone(),
        subject: identity.persona_public_key().to_bytes(),
        capture_directory: crate::trail_memory::memory_dir(directory),
        collection_selection: crate::session::load_place_collection(directory)?,
        moot,
        graph,
        chat,
        group,
        readmitted: 0,
    };
    open.follow_group_keys(identity)?;
    let snapshot = place_snapshot(&open, binding.moot.0, settings)?;
    Ok((open, snapshot))
}
